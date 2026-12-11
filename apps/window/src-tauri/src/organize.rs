//! "Ferret noticed": files that belong somewhere else, moving them, undo, and
//! autopilot rules.
//!
//! Suggestions come from signals the index already has: names (WhatsApp and
//! screen-recording patterns, bill words), the screenshot flag, loose files on the
//! Desktop, and names that match a folder you already made ("wedding_012.jpg" in
//! Downloads, next to your "Wedding Photos" folder). Nothing leaves this PC.
//!
//! Moves never overwrite: a name that is taken gets " (2)". Every batch is logged
//! in moves.json next to the index so it can be undone. "Always do this" stores the
//! suggestion's id in rules.json; `autopilot` applies those after each index update.

use crate::state::AppState;
use ferret_store::kind;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::State;

type CmdResult<T> = Result<T, String>;
const DAY: i64 = 86_400_000;

#[derive(Serialize, Clone)]
pub struct Suggestion {
    pub id: String,
    /// "desktop", "screenshots", "recordings", "whatsapp", "bills" or "match".
    pub kind: &'static str,
    pub title: String,
    pub why: String,
    pub dest: String,
    pub verb: String,
    pub count: usize,
    pub bytes: u64,
    /// Drive letter most of the files are on.
    pub drive: String,
    /// A few file paths for thumbnails.
    pub sample: Vec<String>,
    pub auto: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Batch {
    pub id: String,
    pub at: i64,
    pub title: String,
    pub dest: String,
    pub moves: Vec<(String, String)>,
    pub undone: bool,
    /// Copies are undone by sending the copy to the Recycle Bin.
    #[serde(default)]
    pub copy: bool,
}

#[derive(Serialize)]
pub struct Applied {
    pub batch: String,
    pub moved: usize,
    pub failed: usize,
}

struct Row {
    path: String,
    folder_lc: String,
    name: String,
    ext: String,
    size: u64,
    kind: u8,
    flags: i64,
    created: i64,
}

fn plans() -> &'static Mutex<HashMap<String, (Suggestion, Vec<(PathBuf, PathBuf)>)>> {
    static P: OnceLock<Mutex<HashMap<String, (Suggestion, Vec<(PathBuf, PathBuf)>)>>> = OnceLock::new();
    P.get_or_init(|| Mutex::new(HashMap::new()))
}

fn data_file(state: &AppState, name: &str) -> PathBuf {
    state.db_path.with_file_name(name)
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(p: &Path) -> T {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(p: &Path, v: &T) {
    if let Ok(b) = serde_json::to_vec_pretty(v) {
        let _ = std::fs::write(p, b);
    }
}

fn lc(p: &Path) -> String {
    p.to_string_lossy().to_lowercase().trim_end_matches('\\').to_string()
}

fn under(path_lc: &str, dir_lc: &str) -> bool {
    !dir_lc.is_empty() && (path_lc == dir_lc || path_lc.starts_with(&(dir_lc.to_string() + "\\")))
}

/// A top-level folder with this name on the same drive wins over the user folder,
/// so E: files stay on E: ("E:\Videos" rather than "C:\Users\you\Videos").
fn home_for(drive: char, name: &str, fallback: Option<PathBuf>) -> Option<PathBuf> {
    let local = PathBuf::from(format!("{drive}:\\{name}"));
    if local.is_dir() {
        return Some(local);
    }
    fallback
}

fn tokens(s: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "photo", "photos", "image", "images", "file", "files", "final", "copy", "document", "documents", "video", "videos", "download",
        "downloads", "untitled", "scan", "screenshot", "screenshots", "new", "folder", "desktop", "pictures", "picture", "music", "users",
        "program", "windows", "backup", "temp", "data", "export", "edit", "draft", "test", "public", "camera", "whatsapp", "with", "from",
        "this", "that", "your", "misc", "other", "stuff", "work", "personal", "project", "projects", "2020", "2021", "2022", "2023",
        "2024", "2025", "2026", "2027",
    ];
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 4 && !t.chars().all(|c| c.is_ascii_digit()) && !STOP.contains(t))
        .map(String::from)
        .collect()
}

