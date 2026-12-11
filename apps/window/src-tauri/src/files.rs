//! The Folders view: live folder listings (straight from disk, with folder sizes
//! from the index), and file actions — move, copy, rename, new folder, Recycle Bin,
//! compress, open with. Every move, copy and rename is logged so it can be undone.

use crate::organize::{free_name, log_batch, move_one};
use crate::state::AppState;
use serde::Serialize;
use std::collections::HashMap;
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::State;

type CmdResult<T> = Result<T, String>;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;

#[derive(Serialize)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub ext: String,
    /// Files: their size. Folders: what the index knows is inside (None if not indexed).
    pub size: Option<u64>,
    pub files: Option<u64>,
    pub modified: Option<i64>,
    pub hidden: bool,
}

#[derive(Serialize)]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<Entry>,
    pub indexed: bool,
}

#[derive(Serialize)]
pub struct Place {
    pub name: String,
    pub path: String,
    pub icon: &'static str,
}

#[derive(Serialize)]
pub struct Done {
    pub batch: Option<String>,
    pub done: usize,
    pub failed: usize,
    pub error: Option<String>,
}

fn norm(p: &str) -> String {
    let t = p.trim().trim_end_matches(['\\', '/']).replace('/', "\\");
    if t.len() == 2 && t.ends_with(':') { format!("{t}\\") } else { t }
}

fn ms(t: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    t.ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as i64)
}

/// Sizes of the folders directly inside `dir`, summed from the index.
fn child_sizes(state: &AppState, dir: &str) -> (HashMap<String, (u64, u64)>, bool) {
    let mut out: HashMap<String, (u64, u64)> = HashMap::new();
    let Ok(reader) = state.reader.lock() else { return (out, false) };
    let c = reader.connection();
    let base = dir.to_lowercase().trim_end_matches('\\').to_string();
    // A range on path_lc uses the index; LIKE couldn't and read every folder on each visit.
    let from = format!("{base}\\");
    let upto = format!("{base}]");
    let Ok(mut q) = c.prepare(
        "SELECT fo.path_lc, sum(f.size), count(f.id) FROM folders fo JOIN files f ON f.folder_id = fo.id AND f.deleted_at IS NULL
         WHERE fo.path_lc = ?1 OR (fo.path_lc >= ?2 AND fo.path_lc < ?3) GROUP BY fo.id",
    ) else { return (out, false) };
    let rows = q.query_map(rusqlite::params![base, from, upto], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)));
    let mut any = false;
    if let Ok(rows) = rows {
        for (p, b, n) in rows.flatten() {
            any = true;
            let p = p.trim_end_matches('\\');
            if p.len() <= base.len() {
                continue;
            }
            let rest = &p[base.len() + 1..];
            let child = rest.split('\\').next().unwrap_or(rest).to_string();
            let e = out.entry(child).or_default();
            e.0 += b as u64;
            e.1 += n as u64;
        }
    }
    (out, any)
}

#[tauri::command]
pub async fn list_dir(app: tauri::AppHandle, path: String, hidden: Option<bool>) -> CmdResult<Listing> {
    crate::state::off(app, move |state| list_dir_now(state, path, hidden)).await
}

fn list_dir_now(state: &AppState, path: String, hidden: Option<bool>) -> CmdResult<Listing> {
    let path = norm(&path);
    let rd = std::fs::read_dir(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "That folder isn't there any more.".to_string(),
        std::io::ErrorKind::PermissionDenied => "Windows doesn't let Ferret open this folder.".to_string(),
        _ => e.to_string(),
    })?;
    let show_hidden = hidden.unwrap_or(false);
    let (sizes, indexed) = child_sizes(&state, &path);
    let mut entries = vec![];
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        let attrs = md.file_attributes();
        let hid = attrs & (HIDDEN | SYSTEM) != 0;
        let name = e.file_name().to_string_lossy().into_owned();
        if (hid || name.starts_with('$')) && !show_hidden {
            continue;
        }
        let dir = md.is_dir();
        let (size, files) = if dir {
            match sizes.get(&name.to_lowercase()) {
                Some((b, n)) => (Some(*b), Some(*n)),
                None if indexed => (Some(0), Some(0)),
                None => (None, None),
            }
        } else {
            (Some(md.len()), None)
        };
        entries.push(Entry {
            ext: if dir { String::new() } else { Path::new(&name).extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default() },
            path: e.path().to_string_lossy().into_owned(),
            name,
            dir,
            size,
            files,
            modified: ms(md.modified()),
            hidden: hid,
        });
    }
    entries.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let parent = Path::new(&path).parent().map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.is_empty());
    Ok(Listing { path, parent, entries, indexed })
}

