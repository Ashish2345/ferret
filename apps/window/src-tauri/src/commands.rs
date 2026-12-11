//! Everything the screens can ask the Rust side to do.

use crate::places::{self, DriveInfo, FolderSuggestion};
use crate::query;
use crate::state::{AppState, ScanSummary};
use ferret_index::{scan_root, ScanOptions};
use ferret_store::{flags, kind, now_ms, Store};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::Ordering::{Relaxed, SeqCst};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---------- status and setup ----------

#[derive(Serialize)]
pub struct RootView {
    pub path: String,
    pub is_whole_drive: bool,
    pub last_scan_at: Option<i64>,
}

#[derive(Serialize)]
pub struct Status {
    pub files: usize,
    pub bytes: i64,
    pub roots: Vec<RootView>,
    pub scanning: bool,
    /// Still loading the names after start; search fills in when it is done.
    pub loading: bool,
    pub scan_files: u64,
    pub scan_folders: u64,
    pub scan_current: Option<String>,
    pub last_scan: Option<ScanSummary>,
    pub db_path: String,
}

#[tauri::command]
pub async fn status(state: State<'_, AppState>) -> CmdResult<Status> {
    let ix = state.index();
    let roots = state
        .reader
        .lock()
        .map_err(err)?
        .roots()
        .map_err(err)?
        .into_iter()
        .map(|r| RootView { path: r.path, is_whole_drive: r.is_whole_drive, last_scan_at: r.last_scan_at })
        .collect();
    let scan = &state.scan;
    Ok(Status {
        files: ix.len(),
        bytes: ix.sizes.iter().sum(),
        roots,
        scanning: scan.running.load(SeqCst),
        loading: state.index_loading.load(SeqCst),
        scan_files: scan.progress.files.load(Relaxed),
        scan_folders: scan.progress.folders.load(Relaxed),
        scan_current: scan.current.lock().map_err(err)?.clone(),
        last_scan: scan.last.lock().map_err(err)?.clone(),
        db_path: state.db_path.to_string_lossy().into_owned(),
    })
}

#[derive(Serialize)]
pub struct Suggestions {
    pub folders: Vec<FolderSuggestion>,
    pub drives: Vec<DriveInfo>,
}

#[tauri::command]
pub async fn suggest_places() -> Suggestions {
    Suggestions { folders: places::folders(), drives: places::drives() }
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    app.dialog().file().set_title("Add a folder to Ferret").blocking_pick_folder().map(|p| p.to_string())
}