fn is_wa(name: &str) -> bool {
    let n = name.to_uppercase();
    ["IMG-", "VID-", "AUD-", "PTT-", "DOC-", "STK-"].iter().any(|p| n.starts_with(p)) && n.contains("-WA")
}

fn is_recording(name: &str) -> bool {
    let n = name.to_lowercase();
    if n.starts_with("screen recording") || n.starts_with("screenrecorder") || n.contains("screen capture") {
        return true;
    }
    // OBS default: 2024-03-02 14-05-11.mkv ; Xbox Game Bar: "App 2024-03-02 14-05-11.mp4"
    let b = n.as_bytes();
    b.windows(19).any(|w| {
        w.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b' ',
            13 | 16 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
    })
}

fn is_bill(name: &str) -> bool {
    let n = name.to_lowercase();
    ["invoice", "receipt", "bill_", "bill-", "bill ", "statement", "payslip", "pay slip", "salary slip", "challan", "tax invoice", "e-receipt"].iter().any(|w| n.contains(w))
}

fn unique_dest(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    if !p.exists() {
        return p;
    }
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = Path::new(name).extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 2..1000 {
        let q = dir.join(format!("{stem} ({i}){ext}"));
        if !q.exists() {
            return q;
        }
    }
    dir.join(format!("{stem} (copy){ext}"))
}

/// Move one file; across drives it is copied, checked and then removed.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(d) = to.parent() {
        std::fs::create_dir_all(d)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let n = std::fs::copy(from, to)?;
    if n != std::fs::metadata(from)?.len() {
        let _ = std::fs::remove_file(to);
        return Err(std::io::Error::other("copy was incomplete"));
    }
    std::fs::remove_file(from)
}

fn letter(p: &str) -> String {
    p.chars().next().map(|c| format!("{}:", c.to_ascii_uppercase())).unwrap_or_default()
}

fn pretty(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    match dirs::home_dir() {
        Some(h) if s.to_lowercase().starts_with(&h.to_string_lossy().to_lowercase()) => format!("~{}", &s[h.to_string_lossy().len()..]),
        _ => s,
    }
}

fn load_rows(state: &AppState) -> CmdResult<(Vec<Row>, Vec<(String, String, u64)>)> {
    let reader = state.reader.lock().map_err(|e| e.to_string())?;
    let c = reader.connection();
    let mut q = c
        .prepare(
            "SELECT fo.path, fo.path_lc, f.name, coalesce(lower(f.ext),''), f.size, f.kind, f.flags, coalesce(f.created_at, f.modified_at, 0)
             FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE f.deleted_at IS NULL AND (f.flags & 32) = 0",
        )
        .map_err(|e| e.to_string())?;
    let rows: Vec<Row> = q
        .query_map([], |r| {
            let p: String = r.get(0)?;
            let name: String = r.get(2)?;
            let sep = if p.ends_with('\\') { "" } else { "\\" };
            Ok(Row {
                path: format!("{p}{sep}{name}"),
                folder_lc: r.get::<_, String>(1)?.trim_end_matches('\\').to_string(),
                name,
                ext: r.get(3)?,
                size: r.get::<_, i64>(4)? as u64,
                kind: r.get::<_, i64>(5)? as u8,
                flags: r.get(6)?,
                created: r.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    // Folders you made, with how many files are directly inside, for name matching.
    let mut f = c
        .prepare("SELECT fo.path, fo.name, count(f.id) FROM folders fo JOIN files f ON f.folder_id = fo.id AND f.deleted_at IS NULL AND (f.flags & 32) = 0 GROUP BY fo.id HAVING count(f.id) >= 3")
        .map_err(|e| e.to_string())?;
    let folders = f
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? as u64)))
        .map_err(|e| e.to_string())?
        .flatten()
        .collect();
    Ok((rows, folders))
}

fn ai_error() -> &'static Mutex<Option<String>> {
    static E: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    E.get_or_init(|| Mutex::new(None))
}

