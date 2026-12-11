//! Finding files on disk and keeping `index.db` in step.
//!
//! Week 1: the folder walk (works without admin rights on every drive).
//! Week 2 adds the volume service: MFT listing and the NTFS change journal.

#![cfg(windows)]

pub mod kind;
pub mod walk;
pub mod win;

pub use walk::{ScanOptions, ScanProgress, WalkStats};

use anyhow::{Context, Result};
use ferret_store::{spawn_writer, Store, VolumeRecord};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ScanReport {
    pub root: String,
    pub folders: u64,
    pub files: u64,
    pub bytes: u64,
    pub errors: u64,
    pub skipped: u64,
    /// Files that were in the index but are gone from disk.
    pub removed: u64,
    pub commits: u64,
    pub elapsed: Duration,
}

/// Absolute path without the `\\?\` prefix, the form shown to people and stored in `folders.path`.
pub fn normalize_root(root: &Path) -> Result<PathBuf> {
    let abs = std::path::absolute(root).with_context(|| format!("resolving {}", root.display()))?;
    let s = abs.to_string_lossy();
    let cleaned = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let cleaned = if cleaned.len() > 3 { cleaned.trim_end_matches('\\') } else { cleaned };
    Ok(PathBuf::from(cleaned))
}

/// Scan one root folder (or whole drive) into the store.
///
/// Takes the store and gives it back: during the scan it belongs to the writer thread.
pub fn scan_root(store: Store, root: &Path, opts: &ScanOptions) -> Result<(Store, ScanReport)> {
    let started = Instant::now();
    let root = normalize_root(root)?;
    let root_str = root.to_string_lossy().into_owned();
    if !root.is_dir() {
        anyhow::bail!("{root_str} is not a folder");
    }

    let handle = win::open_dir(&root).with_context(|| format!("opening {root_str}"))?;
    let vol = win::volume_info(&root, &handle).with_context(|| format!("reading the drive of {root_str}"))?;
    drop(handle);

    let volume_id = store.upsert_volume(&VolumeRecord {
        serial: format!("{:08X}", vol.serial),
        label: Some(vol.label.clone()).filter(|l| !l.is_empty()),
        letter: vol.letter.clone(),
        kind: vol.kind,
        fs: Some(vol.fs.clone()),
        scan_mode: 2,
    })?;
    let whole_drive = root_str.len() <= 3;
    store.upsert_root(volume_id, &root_str, whole_drive)?;
    let scan_id = store.begin_scan(&root_str)?;

    let (tx, writer) = spawn_writer(store, volume_id, scan_id);
    let walked = walk::walk(&root, vol.serial, opts, tx);
    let (store, written) = writer.join().map_err(|_| anyhow::anyhow!("the writer thread panicked"))??;

    let removed = store.finish_scan(scan_id, volume_id, &root_str, walked.folders, walked.files, walked.errors)?;

    Ok((
        store,
        ScanReport {
            root: root_str,
            folders: walked.folders,
            files: written.files,
            bytes: walked.bytes,
            errors: walked.errors,
            skipped: walked.skipped,
            removed,
            commits: written.commits,
            elapsed: started.elapsed(),
        },
    ))
}