/// Scan the given folders (or every saved root when `paths` is empty) in the background.
/// Progress shows in `status`; `scan-finished` fires at the end.
#[tauri::command]
pub fn start_scan(app: AppHandle, state: State<AppState>, paths: Vec<String>) -> CmdResult<()> {
    let paths = if paths.is_empty() {
        state.reader.lock().map_err(err)?.roots().map_err(err)?.into_iter().map(|r| r.path).collect()
    } else {
        paths
    };
    if paths.is_empty() {
        return Err("Choose at least one folder or drive first.".into());
    }
    let scan = state.scan.clone();
    if scan.running.swap(true, SeqCst) {
        return Err("A scan is already running.".into());
    }
    scan.progress.reset();
    let db_path = state.db_path.clone();

    std::thread::Builder::new()
        .name("ferret-scan".into())
        .spawn(move || {
            let started = Instant::now();
            let mut summary = ScanSummary { roots: paths.len(), ..Default::default() };
            let outcome = (|| -> anyhow::Result<()> {
                let mut store = Store::open(&db_path)?;
                let opts = ScanOptions { progress: Some(scan.progress.clone()), ..ScanOptions::default() };
                for p in &paths {
                    *scan.current.lock().expect("lock") = Some(p.clone());
                    let (s, r) = scan_root(store, Path::new(p), &opts)?;
                    store = s;
                    summary.files += r.files;
                    summary.folders += r.folders;
                    summary.bytes += r.bytes;
                    summary.removed += r.removed;
                    summary.unreadable += r.errors;
                }
                // Fold the write log back into the database so it doesn't stay gigabytes big.
                let _ = store.connection().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
                Ok(())
            })();
            if let Err(e) = outcome {
                summary.error = Some(format!("{e:#}"));
            }
            let state = app.state::<AppState>();
            if let Err(e) = state.reload_index() {
                summary.error.get_or_insert(format!("{e:#}"));
            }
            summary.seconds = started.elapsed().as_secs_f64();
            summary.finished_at = now_ms();
            *scan.current.lock().expect("lock") = None;
            *scan.last.lock().expect("lock") = Some(summary.clone());
            scan.running.store(false, SeqCst);
            let _ = app.emit("scan-finished", summary);
        })
        .map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn remove_root(state: State<'_, AppState>, path: String) -> CmdResult<u64> {
    if state.scan.running.load(SeqCst) {
        return Err("Wait for the scan to finish first.".into());
    }
    let removed = state.reader.lock().map_err(err)?.remove_root(&path).map_err(err)?;
    state.reload_index().map_err(err)?;
    Ok(removed)
}

// ---------- search ----------

#[derive(Serialize)]
pub struct Hit {
    pub id: i64,
    pub name: String,
    pub folder: String,
    pub path: String,
    pub kind: &'static str,
    pub ext: String,
    pub size: i64,
    pub modified: i64,
    /// "exact", "start" or "contains"; "filter" when only filters were used.
    pub matched: &'static str,
}

#[derive(Serialize)]
pub struct SearchResponse {
    pub query: String,
    pub words: String,
    pub chips: Vec<query::Chip>,
    pub total: usize,
    pub results: Vec<Hit>,
    pub took_ms: f64,
    /// True when nothing matched exactly and these are close (typo-tolerant) matches.
    pub close: bool,
    pub indexed: usize,
}

#[tauri::command]
pub async fn search(app: tauri::AppHandle, query: String, limit: Option<usize>) -> CmdResult<SearchResponse> {
    crate::state::off(app, move |state| search_now(state, query, limit)).await
}

fn search_now(state: &AppState, query: String, limit: Option<usize>) -> CmdResult<SearchResponse> {
    let started = Instant::now();
    let limit = limit.unwrap_or(200).min(2000);
    let parsed = query::parse(&query);
    let ix = state.index();

    let has_filter = parsed.kind.is_some() || !parsed.exts.is_empty() || parsed.after.is_some();
    let dotted: Vec<String> = parsed.exts.iter().map(|e| format!(".{e}")).collect();
    let gone = state.gone.read().map_err(err)?.clone();
    let keep = |i: usize| {
        if !gone.is_empty() && gone.contains(&ix.ids[i]) {
            return false;
        }
        if let Some(k) = parsed.kind {
            if ix.kinds[i] != k {
                return false;
            }
        }
        if !dotted.is_empty() {
            let name = ix.lower_name(i);
            if !dotted.iter().any(|d| name.ends_with(d.as_bytes())) {
                return false;
            }
        }
        if let (Some(a), Some(b)) = (parsed.after, parsed.before) {
            let m = ix.modified[i];
            if m < a || m >= b {
                return false;
            }
        }
        true
    };

    let (hits, total) = if parsed.words.trim().is_empty() && !has_filter {
        // Nothing typed: the most recently changed files.
        ix.find("", limit, |i| {
            ix.flags_of(i) & ferret_store::flags::PROJECT == 0
                && ix.kinds[i] != ferret_store::kind::CODE
                && (gone.is_empty() || !gone.contains(&ix.ids[i]))
        })
    } else {
        ix.find(&parsed.words, limit, &keep)
    };
    // Nothing found: forgive typos ("invoce" → Invoice).
    let (hits, total, close) = if total == 0 && !parsed.words.trim().is_empty() {
        let (h, t) = ix.find_close(&parsed.words, limit, &keep);
        (h, t, t > 0)
    } else {
        (hits, total, false)
    };
    let took_ms = started.elapsed().as_secs_f64() * 1000.0;

    let reader = state.reader.lock().map_err(err)?;
    let mut results = Vec::with_capacity(hits.len());
    for h in hits {
        let i = h.index;
        let name = ix.name(i).to_string();
        let folder = reader.folder_path(ix.folder_ids[i]).map_err(err)?.unwrap_or_default();
        let path = if folder.ends_with('\\') { format!("{folder}{name}") } else { format!("{folder}\\{name}") };
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        results.push(Hit {
            id: ix.ids[i],
            kind: kind::label(ix.kinds[i]),
            ext,
            size: ix.sizes[i],
            modified: ix.modified[i],
            matched: if parsed.words.trim().is_empty() {
                "filter"
            } else {
                match h.tier {
                    0 => "exact",
                    1 => "start",
                    3 => "close",
                    _ => "contains",
                }
            },
            name,
            folder,
            path,
        });
    }
    Ok(SearchResponse {
        query,
        words: parsed.words,
        chips: parsed.chips,
        total,
        results,
        took_ms,
        close,
        indexed: ix.len(),
    })
}

#[derive(Serialize)]
pub struct Details {
    pub id: i64,
    pub name: String,
    pub folder: String,
    pub path: String,
    pub kind: &'static str,
    pub ext: Option<String>,
    pub size: i64,
    pub created: Option<i64>,
    pub modified: Option<i64>,
    pub cloud_only: bool,
    pub hidden: bool,
    pub screenshot: bool,
    pub exists: bool,
}

#[tauri::command]
pub async fn details(state: State<'_, AppState>, id: i64) -> CmdResult<Option<Details>> {
    let d = state.reader.lock().map_err(err)?.file_details(id).map_err(err)?;
    Ok(d.map(|d| {
        let path = if d.folder.ends_with('\\') { format!("{}{}", d.folder, d.name) } else { format!("{}\\{}", d.folder, d.name) };
        Details {
            exists: Path::new(&path).exists(),
            id: d.id,
            kind: kind::label(d.kind),
            ext: d.ext,
            size: d.size,
            created: d.created_at,
            modified: d.modified_at,
            cloud_only: d.flags & flags::CLOUD_ONLY != 0,
            hidden: d.flags & flags::HIDDEN != 0,
            screenshot: d.flags & flags::SCREENSHOT != 0,
            name: d.name,
            folder: d.folder,
            path,
        }
    }))
}

// ---------- acting on files (read-only for the disk: open and show only) ----------

#[tauri::command]
pub fn open_path(app: AppHandle, path: String) -> CmdResult<()> {
    if !Path::new(&path).exists() {
        return Err("This file isn't there any more. It may have been moved or deleted since the last scan.".into());
    }
    app.opener().open_path(path, None::<&str>).map_err(err)
}

#[tauri::command]
pub fn reveal_path(app: AppHandle, path: String) -> CmdResult<()> {
    if !Path::new(&path).exists() {
        return Err("This file isn't there any more. It may have been moved or deleted since the last scan.".into());
    }
    app.opener().reveal_item_in_dir(path).map_err(err)
}

// ---------- windows ----------

#[tauri::command]
pub fn hide_quick(app: AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn show_quick(app: AppHandle) {
    if let Some(w) = app.get_webview_window("quick") {
        if !w.is_visible().unwrap_or(false) {
            crate::toggle_quick(&app);
        }
    }
}

#[tauri::command]
pub fn show_main(app: AppHandle, query: Option<String>) {
    crate::show_main(&app);
    if let Some(q) = query {
        let _ = app.emit_to("main", "set-query", q);
    }
}

// ---------- icons and thumbnails ----------

/// The Windows icon or thumbnail for a file, as PNG bytes. `size` is in pixels.
#[tauri::command]
pub async fn thumbnail(path: String, size: Option<u32>) -> CmdResult<tauri::ipc::Response> {
    let size = size.unwrap_or(64).clamp(16, 512);
    tauri::async_runtime::spawn_blocking(move || crate::thumbs::png(&path, size))
        .await
        .map_err(err)?
        .map(tauri::ipc::Response::new)
        .map_err(err)
}