#[derive(Serialize)]
pub struct SuggestionList {
    pub items: Vec<Suggestion>,
    pub ai_on: bool,
    pub ai_error: Option<String>,
}

fn build(state: &AppState) -> CmdResult<Vec<Suggestion>> {
    let (rows, folders) = load_rows(state)?;
    let desktop = dirs::desktop_dir().map(|p| lc(&p)).unwrap_or_default();
    let downloads = dirs::download_dir().map(|p| lc(&p)).unwrap_or_default();
    let documents = dirs::document_dir();
    let pictures = dirs::picture_dir();
    let videos = dirs::video_dir();
    let rules: Vec<String> = read_json(&data_file(state, "rules.json"));
    let now = ferret_store::now_ms();

    let mut out: Vec<(Suggestion, Vec<(PathBuf, PathBuf)>)> = vec![];
    let mut taken: HashSet<String> = HashSet::new();
    let mut push = |kind: &'static str, id: String, title: String, why: String, dest_label: String, verb: String, moves: Vec<(PathBuf, PathBuf, u64)>, taken: &mut HashSet<String>| {
        let moves: Vec<(PathBuf, PathBuf, u64)> = moves.into_iter().filter(|(f, _, _)| taken.insert(lc(f))).collect();
        if moves.len() < 3 {
            return;
        }
        let bytes = moves.iter().map(|m| m.2).sum();
        let mut drives: HashMap<String, usize> = HashMap::new();
        for m in &moves {
            *drives.entry(letter(&m.0.to_string_lossy())).or_default() += 1;
        }
        let drive = drives.into_iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or_default();
        let s = Suggestion {
            auto: rules.contains(&id),
            id,
            kind,
            title,
            why,
            dest: dest_label,
            verb,
            count: moves.len(),
            bytes,
            drive,
            sample: moves.iter().take(6).map(|m| m.0.to_string_lossy().into_owned()).collect(),
        };
        out.push((s, moves.into_iter().map(|(a, b, _)| (a, b)).collect()));
    };
    let drive_of = |p: &str| p.chars().next().unwrap_or('C').to_ascii_uppercase();

    // 0. AI: loose photos grouped by time, matched to your photo folders by Claude.
    {
        let pics = pictures.as_ref().map(|p| lc(p)).unwrap_or_default();
        let loose = |r: &Row| under(&r.folder_lc, &downloads) || r.folder_lc == desktop || r.folder_lc == pics;
        let photos: Vec<crate::ai::Photo> = rows
            .iter()
            .filter(|r| r.kind == kind::IMAGE && r.flags & 1 == 0 && !is_wa(&r.name) && !r.name.to_lowercase().starts_with("screenshot") && r.size > 30_000 && loose(r))
            .map(|r| crate::ai::Photo { path: r.path.clone(), at: r.created, size: r.size })
            .collect();
        // Folders that already hold photos (not the loose places themselves).
        let mut counts: HashMap<String, (String, usize)> = HashMap::new();
        for r in rows.iter().filter(|r| r.kind == kind::IMAGE && !loose(r) && !r.folder_lc.contains("\\appdata\\") && !r.folder_lc.contains("screenshot")) {
            let dir = Path::new(&r.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            counts.entry(r.folder_lc.clone()).or_insert((dir, 0)).1 += 1;
        }
        let mut folders: Vec<(String, String)> = counts
            .into_values()
            .filter(|(_, n)| *n >= 5)
            .map(|(p, _)| {
                let name = Path::new(&p).components().rev().take(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" \u{203a} ");
                (p, name)
            })
            .collect();
        folders.sort_by(|a, b| a.1.cmp(&b.1));
        folders.truncate(120);
        let (groups, err) = crate::ai::match_photos(state, photos, folders);
        *ai_error().lock().unwrap() = err;
        for g in groups {
            let a = &g.answer;
            let (dest, why) = match (&a.folder, pictures.as_ref()) {
                // An existing folder the model picked: only a real folder inside the user's home.
                (Some(f), _) if a.confidence >= 0.6 && in_home_dir(f) => {
                    let name = Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    (PathBuf::from(f), format!("Ferret looked at a few of them. They fit your \u{201c}{name}\u{201d} folder."))
                }
                // The model's name becomes one plain folder name inside Pictures, nothing more
                // ("..\\x" or "C:\\Windows" must never steer a move).
                (_, Some(p)) if safe_folder_name(&a.new_name).is_some() && a.confidence >= 0.5 => (p.join(safe_folder_name(&a.new_name).unwrap()), format!("Ferret looked at a few of them. None of your folders fit, so a new one in Pictures.")),
                _ => continue,
            };
            let n = g.photos.len();
            let moves = g.photos.iter().map(|p| (PathBuf::from(&p.path), unique_dest(&dest, Path::new(&p.path).file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default().as_str()), p.size)).collect();
            push("ai", format!("ai:{}", g.key), format!("{n} {}", a.label), why, pretty(&dest), format!("Move {n} photos"), moves, &mut taken);
        }
    }

    // 1. Downloads that match a folder you already made.
    {
        let mut by_token: HashMap<String, (String, String, u64)> = HashMap::new();
        for (path, name, n) in &folders {
            let pl = path.to_lowercase();
            if under(&pl, &downloads) || pl.contains("\\appdata\\") || pl.contains("\\program files") || pl.contains("\\windows\\") {
                continue;
            }
            for t in tokens(name) {
                let e = by_token.entry(t).or_insert_with(|| (path.clone(), name.clone(), 0));
                if *n > e.2 {
                    *e = (path.clone(), name.clone(), *n);
                }
            }
        }
        let mut groups: HashMap<String, (String, String, Vec<(PathBuf, PathBuf, u64)>)> = HashMap::new();
        for r in rows.iter().filter(|r| under(&r.folder_lc, &downloads) && now - r.created < 120 * DAY) {
            if let Some((dir, fname, _)) = tokens(&r.name).iter().find_map(|t| by_token.get(t)) {
                let d = PathBuf::from(dir);
                let g = groups.entry(dir.to_lowercase()).or_insert_with(|| (dir.clone(), fname.clone(), vec![]));
                g.2.push((PathBuf::from(&r.path), unique_dest(&d, &r.name), r.size));
            }
        }
        for (key, (dir, fname, moves)) in groups {
            let n = moves.len();
            push(
                "match",
                format!("match:{key}"),
                format!("{n} downloads belong in {fname}"),
                format!("Their names match your \u{201c}{fname}\u{201d} folder, but they are still sitting in Downloads."),
                pretty(Path::new(&dir)),
                format!("Move {n} files"),
                moves,
                &mut taken,
            );
        }
    }

    // 2. Bills and invoices loose in Downloads, Desktop or Documents.
    {
        let existing = folders
            .iter()
            .filter(|(p, n, _)| {
                let n = n.to_lowercase();
                !p.to_lowercase().contains("\\appdata\\") && (n.contains("invoice") || n.contains("bill") || n.contains("receipt"))
            })
            .max_by_key(|f| f.2)
            .map(|f| PathBuf::from(&f.0));
        let dest = existing.clone().or_else(|| documents.clone().map(|d| d.join("Bills")));
        if let Some(dest) = dest {
            let dl = lc(&dest);
            let doc = documents.as_ref().map(|d| lc(d)).unwrap_or_default();
            let moves: Vec<_> = rows
                .iter()
                .filter(|r| (r.ext == "pdf" || r.kind == kind::IMAGE) && is_bill(&r.name) && !under(&r.folder_lc, &dl))
                .filter(|r| under(&r.folder_lc, &downloads) || r.folder_lc == desktop || r.folder_lc == doc)
                .map(|r| (PathBuf::from(&r.path), unique_dest(&dest, &r.name), r.size))
                .collect();
            let n = moves.len();
            let why = if existing.is_some() { "Found by their names, next to the bills folder you already have." } else { "Found by their names in Downloads, Desktop and Documents." };
            push("bills", "bills".into(), format!("{n} bills and invoices lying around"), why.into(), pretty(&dest), format!("Gather {n} files"), moves, &mut taken);
        }
    }

    // 3. WhatsApp photos and videos saved outside a WhatsApp folder.
    {
        let mut moves = vec![];
        for r in rows.iter().filter(|r| is_wa(&r.name) && !r.folder_lc.contains("whatsapp")) {
            let d = drive_of(&r.path);
            let base = if r.kind == kind::VIDEO { home_for(d, "Videos", videos.clone()) } else { home_for(d, "Pictures", pictures.clone()) };
            if let Some(b) = base {
                let dir = b.join("WhatsApp");
                moves.push((PathBuf::from(&r.path), unique_dest(&dir, &r.name), r.size));
            }
        }
        let n = moves.len();
        let dest = pictures.clone().map(|p| pretty(&p.join("WhatsApp"))).unwrap_or_default();
        push("whatsapp", "whatsapp".into(), format!("{n} WhatsApp photos and videos"), "Saved from chats into Downloads and other folders. Ferret knows them by their names.".into(), dest, format!("Move {n} files"), moves, &mut taken);
    }

    // 4. Screen recordings spread over several folders.
    {
        let recs: Vec<&Row> = rows.iter().filter(|r| r.kind == kind::VIDEO && is_recording(&r.name) && !r.folder_lc.ends_with("screen recordings")).collect();
        let folders_n = recs.iter().map(|r| r.folder_lc.clone()).collect::<HashSet<_>>().len();
        if folders_n >= 2 {
            let mut moves = vec![];
            for r in recs {
                if let Some(b) = home_for(drive_of(&r.path), "Videos", videos.clone()) {
                    moves.push((PathBuf::from(&r.path), unique_dest(&b.join("Screen recordings"), &r.name), r.size));
                }
            }
            let n = moves.len();
            let dest = videos.clone().map(|p| pretty(&p.join("Screen recordings"))).unwrap_or_default();
            push("recordings", "recordings".into(), format!("Screen recordings in {folders_n} folders"), "OBS, Xbox Game Bar and Snipping Tool each save to their own folder.".into(), dest, format!("Gather {n} videos"), moves, &mut taken);
        }
    }

    // 5. Screenshots spread over several folders.
    {
        let shots: Vec<&Row> = rows
            .iter()
            .filter(|r| r.kind == kind::IMAGE && (r.flags & 1 == 1 || r.name.to_lowercase().starts_with("screenshot")) && !r.folder_lc.contains("screenshot"))
            .collect();
        let folders_n = shots.iter().map(|r| r.folder_lc.clone()).collect::<HashSet<_>>().len();
        if folders_n >= 2 && shots.len() >= 10 {
            let mut moves = vec![];
            for r in shots {
                if let Some(b) = home_for(drive_of(&r.path), "Pictures", pictures.clone()) {
                    moves.push((PathBuf::from(&r.path), unique_dest(&b.join("Screenshots"), &r.name), r.size));
                }
            }
            let n = moves.len();
            let dest = pictures.clone().map(|p| pretty(&p.join("Screenshots"))).unwrap_or_default();
            push("screenshots", "screenshots".into(), format!("{n} screenshots in {folders_n} folders"), "Kept together, they stay easy to find. The text inside stays searchable.".into(), dest, format!("Gather {n} screenshots"), moves, &mut taken);
        }
    }

    // 6. Loose files on the Desktop.
    {
        const KEEP: &[&str] = &["lnk", "url", "ini", "appref-ms"];
        let loose: Vec<&Row> = rows.iter().filter(|r| r.folder_lc == desktop && !KEEP.contains(&r.ext.as_str())).collect();
        if loose.len() >= 12 {
            let month = chrono::Local::now().format("%B %Y").to_string();
            let mut moves = vec![];
            for r in loose {
                let base = match r.kind {
                    kind::IMAGE => pictures.clone(),
                    kind::VIDEO => videos.clone(),
                    kind::INSTALLER | kind::ARCHIVE => dirs::download_dir(),
                    _ => documents.clone(),
                };
                if let Some(b) = base {
                    moves.push((PathBuf::from(&r.path), unique_dest(&b.join(format!("From Desktop {month}")), &r.name), r.size));
                }
            }
            let n = moves.len();
            push("desktop", "desktop".into(), format!("{n} loose files on your Desktop"), "Photos go to Pictures, videos to Videos, the rest to Documents. Shortcuts stay.".into(), format!("Sorted into \u{201c}From Desktop {month}\u{201d}"), "Tidy the Desktop".into(), moves, &mut taken);
        }
    }

    let mut list: Vec<Suggestion> = out.iter().map(|x| x.0.clone()).collect();
    list.sort_by(|a, b| b.count.cmp(&a.count));
    *plans().lock().unwrap() = out.into_iter().map(|(s, m)| (s.id.clone(), (s, m))).collect();
    Ok(list)
}

