//! Connection settings and forward-only migrations.
//!
//! Each database has a list of migration scripts. Script N moves the database
//! to `PRAGMA user_version = N`. Scripts are never edited once shipped; a change
//! is always a new script at the end of the list.

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};
use std::time::Duration;

/// Settings every Ferret connection uses (see "Database design" in the system design doc).
pub fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(Duration::from_millis(5000))?;
    // These two answer with a row on a file database but not always in memory,
    // so read the answer if there is one.
    // The write log is cut back to 64 MB after each checkpoint instead of staying as big as it grew.
    for pragma in ["PRAGMA journal_mode = WAL", "PRAGMA mmap_size = 268435456", "PRAGMA journal_size_limit = 67108864"] {
        conn.query_row(pragma, [], |_| Ok(())).optional()?;
    }
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    // 64 MB of page cache (the default is ~2 MB): millions of rows and their indexes.
    conn.pragma_update(None, "cache_size", -65536)?;
    Ok(())
}

/// Run every migration newer than the database's `user_version`, each in its own transaction.
pub fn migrate(conn: &Connection, migrations: &[&str]) -> Result<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if current as usize > migrations.len() {
        anyhow::bail!(
            "database is version {current}, but this build only knows {} migrations; \
             it was written by a newer Ferret",
            migrations.len()
        );
    }
    for (i, sql) in migrations.iter().enumerate().skip(current as usize) {
        let version = i + 1;
        let script = format!("BEGIN;\n{sql}\nPRAGMA user_version = {version};\nCOMMIT;");
        if let Err(e) = conn.execute_batch(&script) {
            let _ = conn.execute_batch("ROLLBACK;");
            return Err(e).with_context(|| format!("migration {version} failed"));
        }
    }
    Ok(())
}

/// Migrations for `index.db`: everything Ferret can work out again from the disk.
pub const INDEX_MIGRATIONS: &[&str] = &[INDEX_V1, INDEX_V2];

/// Folder lookups by path across volumes (folder sizes, forgetting moved files).
const INDEX_V2: &str = "CREATE INDEX IF NOT EXISTS folders_path ON folders(path_lc);";

const INDEX_V1: &str = r#"
CREATE TABLE volumes (
  id             INTEGER PRIMARY KEY,
  serial         TEXT NOT NULL UNIQUE,
  label          TEXT,
  letter         TEXT,
  kind           INTEGER NOT NULL,          -- 1 fixed, 2 removable, 3 network
  fs             TEXT,                      -- "NTFS", "exFAT"
  scan_mode      INTEGER NOT NULL,          -- 1 MFT + journal, 2 walk + watch
  usn_journal_id INTEGER,
  last_usn       INTEGER,
  total_bytes    INTEGER,
  free_bytes     INTEGER,
  is_online      INTEGER NOT NULL DEFAULT 1,
  last_seen_at   INTEGER
);

CREATE TABLE roots (
  id                INTEGER PRIMARY KEY,
  volume_id         INTEGER NOT NULL REFERENCES volumes(id),
  path              TEXT NOT NULL UNIQUE,
  is_whole_drive    INTEGER NOT NULL DEFAULT 0,
  is_enabled        INTEGER NOT NULL DEFAULT 1,
  last_full_scan_at INTEGER
);

CREATE TABLE scans (
  id          INTEGER PRIMARY KEY,
  root        TEXT NOT NULL,
  started_at  INTEGER NOT NULL,
  finished_at INTEGER,
  folders     INTEGER,
  files       INTEGER,
  errors      INTEGER,
  removed     INTEGER
);

CREATE TABLE folders (
  id         INTEGER PRIMARY KEY,
  volume_id  INTEGER NOT NULL REFERENCES volumes(id),
  parent_id  INTEGER REFERENCES folders(id),
  name       TEXT NOT NULL,
  path       TEXT NOT NULL,
  path_lc    TEXT NOT NULL,
  file_ref   INTEGER,
  seen_scan  INTEGER,
  UNIQUE (volume_id, path_lc)
);
CREATE INDEX folders_ref ON folders(volume_id, file_ref);

CREATE TABLE photo_events (
  id          INTEGER PRIMARY KEY,
  started_at  INTEGER,
  ended_at    INTEGER,
  place       TEXT,
  photo_count INTEGER,
  centre_vec  BLOB
);

CREATE TABLE files (
  id            INTEGER PRIMARY KEY,
  file_key      BLOB NOT NULL UNIQUE,       -- volume serial + NTFS file id (24 bytes)
  volume_id     INTEGER NOT NULL REFERENCES volumes(id),
  folder_id     INTEGER NOT NULL REFERENCES folders(id),
  name          TEXT NOT NULL,
  ext           TEXT,
  kind          INTEGER NOT NULL,
  flags         INTEGER NOT NULL DEFAULT 0, -- bit 0 screenshot, 1 hidden, 2 cloud_only, 3 offline, 4 system
  size          INTEGER NOT NULL,
  created_at    INTEGER,
  modified_at   INTEGER,
  opened_at     INTEGER,
  source_id     INTEGER,
  source_url    TEXT,
  taken_at      INTEGER,
  place         TEXT,
  width         INTEGER,
  height        INTEGER,
  duration_ms   INTEGER,
  event_id      INTEGER REFERENCES photo_events(id),
  quick_hash    BLOB,
  full_hash     BLOB,
  photo_hash    INTEGER,
  content_state INTEGER NOT NULL DEFAULT 0,
  first_seen_at INTEGER NOT NULL,
  seen_scan     INTEGER,
  deleted_at    INTEGER
);
CREATE INDEX files_folder ON files(folder_id, name);
CREATE INDEX files_kind   ON files(kind, modified_at DESC) WHERE deleted_at IS NULL;
CREATE INDEX files_size   ON files(size) WHERE size > 0 AND deleted_at IS NULL;
CREATE INDEX files_source ON files(source_id, created_at DESC);
CREATE INDEX files_taken  ON files(taken_at) WHERE taken_at IS NOT NULL;
CREATE INDEX files_qhash  ON files(quick_hash) WHERE quick_hash IS NOT NULL;

CREATE TABLE sources (
  id            INTEGER PRIMARY KEY,
  key           TEXT UNIQUE NOT NULL,
  name          TEXT NOT NULL,
  host_patterns TEXT NOT NULL
);

CREATE TABLE fingerprints (
  file_id  INTEGER PRIMARY KEY REFERENCES files(id) ON DELETE CASCADE,
  model_id INTEGER NOT NULL,
  vec      BLOB NOT NULL,
  scale    REAL NOT NULL
);

CREATE TABLE content_jobs (
  file_id     INTEGER PRIMARY KEY REFERENCES files(id) ON DELETE CASCADE,
  pass        INTEGER NOT NULL,
  priority    INTEGER NOT NULL,
  attempts    INTEGER NOT NULL DEFAULT 0,
  next_try_at INTEGER NOT NULL DEFAULT 0,
  last_error  TEXT
);
CREATE INDEX jobs_next ON content_jobs(priority DESC, next_try_at);
"#;