#[tauri::command]
pub fn places() -> Vec<Place> {
    let mut v = vec![];
    let mut add = |name: &str, p: Option<PathBuf>, icon: &'static str| {
        if let Some(p) = p.filter(|p| p.is_dir()) {
            v.push(Place { name: name.into(), path: p.to_string_lossy().into_owned(), icon });
        }
    };
    add("Desktop", dirs::desktop_dir(), "desktop");
    add("Downloads", dirs::download_dir(), "download");
    add("Documents", dirs::document_dir(), "doc");
    add("Pictures", dirs::picture_dir(), "image");
    add("Videos", dirs::video_dir(), "video");
    add("Music", dirs::audio_dir(), "music");
    v
}

fn check_dest(dest: &Path, src: &Path) -> Result<(), String> {
    if !dest.is_dir() {
        return Err("Pick a folder to put them in.".into());
    }
    let d = dest.to_string_lossy().to_lowercase();
    let s = src.to_string_lossy().to_lowercase();
    if d == s || d.starts_with(&(s + "\\")) {
        return Err("A folder can't go inside itself.".into());
    }
    Ok(())
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    // A junction or symlink can't be copied faithfully: stop, so a move never deletes
    // what it didn't copy (the original stays as it was).
    if std::fs::symlink_metadata(from)?.file_type().is_symlink() {
        return Err(std::io::Error::other(format!(
            "\u{201c}{}\u{201d} is a link to another folder, so Ferret can't move it to another drive. Move it in File Explorer.",
            from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        )));
    }
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Move or copy files and folders into `dest`. Names that are taken get " (2)".
#[tauri::command]
pub async fn transfer(app: tauri::AppHandle, paths: Vec<String>, dest: String, copy: bool) -> CmdResult<Done> {
    crate::state::off(app, move |state| transfer_now(state, paths, dest, copy)).await
}

fn transfer_now(state: &AppState, paths: Vec<String>, dest: String, copy: bool) -> CmdResult<Done> {
    let dest_p = PathBuf::from(norm(&dest));
    let mut done = vec![];
    let mut failed = 0;
    let mut error = None;
    for p in &paths {
        let from = PathBuf::from(p);
        if let Err(e) = check_dest(&dest_p, &from) {
            error = Some(e);
            failed += 1;
            continue;
        }
        if !copy && from.parent().map(|x| x == dest_p).unwrap_or(false) {
            continue; // already there
        }
        let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let to = free_name(&dest_p, &name);
        let r = if copy {
            copy_tree(&from, &to).inspect_err(|_| {
                if to.is_dir() {
                    let _ = std::fs::remove_dir_all(&to); // no half copy left behind
                }
            })
        } else if from.is_dir() {
            std::fs::rename(&from, &to).or_else(|_| match copy_tree(&from, &to) {
                Ok(()) => std::fs::remove_dir_all(&from),
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&to); // no half copy left behind; the original is untouched
                    Err(e)
                }
            })
        } else {
            move_one(&from, &to)
        };
        match r {
            Ok(()) => done.push((from.to_string_lossy().into_owned(), to.to_string_lossy().into_owned())),
            Err(e) => {
                failed += 1;
                error = Some(e.to_string());
            }
        }
    }
    let n = done.len();
    if !copy {
        // The old places are empty now; the new ones show up after the next scan.
        state.forget(&done.iter().map(|(from, _)| from.clone()).collect::<Vec<_>>());
    }
    let batch = (n > 0).then(|| {
        let title = format!("{} {n} item{}", if copy { "Copied" } else { "Moved" }, if n == 1 { "" } else { "s" });
        log_batch(&state, &title, &dest_p.to_string_lossy(), done, copy)
    });
    Ok(Done { batch, done: n, failed, error })
}

fn bad_name(name: &str) -> bool {
    name.trim().is_empty() || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) || name.ends_with('.') || name.ends_with(' ')
}

/// Rename many files at once. `names` pairs with `paths`.
#[tauri::command]
pub async fn rename_paths(state: State<'_, AppState>, paths: Vec<String>, names: Vec<String>) -> CmdResult<Done> {
    if paths.len() != names.len() {
        return Err("Names don't match the files.".into());
    }
    let mut done = vec![];
    let mut failed = 0;
    let mut error = None;
    for (p, n) in paths.iter().zip(names.iter()) {
        let from = PathBuf::from(p);
        if bad_name(n) {
            failed += 1;
            error = Some(format!("\u{201c}{n}\u{201d} can't be a file name in Windows."));
            continue;
        }
        if from.file_name().map(|x| x.to_string_lossy() == n.as_str()).unwrap_or(false) {
            continue;
        }
        let to = from.with_file_name(n);
        let same_but_case = to.to_string_lossy().to_lowercase() == from.to_string_lossy().to_lowercase();
        if to.exists() && !same_but_case {
            failed += 1;
            error = Some(format!("There is already a \u{201c}{n}\u{201d} here."));
            continue;
        }
        match std::fs::rename(&from, &to) {
            Ok(()) => done.push((p.clone(), to.to_string_lossy().into_owned())),
            Err(e) => {
                failed += 1;
                error = Some(e.to_string());
            }
        }
    }
    let n = done.len();
    state.forget(&done.iter().map(|(from, _)| from.clone()).collect::<Vec<_>>());
    let batch = (n > 0).then(|| log_batch(&state, &format!("Renamed {n} item{}", if n == 1 { "" } else { "s" }), "", done, false));
    Ok(Done { batch, done: n, failed, error })
}