fn apply_plan(state: &AppState, id: &str) -> CmdResult<Applied> {
    let (s, moves) = plans().lock().unwrap().get(id).cloned().ok_or("Look again first; that suggestion is out of date.")?;
    let mut done = vec![];
    let mut failed = 0;
    for (from, to) in moves {
        if !from.exists() {
            failed += 1;
            continue;
        }
        let to = if to.exists() { unique_dest(to.parent().unwrap_or(Path::new(".")), &to.file_name().unwrap_or_default().to_string_lossy()) } else { to };
        match move_file(&from, &to) {
            Ok(()) => done.push((from.to_string_lossy().into_owned(), to.to_string_lossy().into_owned())),
            Err(_) => failed += 1,
        }
    }
    state.forget(&done.iter().map(|(from, _)| from.clone()).collect::<Vec<_>>());
    let batch = log_batch(state, &s.title, &s.dest, done.clone(), false);
    plans().lock().unwrap().remove(id);
    Ok(Applied { batch, moved: done.len(), failed })
}

#[tauri::command]
pub async fn suggestions(app: tauri::AppHandle) -> CmdResult<SuggestionList> {
    crate::state::off(app, move |state| suggestions_now(state)).await
}

fn suggestions_now(state: &AppState) -> CmdResult<SuggestionList> {
    let items = build(&state)?;
    let s = crate::ai::settings(&state);
    Ok(SuggestionList { items, ai_on: s.enabled && !s.key.is_empty(), ai_error: ai_error().lock().unwrap().clone() })
}

