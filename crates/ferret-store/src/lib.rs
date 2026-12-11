//! Ferret storage.
//!
//! * `index.db`: drives, folders and files. It can always be rebuilt from the disk.
//! * One writer thread ([`spawn_writer`]) owns every write during a scan.
//! * [`NameIndex`]: every file name packed in memory for instant substring search.

mod names;
mod schema;
mod writer;

pub use names::{NameHit, NameIndex};
pub use writer::{spawn_writer, NewFile, WriteMsg, WriterStats};

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the Unix epoch: the time unit used in every table.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// File kinds stored in `files.kind`.
pub mod kind {
    pub const IMAGE: u8 = 1;
    pub const VIDEO: u8 = 2;
    pub const AUDIO: u8 = 3;
    pub const DOCUMENT: u8 = 4;
    pub const ARCHIVE: u8 = 5;
    pub const INSTALLER: u8 = 6;
    pub const CODE: u8 = 7;
    pub const OTHER: u8 = 9;

    pub fn label(kind: u8) -> &'static str {
        match kind {
            IMAGE => "image",
            VIDEO => "video",
            AUDIO => "audio",
            DOCUMENT => "document",
            ARCHIVE => "archive",
            INSTALLER => "installer",
            CODE => "code",
            _ => "other",
        }
    }
}

/// Bits stored in `files.flags`.
pub mod flags {
    pub const SCREENSHOT: u32 = 1 << 0;
    pub const HIDDEN: u32 = 1 << 1;
    pub const CLOUD_ONLY: u32 = 1 << 2;
    pub const OFFLINE: u32 = 1 << 3;
    pub const SYSTEM: u32 = 1 << 4;
    /// Inside a code project or a tool's folder (a repo, a venv, a package). Search finds
    /// it; the Library, Recent and Clean up leave it out.
    pub const PROJECT: u32 = 1 << 5;
}

