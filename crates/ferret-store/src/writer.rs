//! The single writer.
//!
//! SQLite allows one writer at a time, so every write during a scan goes through
//! one thread fed by a channel. Scanner threads never touch the database.
//! Rows are committed in batches of [`BATCH`] for speed.

use crate::{now_ms, Store};
use anyhow::Result;
use crossbeam_channel::{bounded, Sender};
use rusqlite::params;
use std::collections::HashMap;
use std::thread::JoinHandle;

/// Rows per transaction.
pub const BATCH: usize = 5_000;

/// A file found by the scanner.
#[derive(Debug, Clone)]
pub struct NewFile {
    /// Volume serial + NTFS file ID: stable across renames and moves.
    pub file_key: [u8; 24],
    pub name: String,
    pub ext: Option<String>,
    pub kind: u8,
    pub flags: u32,
    pub size: i64,
    pub created_at: Option<i64>,
    pub modified_at: Option<i64>,
}

/// What the scanner sends. A folder always arrives before its files and before its sub-folders.
#[derive(Debug)]
pub enum WriteMsg {
    Folder {
        /// The scanner's own number for this folder; the writer maps it to the real row id.
        temp_id: i64,
        parent_temp: Option<i64>,
        name: String,
        path: String,
        file_ref: Option<u64>,
        /// False when the folder couldn't be read: keep what we knew about it.
        complete: bool,
    },
    Files {
        folder_temp: i64,
        files: Vec<NewFile>,
    },
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WriterStats {
    pub folders: u64,
    pub files: u64,
    pub commits: u64,
}

const UPSERT_FOLDER: &str = "
INSERT INTO folders (volume_id, parent_id, name, path, path_lc, file_ref, seen_scan)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
ON CONFLICT(volume_id, path_lc) DO UPDATE SET
  parent_id = excluded.parent_id, name = excluded.name, path = excluded.path,
  file_ref = excluded.file_ref, seen_scan = excluded.seen_scan
RETURNING id";

const UPSERT_FILE: &str = "
INSERT INTO files (file_key, volume_id, folder_id, name, ext, kind, flags, size,
                   created_at, modified_at, first_seen_at, seen_scan)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
ON CONFLICT(file_key) DO UPDATE SET
  volume_id = excluded.volume_id, folder_id = excluded.folder_id, name = excluded.name,
  ext = excluded.ext, kind = excluded.kind, flags = excluded.flags, size = excluded.size,
  created_at = excluded.created_at, modified_at = excluded.modified_at,
  seen_scan = excluded.seen_scan, deleted_at = NULL";

// An unreadable folder: keep it, everything below it, and their files.
const KEEP_FOLDERS_BELOW: &str = "
UPDATE folders SET seen_scan = ?1
WHERE volume_id = ?2 AND path_lc >= ?3 AND path_lc < ?5";
const KEEP_FILES_BELOW: &str = "
UPDATE files SET seen_scan = ?1
WHERE deleted_at IS NULL AND folder_id IN (
  SELECT id FROM folders WHERE volume_id = ?2 AND path_lc >= ?3 AND path_lc < ?5
  UNION ALL SELECT ?4)";

/// Start the writer. Drop every clone of the returned sender to finish;
/// joining the handle gives the store back.
pub fn spawn_writer(
    store: Store,
    volume_id: i64,
    scan_id: i64,
) -> (Sender<WriteMsg>, JoinHandle<Result<(Store, WriterStats)>>) {
    let (tx, rx) = bounded::<WriteMsg>(256);
    let handle = std::thread::Builder::new()
        .name("ferret-writer".into())
        .spawn(move || -> Result<(Store, WriterStats)> {
            let mut stats = WriterStats::default();
            {
                let conn = &store.conn;
                let now = now_ms();
                let mut ids: HashMap<i64, i64> = HashMap::new();
                let mut pending = 0usize;
                let mut in_tx = false;

                for msg in rx {
                    if !in_tx {
                        conn.execute_batch("BEGIN")?;
                        in_tx = true;
                    }
                    match msg {
                        WriteMsg::Folder { temp_id, parent_temp, name, path, file_ref, complete } => {
                            let parent = parent_temp.and_then(|p| ids.get(&p).copied());
                            let path_lc = path.to_lowercase();
                            let id: i64 = conn.prepare_cached(UPSERT_FOLDER)?.query_row(
                                params![
                                    volume_id,
                                    parent,
                                    name,
                                    path,
                                    path_lc,
                                    file_ref.map(|v| v as i64),
                                    scan_id
                                ],
                                |r| r.get(0),
                            )?;
                            ids.insert(temp_id, id);
                            if !complete {
                                // Everything below sorts between "x\\" and "x]" ('\\' + 1),
                                // so the path index answers instead of a read of every folder.
                                let base = path_lc.trim_end_matches('\\');
                                let (prefix, upto) = (format!("{base}\\"), format!("{base}]"));
                                conn.prepare_cached(KEEP_FOLDERS_BELOW)?
                                    .execute(params![scan_id, volume_id, prefix, id, upto])?;
                                conn.prepare_cached(KEEP_FILES_BELOW)?
                                    .execute(params![scan_id, volume_id, prefix, id, upto])?;
                            }
                            stats.folders += 1;
                            pending += 1;
                        }
                        WriteMsg::Files { folder_temp, files } => {
                            let Some(&folder_id) = ids.get(&folder_temp) else {
                                continue;
                            };
                            let mut st = conn.prepare_cached(UPSERT_FILE)?;
                            for f in &files {
                                st.execute(params![
                                    &f.file_key[..],
                                    volume_id,
                                    folder_id,
                                    f.name,
                                    f.ext,
                                    f.kind,
                                    f.flags,
                                    f.size,
                                    f.created_at,
                                    f.modified_at,
                                    now,
                                    scan_id
                                ])?;
                            }
                            stats.files += files.len() as u64;
                            pending += files.len();
                        }
                    }
                    if pending >= BATCH {
                        conn.execute_batch("COMMIT")?;
                        in_tx = false;
                        pending = 0;
                        stats.commits += 1;
                    }
                }
                if in_tx {
                    conn.execute_batch("COMMIT")?;
                    stats.commits += 1;
                }
            }
            Ok((store, stats))
        })
        .expect("failed to start the writer thread");
    (tx, handle)
}