#[tauri::command]
pub async fn apply_suggestion(app: tauri::AppHandle, id: String) -> CmdResult<Applied> {
    crate::state::off(app, move |state| apply_suggestion_now(state, id)).await
}

fn apply_suggestion_now(state: &AppState, id: String) -> CmdResult<Applied> {
    apply_plan(&state, &id)
}

/// Record moves (or copies) so they can be undone; returns the batch id.
pub fn log_batch(state: &AppState, title: &str, dest: &str, moves: Vec<(String, String)>, copy: bool) -> String {
    let id = format!("b{}", ferret_store::now_ms());
    let path = data_file(state, "moves.json");
    let mut log: Vec<Batch> = read_json(&path);
    log.push(Batch { id: id.clone(), at: ferret_store::now_ms(), title: title.into(), dest: dest.into(), moves, undone: false, copy });
    if log.len() > 300 {
        log.drain(..log.len() - 300);
    }
    write_json(&path, &log);
    id
}

pub fn move_one(from: &Path, to: &Path) -> std::io::Result<()> {
    move_file(from, to)
}

fn in_home_dir(f: &str) -> bool {
    let p = Path::new(f);
    let home = dirs::home_dir().map(|h| h.to_string_lossy().to_lowercase()).unwrap_or_default();
    !home.is_empty() && p.is_dir() && !f.contains("..") && f.to_lowercase().starts_with(&format!("{home}\\"))
}

