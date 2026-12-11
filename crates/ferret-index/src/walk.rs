//! Parallel folder walk (the no-admin fallback path).
//!
//! Each folder is one task on the rayon pool: read it, send the folder and its
//! files to the writer, then spawn a task per sub-folder. A folder is always sent
//! before its sub-folders, so the writer always knows the parent's id.

use crate::kind::{self, ATTR_DIRECTORY};
use crate::win::{self, filetime_to_ms};
use crossbeam_channel::Sender;
use ferret_store::{NewFile, WriteMsg};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct ScanOptions {
    /// Lower-case folder names never entered.
    pub exclude_names: Vec<String>,
    /// Live counters a UI can read while a scan runs.
    pub progress: Option<Arc<ScanProgress>>,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            exclude_names: kind::DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect(),
            progress: None,
        }
    }
}

/// Running totals, shared with whoever started the scan. They add up across roots.
#[derive(Debug, Default)]
pub struct ScanProgress {
    pub files: AtomicU64,
    pub folders: AtomicU64,
}

impl ScanProgress {
    pub fn reset(&self) {
        self.files.store(0, Relaxed);
        self.folders.store(0, Relaxed);
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WalkStats {
    pub folders: u64,
    pub files: u64,
    pub bytes: u64,
    /// Folders that couldn't be opened or read (usually access denied).
    pub errors: u64,
    /// Folders skipped on purpose (exclusions, junctions, system folders).
    pub skipped: u64,
}

struct Ctx {
    tx: Sender<WriteMsg>,
    serial: u32,
    excludes: Vec<String>,
    next_id: AtomicI64,
    folders: AtomicU64,
    files: AtomicU64,
    bytes: AtomicU64,
    errors: AtomicU64,
    skipped: AtomicU64,
    aborted: AtomicBool,
    progress: Option<Arc<ScanProgress>>,
}

thread_local! {
    static BUF: RefCell<Vec<u64>> = RefCell::new(vec![0u64; 8 * 1024]);
}

/// Walk `root` and everything below it, sending rows to the writer.
/// Returns when every folder has been read; dropping `tx` then lets the writer finish.
pub fn walk(root: &Path, serial: u32, opts: &ScanOptions, tx: Sender<WriteMsg>) -> WalkStats {
    let ctx = Ctx {
        tx,
        serial,
        excludes: opts.exclude_names.clone(),
        next_id: AtomicI64::new(1),
        folders: AtomicU64::new(0),
        files: AtomicU64::new(0),
        bytes: AtomicU64::new(0),
        errors: AtomicU64::new(0),
        skipped: AtomicU64::new(0),
        aborted: AtomicBool::new(false),
        progress: opts.progress.clone(),
    };
    let root_name = root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.to_string_lossy().into_owned());
    rayon::scope(|s| visit(s, &ctx, root.to_path_buf(), None, 0, root_name, false));
    WalkStats {
        folders: ctx.folders.load(Relaxed),
        files: ctx.files.load(Relaxed),
        bytes: ctx.bytes.load(Relaxed),
        errors: ctx.errors.load(Relaxed),
        skipped: ctx.skipped.load(Relaxed),
    }
}

fn visit<'s>(
    s: &rayon::Scope<'s>,
    ctx: &'s Ctx,
    dir: PathBuf,
    parent: Option<i64>,
    temp_id: i64,
    name: String,
    in_project: bool,
) {
    if ctx.aborted.load(Relaxed) {
        return;
    }

    let mut entries = Vec::new();
    let mut file_ref = None;
    let mut complete = true;
    match win::open_dir(&dir) {
        Ok(h) => {
            file_ref = win::handle_ids(&h).ok().map(|(_, id)| id);
            let read = BUF.with(|b| win::read_dir(&h, &mut b.borrow_mut(), &mut entries));
            if read.is_err() {
                complete = false;
            }
        }
        Err(_) => complete = false,
    }
    if !complete {
        ctx.errors.fetch_add(1, Relaxed);
    }
    // A build or cache folder (Cargo's target, ...): record it, don't list it.
    if parent.is_some()
        && entries.iter().any(|e| e.attrs & ATTR_DIRECTORY == 0 && e.name.to_string_lossy().eq_ignore_ascii_case(kind::CACHE_TAG))
    {
        ctx.skipped.fetch_add(1, Relaxed);
        entries.clear();
    }

    let folder = WriteMsg::Folder {
        temp_id,
        parent_temp: parent,
        name,
        path: dir.to_string_lossy().into_owned(),
        file_ref,
        complete,
    };
    if ctx.tx.send(folder).is_err() {
        ctx.aborted.store(true, Relaxed); // the writer stopped (error); stop walking
        return;
    }
    ctx.folders.fetch_add(1, Relaxed);
    if let Some(p) = &ctx.progress {
        p.folders.fetch_add(1, Relaxed);
    }

    // At the top of a drive (C:\), leave Windows' own folders out.
    let drive_root = parent.is_none() && dir.parent().is_none();
    let dir_lc = dir.to_string_lossy().to_lowercase();
    // A code project (or a tool's folder): it and everything below it.
    let project = in_project
        || (!kind::is_personal_root(&dir_lc)
            && entries.iter().any(|e| {
                kind::is_project_marker(&e.name.to_string_lossy().to_lowercase(), e.attrs & ATTR_DIRECTORY != 0)
            }));
    let mut files = Vec::with_capacity(entries.len());
    let mut bytes = 0u64;
    for e in entries {
        let name = e.name.to_string_lossy().into_owned();
        let name_lc = name.to_lowercase();
        if e.attrs & ATTR_DIRECTORY != 0 {
            if kind::skip_dir(&name_lc, e.attrs, e.reparse_tag, &ctx.excludes)
                || (drive_root && kind::SYSTEM_ROOT_DIRS.contains(&name_lc.as_str()))
            {
                ctx.skipped.fetch_add(1, Relaxed);
                continue;
            }
            let child_id = ctx.next_id.fetch_add(1, Relaxed);
            let child = dir.join(&name);
            s.spawn(move |s| visit(s, ctx, child, Some(temp_id), child_id, name, project));
        } else {
            let ext = kind::extension(&name);
            let mut k = kind::kind_for(ext.as_deref());
            if k == ferret_store::kind::INSTALLER && !kind::is_installer(&name_lc, ext.as_deref(), &dir_lc) {
                k = ferret_store::kind::OTHER;
            }
            let size = e.size.max(0);
            bytes += size as u64;
            files.push(NewFile {
                file_key: file_key(ctx.serial, e.file_id, &dir, &name_lc),
                flags: kind::file_flags(&name_lc, e.attrs, k) | if project { ferret_store::flags::PROJECT } else { 0 },
                name,
                ext,
                kind: k,
                size,
                created_at: filetime_to_ms(e.created),
                modified_at: filetime_to_ms(e.modified),
            });
        }
    }
    ctx.files.fetch_add(files.len() as u64, Relaxed);
    if let Some(p) = &ctx.progress {
        p.files.fetch_add(files.len() as u64, Relaxed);
    }
    ctx.bytes.fetch_add(bytes, Relaxed);
    if !files.is_empty() && ctx.tx.send(WriteMsg::Files { folder_temp: temp_id, files }).is_err() {
        ctx.aborted.store(true, Relaxed);
    }
}