#[tauri::command]
pub async fn new_folder(parent: String, name: Option<String>) -> CmdResult<String> {
    let dir = PathBuf::from(norm(&parent));
    let name = name.filter(|n| !bad_name(n)).unwrap_or_else(|| "New folder".into());
    let p = free_name(&dir, &name);
    std::fs::create_dir(&p).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn recycle_paths(state: State<'_, AppState>, paths: Vec<String>) -> CmdResult<usize> {
    let refs: Vec<&str> = paths.iter().map(|s| s.as_str()).filter(|p| Path::new(p).exists()).collect();
    if !refs.is_empty() {
        crate::thumbs::to_recycle_bin(&refs).map_err(|e| e.to_string())?;
    }
    // Everything no longer on disk leaves Ferret's lists: what just went to the Recycle Bin,
    // and anything already deleted outside Ferret since the last scan.
    let gone: Vec<String> = paths.iter().filter(|p| !Path::new(p).exists()).cloned().collect();
    state.forget(&gone);
    Ok(refs.len())
}

/// Text for inside a PowerShell '...' string. PowerShell also ends a quote at the curly
/// quotes ‘ ’ ‚ ‛, so a file named `a’;calc;’.jpg` could otherwise run a command.
pub fn ps_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
        out.push(c);
    }
    out
}

/// Zip the items into "<first name>.zip" next to them.
#[tauri::command]
pub async fn compress(paths: Vec<String>) -> CmdResult<String> {
    let first = PathBuf::from(paths.first().ok_or("Nothing picked.")?);
    let dir = first.parent().ok_or("Can't zip a drive.")?.to_path_buf();
    let stem = if paths.len() == 1 { first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("Archive".into()) } else { "Archive".into() };
    let zip = free_name(&dir, &format!("{stem}.zip"));
    let list = paths.iter().map(|p| format!("'{}'", crate::files::ps_quote(p))).collect::<Vec<_>>().join(",");
    let cmd = format!("Compress-Archive -LiteralPath {list} -DestinationPath '{}' -CompressionLevel Optimal", ps_quote(&zip.to_string_lossy()));
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() || !zip.exists() {
        return Err(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("Couldn't make the zip.").to_string());
    }
    Ok(zip.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn open_with(path: String) -> CmdResult<()> {
    std::process::Command::new("rundll32.exe")
        .args(["shell32.dll,OpenAs_RunDLL", &path])
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn properties(path: String) -> CmdResult<()> {
    // Explorer's own Properties sheet.
    let cmd = format!("$s=(New-Object -ComObject Shell.Application); $f=$s.Namespace((Split-Path -LiteralPath '{0}')); $f.ParseName((Split-Path -Leaf -LiteralPath '{0}')).InvokeVerb('properties'); Start-Sleep 60", ps_quote(&path));
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Opens a terminal in a folder: Windows Terminal if it is installed, else PowerShell.
#[tauri::command]
pub async fn open_terminal(path: String) -> CmdResult<()> {
    let dir = PathBuf::from(&path);
    let dir = if dir.is_dir() { dir } else { dir.parent().map(Path::to_path_buf).ok_or("No folder to open")? };
    if !dir.is_dir() {
        return Err("That folder no longer exists".into());
    }
    // "-d ." with the folder as working directory: wt reads ';' in its arguments as a
    // command separator, so a folder named "x; calc" must never be passed to it.
    if std::process::Command::new("wt.exe").args(["-d", "."]).current_dir(&dir).spawn().is_ok() {
        return Ok(());
    }
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    std::process::Command::new("powershell.exe")
        .arg("-NoExit")
        .current_dir(&dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The last few moves, copies and renames, newest first, for the Undo button.
#[tauri::command]
pub async fn history(state: State<'_, AppState>) -> CmdResult<Vec<crate::organize::Batch>> {
    Ok(crate::organize::recent_batches(&state, 30).into_iter().take(20).collect())
}

/// First lines of a text file for the Space preview.
#[tauri::command]
pub async fn peek_text(path: String) -> CmdResult<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 16 * 1024];
    let n = f.read(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(n);
    if buf.iter().take(2000).filter(|b| **b == 0).count() > 2 {
        return Err("binary".into());
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}