/// One plain folder name from a model's suggestion, or None if nothing safe is left.
fn safe_folder_name(s: &str) -> Option<String> {
    let clean: String = s.chars().filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']).trim().to_string();
    (!clean.is_empty() && clean != "." && clean != ".." && clean.len() <= 80).then_some(clean)
}

pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    unique_dest(dir, name)
}

/// Put a batch back where it came from. Files moved again since are left alone.
#[tauri::command]
pub async fn undo_batch(state: State<'_, AppState>, batch: String) -> CmdResult<usize> {
    let path = data_file(&state, "moves.json");
    let mut log: Vec<Batch> = read_json(&path);
    let b = log.iter_mut().find(|b| b.id == batch).ok_or("That move is no longer in the history.")?;
    let mut back = 0;
    if b.copy {
        let copies: Vec<&str> = b.moves.iter().map(|m| m.1.as_str()).filter(|p| Path::new(p).exists()).collect();
        back = copies.len();
        crate::thumbs::to_recycle_bin(&copies).map_err(|e| e.to_string())?;
        b.undone = true;
        write_json(&path, &log);
        return Ok(back);
    }
    let mut failed = 0;
    let mut moved_back = vec![];
    for (from, to) in b.moves.iter().rev() {
        let (fp, tp) = (Path::new(from), Path::new(to));
        if !tp.exists() || fp.exists() {
            continue; // moved again since, or something new took its place: left alone
        }
        if let Some(d) = fp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let r = if tp.is_dir() {
            std::fs::rename(tp, fp).or_else(|_| match crate::files::copy_tree(tp, fp) {
                Ok(()) => std::fs::remove_dir_all(tp),
                Err(e) => {
                    let _ = std::fs::remove_dir_all(fp);
                    Err(e)
                }
            })
        } else {
            move_file(tp, fp)
        };
        match r {
            Ok(()) => {
                back += 1;
                moved_back.push(to.clone());
            }
            Err(_) => failed += 1,
        }
    }
    // Only gone from the history when everything went back. Re-read the log first: a
    // move logged while this undo ran must not be lost.
    let mut fresh: Vec<Batch> = read_json(&path);
    if let Some(x) = fresh.iter_mut().find(|x| x.id == batch) {
        x.undone = failed == 0;
    }
    write_json(&path, &fresh);
    state.forget(&moved_back);
    if failed > 0 {
        return Err(format!("Put {back} back; {failed} couldn't be moved (in use or no permission). Try Undo again."));
    }
    Ok(back)
}