pub struct VolumeRecord {
    /// Volume serial as 8 hex digits, e.g. "1A2B3C4D".
    pub serial: String,
    pub label: Option<String>,
    pub letter: Option<String>,
    /// 1 fixed, 2 removable, 3 network.
    pub kind: u8,
    pub fs: Option<String>,
    /// 1 MFT + journal, 2 walk + watch.
    pub scan_mode: u8,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Counts {
    pub volumes: i64,
    pub folders: i64,
    pub files: i64,
    pub deleted: i64,
    pub bytes: i64,
}

#[derive(Debug, Clone)]
pub struct RootInfo {
    pub path: String,
    pub is_whole_drive: bool,
    pub last_scan_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct FileDetails {
    pub id: i64,
    pub name: String,
    pub folder: String,
    pub ext: Option<String>,
    pub kind: u8,
    pub flags: u32,
    pub size: i64,
    pub created_at: Option<i64>,
    pub modified_at: Option<i64>,
}

/// One open `index.db`.
pub struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("creating {}", dir.display()))?;
        }
        let conn = Connection::open(path).with_context(|| format!("opening {}", path.display()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        schema::configure(&conn)?;
        schema::migrate(&conn, schema::INDEX_MIGRATIONS)?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    pub fn upsert_volume(&self, v: &VolumeRecord) -> Result<i64> {
        let id = self.conn.query_row(
            "INSERT INTO volumes (serial, label, letter, kind, fs, scan_mode, is_online, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)
             ON CONFLICT(serial) DO UPDATE SET
               label = excluded.label, letter = excluded.letter, kind = excluded.kind,
               fs = excluded.fs, scan_mode = excluded.scan_mode, is_online = 1,
               last_seen_at = excluded.last_seen_at
             RETURNING id",
            params![v.serial, v.label, v.letter, v.kind, v.fs, v.scan_mode, now_ms()],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn upsert_root(&self, volume_id: i64, path: &str, is_whole_drive: bool) -> Result<i64> {
        let id = self.conn.query_row(
            "INSERT INTO roots (volume_id, path, is_whole_drive) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET volume_id = excluded.volume_id
             RETURNING id",
            params![volume_id, path, is_whole_drive],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    pub fn begin_scan(&self, root: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO scans (root, started_at) VALUES (?1, ?2)",
            params![root, now_ms()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Close a scan: files under `root` that this scan didn't see get a tombstone.
    /// Returns how many files were marked deleted.
    pub fn finish_scan(
        &self,
        scan_id: i64,
        volume_id: i64,
        root: &str,
        folders: u64,
        files: u64,
        errors: u64,
    ) -> Result<u64> {
        let now = now_ms();
        let root_lc = root.to_lowercase();
        let prefix = if root_lc.ends_with('\\') {
            root_lc.clone()
        } else {
            format!("{root_lc}\\")
        };
        // Files in folders this scan read, but which weren't there any more.
        // (A folder that couldn't be read was marked seen together with its old
        // contents by the writer, so it keeps them rather than losing them.)
        // Other indexed folders inside this one (one this scan skips, like something in
        // AppData) are theirs to keep up to date: never mark their files gone from here.
        let guard = self.nested_roots_guard(&root_lc)?;
        let removed = self.conn.execute(
            &format!("UPDATE files SET deleted_at = ?1
             WHERE volume_id = ?2 AND deleted_at IS NULL AND seen_scan IS NOT ?3
               AND folder_id IN (
                 SELECT id FROM folders
                 WHERE volume_id = ?2 AND seen_scan = ?3
                   AND (path_lc = ?4 OR substr(path_lc, 1, length(?5)) = ?5){guard})"),
            params![now, volume_id, scan_id, root_lc, prefix],
        )? as u64;
        // Folders that disappeared entirely: their files go too.
        let removed_gone = self.conn.execute(
            &format!("UPDATE files SET deleted_at = ?1
             WHERE volume_id = ?2 AND deleted_at IS NULL
               AND folder_id IN (
                 SELECT id FROM folders
                 WHERE volume_id = ?2 AND seen_scan IS NOT ?3
                   AND (path_lc = ?4 OR substr(path_lc, 1, length(?5)) = ?5){guard})"),
            params![now, volume_id, scan_id, root_lc, prefix],
        )? as u64;
        let removed = removed + removed_gone;
        self.conn.execute(
            "UPDATE scans SET finished_at = ?1, folders = ?2, files = ?3, errors = ?4, removed = ?5
             WHERE id = ?6",
            params![now, folders as i64, files as i64, errors as i64, removed as i64, scan_id],
        )?;
        self.conn.execute(
            "UPDATE roots SET last_full_scan_at = ?1 WHERE path = ?2",
            params![now, root],
        )?;
        Ok(removed)
    }

    pub fn counts(&self) -> Result<Counts> {
        let c = &self.conn;
        let one = |sql: &str| -> Result<i64> { Ok(c.query_row(sql, [], |r| r.get(0))?) };
        Ok(Counts {
            volumes: one("SELECT count(*) FROM volumes")?,
            folders: one("SELECT count(*) FROM folders")?,
            files: one("SELECT count(*) FROM files WHERE deleted_at IS NULL")?,
            deleted: one("SELECT count(*) FROM files WHERE deleted_at IS NOT NULL")?,
            bytes: one("SELECT coalesce(sum(size), 0) FROM files WHERE deleted_at IS NULL")?,
        })
    }

    pub fn folder_path(&self, folder_id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .prepare_cached("SELECT path FROM folders WHERE id = ?1")?
            .query_row([folder_id], |r| r.get(0))
            .optional()?)
    }

    /// The folders and drives the user chose, in the order they were added.
    /// SQL that leaves out folders of other enabled roots strictly inside `root_lc`.
    fn nested_roots_guard(&self, root_lc: &str) -> Result<String> {
        self.nested_roots_guard_tx(&self.conn, root_lc)
    }

    fn nested_roots_guard_tx(&self, conn: &Connection, root_lc: &str) -> Result<String> {
        let base = root_lc.trim_end_matches('\\').to_string();
        let mut st = conn.prepare("SELECT path FROM roots WHERE is_enabled = 1")?;
        let paths: Vec<String> = st.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<_>>()?;
        let mut guard = String::new();
        for p in paths {
            let p = p.to_lowercase().trim_end_matches('\\').to_string();
            if p != base && p.starts_with(&format!("{base}\\")) {
                let q = |x: &str| x.replace('\'', "''");
                guard.push_str(&format!(
                    " AND NOT (path_lc = '{p}' OR (path_lc >= '{p}\\' AND path_lc < '{p}]'))",
                    p = q(&p)
                ));
            }
        }
        Ok(guard)
    }

    pub fn roots(&self) -> Result<Vec<RootInfo>> {
        let mut st = self.conn.prepare(
            "SELECT path, is_whole_drive, last_full_scan_at FROM roots WHERE is_enabled = 1 ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(RootInfo { path: r.get(0)?, is_whole_drive: r.get(1)?, last_scan_at: r.get(2)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Stop watching a root: forget it and remove its files from search
    /// (unless another root still covers them).
    /// Files and folders Ferret itself deleted or moved away: mark them gone now instead
    /// of waiting for the next scan. Returns the file ids it marked.
    pub fn forget_paths(&self, paths: &[String]) -> Result<Vec<i64>> {
        // Take the write lock first: a scan committing between our read and write would
        // otherwise make the write fail.
        let tx = rusqlite::Transaction::new_unchecked(&self.conn, rusqlite::TransactionBehavior::Immediate)?;
        let mut ids = Vec::new();
        {
            let mut as_file = tx.prepare_cached(
                "SELECT f.id FROM files f JOIN folders d ON d.id = f.folder_id
                 WHERE f.deleted_at IS NULL AND d.volume_id IN (SELECT id FROM volumes) AND d.path_lc = ?1
                   AND (f.name = ?2 OR lower(f.name) = lower(?2))",
            )?;
            let mut as_folder = tx.prepare_cached(
                "SELECT f.id FROM files f WHERE f.deleted_at IS NULL AND f.folder_id IN (
                   SELECT id FROM folders WHERE volume_id IN (SELECT id FROM volumes)
                     AND (path_lc = ?1 OR (path_lc >= ?2 AND path_lc < ?3)))",
            )?;
            for p in paths {
                let lc = p.trim_end_matches('\\').to_lowercase();
                let orig = p.trim_end_matches('\\');
                // Split the original path, not the lower-cased one: lower-casing can change
                // byte lengths (Turkish İ), so its offsets don't fit the original.
                if let Some(cut) = orig.rfind('\\') {
                    let mut parent = orig[..cut].to_lowercase();
                    if parent.len() == 2 && parent.ends_with(':') {
                        parent.push('\\');
                    }
                    let name = &orig[cut + 1..];
                    ids.extend(as_file.query_map(params![parent, name], |r| r.get::<_, i64>(0))?.flatten());
                }
                let prefix = format!("{lc}\\");
                let upto = format!("{lc}]");
                ids.extend(as_folder.query_map(params![lc, prefix, upto], |r| r.get::<_, i64>(0))?.flatten());
            }
            let now = now_ms();
            let mut mark = tx.prepare_cached("UPDATE files SET deleted_at = ?1 WHERE id = ?2")?;
            for id in &ids {
                mark.execute(params![now, id])?;
            }
        }
        tx.commit()?;
        Ok(ids)
    }

    pub fn remove_root(&self, path: &str) -> Result<u64> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM roots WHERE path = ?1", [path])?;
        let root_lc = path.to_lowercase();
        let prefix = format!("{}\\", root_lc.trim_end_matches('\\'));
        let covered_by_other: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM roots
               WHERE ?1 = lower(path) OR substr(?2, 1, length(lower(path)) + 1) = lower(path) || '\\'
                  OR (length(path) <= 3 AND substr(?1, 1, length(path)) = lower(path)))",
            params![root_lc, prefix],
            |r| r.get(0),
        )?;
        let removed = if covered_by_other {
            0
        } else {
            // Roots still added inside the removed one keep their files.
            let guard = self.nested_roots_guard_tx(&tx, &root_lc)?;
            tx.execute(
                &format!("UPDATE files SET deleted_at = ?1 WHERE deleted_at IS NULL AND folder_id IN (
                   SELECT id FROM folders WHERE (path_lc = ?2 OR substr(path_lc, 1, length(?3)) = ?3){guard})"),
                params![now_ms(), root_lc, prefix],
            )? as u64
        };
        tx.commit()?;
        Ok(removed)
    }

    pub fn file_details(&self, file_id: i64) -> Result<Option<FileDetails>> {
        Ok(self
            .conn
            .query_row(
                "SELECT f.id, f.name, d.path, f.ext, f.kind, f.flags, f.size, f.created_at, f.modified_at
                 FROM files f JOIN folders d ON d.id = f.folder_id WHERE f.id = ?1",
                [file_id],
                |r| {
                    Ok(FileDetails {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        folder: r.get(2)?,
                        ext: r.get(3)?,
                        kind: r.get(4)?,
                        flags: r.get(5)?,
                        size: r.get(6)?,
                        created_at: r.get(7)?,
                        modified_at: r.get(8)?,
                    })
                },
            )
            .optional()?)
    }

    /// Load every live file name into memory for search.
    pub fn load_name_index(&self) -> Result<NameIndex> {
        NameIndex::load(&self.conn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(serial: &str) -> VolumeRecord {
        VolumeRecord {
            serial: serial.into(),
            label: Some("Data".into()),
            letter: Some("D:".into()),
            kind: 1,
            fs: Some("NTFS".into()),
            scan_mode: 2,
        }
    }

    #[test]
    fn migrations_run_once_and_set_version() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.schema_version().unwrap(), schema::INDEX_MIGRATIONS.len() as i64);
        // Running again is a no-op.
        schema::migrate(&store.conn, schema::INDEX_MIGRATIONS).unwrap();
        assert_eq!(store.schema_version().unwrap(), schema::INDEX_MIGRATIONS.len() as i64);
    }

    #[test]
    fn volume_upsert_keeps_id() {
        let store = Store::open_in_memory().unwrap();
        let a = store.upsert_volume(&volume("1A2B3C4D")).unwrap();
        let b = store.upsert_volume(&volume("1A2B3C4D")).unwrap();
        let c = store.upsert_volume(&volume("99999999")).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn newer_database_is_refused() {
        let store = Store::open_in_memory().unwrap();
        store.conn.execute_batch("PRAGMA user_version = 99").unwrap();
        assert!(schema::migrate(&store.conn, schema::INDEX_MIGRATIONS).is_err());
    }
}