/// Volume serial (8 bytes) + file ID (16 bytes). File systems without file IDs
/// (some FAT drives report 0) fall back to a hash of the path, marked by a 0xFF byte.
pub fn file_key(serial: u32, file_id: u64, dir: &Path, name_lc: &str) -> [u8; 24] {
    let mut key = [0u8; 24];
    key[..8].copy_from_slice(&(serial as u64).to_be_bytes());
    // 0 (FAT) and all-ones (ReFS when the 128-bit id doesn't fit) mean "no usable id".
    if file_id != 0 && file_id != u64::MAX {
        key[16..].copy_from_slice(&file_id.to_be_bytes());
    } else {
        key[8] = 0xFF;
        let path = format!("{}\\{}", dir.to_string_lossy().to_lowercase(), name_lc);
        key[16..].copy_from_slice(&fnv1a(path.as_bytes()).to_be_bytes());
    }
    key
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_use_file_id_when_present() {
        let a = file_key(0x1234, 42, Path::new(r"C:\x"), "a.txt");
        let b = file_key(0x1234, 42, Path::new(r"C:\y"), "b.txt");
        assert_eq!(a, b, "same file id = same file, wherever it moved");
        let c = file_key(0x1234, 0, Path::new(r"E:\x"), "a.txt");
        let d = file_key(0x1234, 0, Path::new(r"E:\x"), "b.txt");
        assert_ne!(c, d);
        assert_eq!(c[8], 0xFF);
    }
}