#[tauri::command]
pub async fn set_rule(state: State<'_, AppState>, id: String, on: bool) -> CmdResult<()> {
    let path = data_file(&state, "rules.json");
    let mut rules: Vec<String> = read_json(&path);
    rules.retain(|r| r != &id);
    if on {
        rules.push(id);
    }
    write_json(&path, &rules);
    Ok(())
}

/// After an index update: apply every suggestion that has "Always do this" on.
#[tauri::command]
pub async fn autopilot(app: tauri::AppHandle) -> CmdResult<Vec<Batch>> {
    crate::state::off(app, move |state| autopilot_now(state)).await
}

fn autopilot_now(state: &AppState) -> CmdResult<Vec<Batch>> {
    let rules: Vec<String> = read_json(&data_file(&state, "rules.json"));
    if rules.is_empty() {
        return Ok(vec![]);
    }
    let list = build(&state)?;
    let mut out = vec![];
    for s in list.iter().filter(|s| rules.contains(&s.id)) {
        if let Ok(a) = apply_plan(&state, &s.id) {
            if a.moved > 0 {
                let log: Vec<Batch> = read_json(&data_file(&state, "moves.json"));
                if let Some(b) = log.into_iter().find(|b| b.id == a.batch) {
                    out.push(b);
                }
            }
        }
    }
    Ok(out)
}

/// Batches from the last `days` days, newest first (for "New this week").
pub fn recent_batches(state: &AppState, days: i64) -> Vec<Batch> {
    let now = ferret_store::now_ms();
    let mut v: Vec<Batch> = read_json(&data_file(state, "moves.json"));
    v.retain(|b| !b.undone && now - b.at < days * DAY);
    v.reverse();
    v
}
