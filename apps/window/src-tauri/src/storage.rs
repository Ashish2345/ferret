//! The Storage page: what fills one drive.
//!
//! Your own files come from the index (summed by kind, plus Downloads). Space
//! outside your files (Docker, apps, caches, Windows leftovers) comes from the last
//! deep clean scan. Whatever is left of "used" is Windows and other programs.
//! A snapshot per drive is kept once a day, so the page can say what changed.

use crate::places;
use crate::state::AppState;
use ferret_store::kind;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

type CmdResult<T> = Result<T, String>;
const DAY: i64 = 86_400_000;

#[derive(Serialize, Clone)]
pub struct Part {
    pub id: String,
    pub label: String,
    pub bytes: u64,
    /// "files", "deep", "system" or "free".
    pub source: &'static str,
    /// Where clicking it goes: a library view or "cleanup".
    pub link: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Folder {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub files: u64,
    pub has_children: bool,
}

#[derive(Serialize)]
pub struct BigFile {
    pub path: String,
    pub name: String,
    pub ext: String,
    pub size: u64,
    pub modified: Option<i64>,
}

#[derive(Serialize)]
pub struct Change {
    pub label: String,
    pub delta: i64,
}

#[derive(Serialize)]
pub struct Lane {
    pub label: &'static str,
    pub sub: &'static str,
    pub bytes: u64,
    pub files: u64,
    pub items: Vec<(String, u64)>,
}

#[derive(Serialize)]
pub struct FeedItem {
    pub at: i64,
    pub what: String,
    pub place: String,
    pub bytes: u64,
    /// "image", "video", … or "ferret" for files Ferret moved.
    pub kind: String,
    pub sample: Option<String>,
}

#[derive(Serialize)]
pub struct StorageView {
    pub files_count: u64,
    pub lanes: Vec<Lane>,
    pub feed: Vec<FeedItem>,
    pub letter: String,
    pub label: String,
    pub total: u64,
    pub free: u64,
    pub indexed_bytes: u64,
    pub deep_at: Option<i64>,
    pub parts: Vec<Part>,
    pub folders: Vec<Folder>,
    pub files: Vec<BigFile>,
    pub used_delta: Option<i64>,
    pub changes: Vec<Change>,
    pub since: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone)]
struct Snap {
    at: i64,
    letter: char,
    used: u64,
    parts: HashMap<String, u64>,
}

/// Folder sizes per drive from the last load, for drilling down.
fn tree() -> &'static Mutex<HashMap<char, HashMap<String, (String, u64, u64)>>> {
    static T: OnceLock<Mutex<HashMap<char, HashMap<String, (String, u64, u64)>>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

fn parent_lc(p: &str) -> Option<String> {
    let t = p.trim_end_matches('\\');
    let i = t.rfind('\\')?;
    Some(if i <= 2 { t[..=i].to_string() } else { t[..i].to_string() })
}

fn children_of(letter: char, path: &str) -> Vec<Folder> {
    let t = tree().lock().unwrap();
    let Some(m) = t.get(&letter) else { return vec![] };
    let want = path.to_lowercase();
    let Some(first) = want.chars().next() else { return vec![] };
    let want = if want.len() <= 3 { format!("{first}:\\") } else { want.trim_end_matches('\\').to_string() };
    let has: std::collections::HashSet<String> = m.keys().filter_map(|k| parent_lc(k)).collect();
    let mut out: Vec<Folder> = m
        .iter()
        .filter(|(k, _)| parent_lc(k).as_deref() == Some(want.as_str()))
        .map(|(k, (disp, b, n))| Folder {
            path: disp.clone(),
            name: disp.trim_end_matches('\\').rsplit('\\').next().unwrap_or(disp).to_string(),
            bytes: *b,
            files: *n,
            has_children: has.contains(k),
        })
        .collect();
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    out.truncate(14);
    out
}

#[tauri::command]
pub async fn storage(app: tauri::AppHandle, letter: String) -> CmdResult<StorageView> {
    crate::state::off(app, move |state| storage_now(state, letter)).await
}

fn storage_now(state: &AppState, letter: String) -> CmdResult<StorageView> {
    let l = letter.chars().next().ok_or("No drive")?.to_ascii_uppercase();
    let drive = places::drives().into_iter().find(|d| d.letter.starts_with(l)).ok_or("That drive isn't connected.")?;
    let used = drive.total_bytes.saturating_sub(drive.free_bytes);
    let downloads = dirs::download_dir().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();

    let mut by_kind: HashMap<u8, u64> = HashMap::new();
    let mut dl = 0u64;
    let mut indexed = 0u64;
    let mut folders: HashMap<String, (String, u64, u64)> = HashMap::new();
    let mut top: Vec<BigFile> = vec![];
    let now = ferret_store::now_ms();
    let home = dirs::home_dir().map(|h| h.to_string_lossy().to_lowercase()).unwrap_or_default();
    // "Documents\\Work" style label: two levels below your user folder or the drive.
    let area = |p: &str| -> String {
        let pl = p.to_lowercase();
        // .get(): lower-casing can change byte lengths (Turkish İ), so never slice blindly.
        let rest = if !home.is_empty() && pl.starts_with(&home) { p.get(home.len()..).unwrap_or("") } else { p.get(2.min(p.len())..).unwrap_or("") };
        let parts: Vec<&str> = rest.split('\\').filter(|x| !x.is_empty()).take(2).collect();
        if parts.is_empty() { "Top level".into() } else { parts.join(" \u{203a} ") }
    };
    let mut count = 0u64;
    let mut lane_b = [0u64; 3];
    let mut lane_n = [0u64; 3];
    let mut lane_items: [HashMap<String, u64>; 3] = Default::default();
    let mut fresh: HashMap<(i64, String, u8), (String, u64, u64, i64, Option<String>)> = HashMap::new();
    {
        let reader = state.reader.lock().map_err(|e| e.to_string())?;
        let c = reader.connection();
        let mut q = c
            .prepare(
                "SELECT fo.path, fo.path_lc, f.name, coalesce(f.ext,''), f.size, f.kind, f.modified_at, coalesce(f.created_at, f.modified_at)
                 FROM files f JOIN folders fo ON fo.id = f.folder_id
                 WHERE f.deleted_at IS NULL AND f.size > 0 AND fo.path_lc LIKE ?1",
            )
            .map_err(|e| e.to_string())?;
        let pat = format!("{}:\\%", l.to_ascii_lowercase());
        let rows = q
            .query_map([pat], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?, r.get::<_, Option<i64>>(6)?, r.get::<_, Option<i64>>(7)?))
            })
            .map_err(|e| e.to_string())?;
        let mut min_top = 0u64;
        for row in rows.flatten() {
            let (path, lc, name, ext, size, k, modified, created) = row;
            let size = size as u64;
            indexed += size;
            count += 1;
            let age = now - modified.unwrap_or(0);
            let li = if age < 30 * DAY { 0 } else if age < 365 * DAY { 1 } else { 2 };
            lane_b[li] += size;
            lane_n[li] += 1;
            *lane_items[li].entry(area(&path)).or_default() += size;
            if let Some(c) = created.filter(|c| now - c < 7 * DAY) {
                let day = (now - c) / DAY;
                let e = fresh.entry((day, lc.clone(), k as u8)).or_insert_with(|| (path.clone(), 0, 0, c, None));
                e.1 += 1;
                e.2 += size;
                e.3 = e.3.max(c);
                if e.4.is_none() {
                    let sep = if path.ends_with('\\') { "" } else { "\\" };
                    e.4 = Some(format!("{path}{sep}{name}"));
                }
            }
            if !downloads.is_empty() && (lc == downloads || lc.starts_with(&(downloads.clone() + "\\"))) {
                dl += size;
            } else {
                *by_kind.entry(k as u8).or_default() += size;
            }
            // Every folder up the chain gets this file's size.
            let mut disp = path.trim_end_matches('\\').to_string();
            let mut key = lc.trim_end_matches('\\').to_string();
            loop {
                if key.len() <= 2 {
                    break;
                }
                let e = folders.entry(key.clone()).or_insert_with(|| (disp.clone(), 0, 0));
                e.1 += size;
                e.2 += 1;
                match (disp.rfind('\\'), key.rfind('\\')) {
                    (Some(i), Some(j)) if i > 2 => {
                        disp.truncate(i);
                        key.truncate(j);
                    }
                    _ => break,
                }
            }
            if size > min_top || top.len() < 12 {
                let sep = if path.ends_with('\\') { "" } else { "\\" };
                top.push(BigFile { path: format!("{path}{sep}{name}"), name, ext, size, modified });
                top.sort_by(|a, b| b.size.cmp(&a.size));
                top.truncate(12);
                min_top = top.last().map(|t| t.size).unwrap_or(0);
            }
        }
    }
    tree().lock().unwrap().insert(l, folders);

    let mut parts: Vec<Part> = vec![];
    let file_parts = [
        (kind::VIDEO, "videos", "Videos", Some("video")),
        (kind::IMAGE, "photos", "Photos and images", Some("image")),
        (kind::AUDIO, "music", "Music", Some("audio")),
        (kind::DOCUMENT, "documents", "Documents", Some("document")),
        (kind::ARCHIVE, "archives", "Archives", Some("archive")),
        (kind::INSTALLER, "installers", "Installers", Some("installer")),
        (kind::CODE, "code", "Code", None),
        (kind::OTHER, "otherfiles", "Other files", None),
    ];
    for (k, id, label, link) in file_parts {
        let b = by_kind.remove(&k).unwrap_or(0);
        if b > 0 {
            parts.push(Part { id: id.into(), label: label.into(), bytes: b, source: "files", link: link.map(String::from) });
        }
    }
    let rest: u64 = by_kind.values().sum();
    if let Some(o) = parts.iter_mut().find(|p| p.id == "otherfiles") {
        o.bytes += rest;
    } else if rest > 0 {
        parts.push(Part { id: "otherfiles".into(), label: "Other files".into(), bytes: rest, source: "files", link: None });
    }
    if dl > 0 {
        parts.push(Part { id: "downloads".into(), label: "Downloads".into(), bytes: dl, source: "files", link: Some("installer".into()) });
    }

    let deep = crate::deep::by_drive().lock().unwrap();
    let deep_at = deep.as_ref().map(|d| d.at);
    if let Some(d) = deep.as_ref() {
        let mut groups: HashMap<&str, u64> = HashMap::new();
        for (g, _, b) in d.map.get(&l).into_iter().flatten() {
            *groups.entry(g).or_default() += b;
        }
        for (g, id, label) in [("dev", "dev", "Developer: Docker, caches, builds"), ("apps", "apps", "Apps, games and AI models"), ("caches", "caches", "App and browser caches"), ("system", "leftovers", "Windows leftovers")] {
            let b = groups.get(g).copied().unwrap_or(0);
            if b > 0 {
                parts.push(Part { id: id.into(), label: label.into(), bytes: b, source: "deep", link: Some("cleanup".into()) });
            }
        }
    }
    drop(deep);

    // Scale down if the pieces overlap and add up to more than is used.
    let known: u64 = parts.iter().map(|p| p.bytes).sum();
    if known > used && known > 0 {
        let f = used as f64 / known as f64;
        for p in parts.iter_mut() {
            p.bytes = (p.bytes as f64 * f) as u64;
        }
    }
    let known: u64 = parts.iter().map(|p| p.bytes).sum();
    parts.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    if used > known {
        let label = if drive.is_system { "Windows and programs" } else { "Programs and other" };
        parts.push(Part { id: "system".into(), label: label.into(), bytes: used - known, source: "system", link: None });
    }
    parts.push(Part { id: "free".into(), label: "Free".into(), bytes: drive.free_bytes, source: "free", link: None });

    // Daily snapshot and the comparison with about a week ago.
    let hist_path = state.db_path.with_file_name("storage-history.json");
    let mut hist: Vec<Snap> = std::fs::read(&hist_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mine: Vec<&Snap> = hist.iter().filter(|s| s.letter == l).collect();
    let base = mine.iter().filter(|s| now - s.at >= 6 * DAY).max_by_key(|s| s.at).or_else(|| mine.iter().filter(|s| now - s.at >= DAY).min_by_key(|s| s.at)).map(|s| (*s).clone());
    let mut changes = vec![];
    let (used_delta, since) = match &base {
        Some(b) => {
            for p in &parts {
                if p.id == "free" {
                    continue;
                }
                let before = b.parts.get(&p.id).copied().unwrap_or(0) as i64;
                let d = p.bytes as i64 - before;
                if d.abs() > 200_000_000 {
                    changes.push(Change { label: p.label.clone(), delta: d });
                }
            }
            changes.sort_by(|a, b| b.delta.abs().cmp(&a.delta.abs()));
            changes.truncate(4);
            (Some(used as i64 - b.used as i64), Some(b.at))
        }
        None => (None, None),
    };
    if !mine.iter().any(|s| now - s.at < DAY) {
        hist.push(Snap { at: now, letter: l, used, parts: parts.iter().filter(|p| p.id != "free").map(|p| (p.id.clone(), p.bytes)).collect() });
        let cut = now - 120 * DAY;
        hist.retain(|s| s.at > cut);
        if let Ok(b) = serde_json::to_vec(&hist) {
            let _ = std::fs::write(&hist_path, b);
        }
    }

    let names = [("Changed this month", "files you made or edited in the last 30 days"), ("Changed this year", "but not this month"), ("Untouched for over a year", "not changed since")];
    let lanes = (0..3)
        .map(|i| {
            let mut items: Vec<(String, u64)> = lane_items[i].iter().map(|(k, v)| (k.clone(), *v)).collect();
            items.sort_by(|a, b| b.1.cmp(&a.1));
            items.truncate(4);
            Lane { label: names[i].0, sub: names[i].1, bytes: lane_b[i], files: lane_n[i], items }
        })
        .collect();
    let word = |k: u8, n: u64| -> String {
        let w = match k {
            kind::IMAGE => "photo",
            kind::VIDEO => "video",
            kind::AUDIO => "song",
            kind::DOCUMENT => "document",
            kind::ARCHIVE => "archive",
            kind::INSTALLER => "installer",
            kind::CODE => "code file",
            _ => "file",
        };
        format!("{n} {w}{}", if n == 1 { "" } else { "s" })
    };
    let kname = |k: u8| match k { kind::IMAGE => "image", kind::VIDEO => "video", kind::AUDIO => "audio", kind::DOCUMENT => "document", kind::ARCHIVE => "archive", kind::INSTALLER => "installer", kind::CODE => "code", _ => "other" }.to_string();
    let mut feed: Vec<FeedItem> = fresh
        .into_iter()
        .map(|((_, _, k), (folder, n, b, at, sample))| FeedItem { at, what: if n == 1 { sample.as_deref().and_then(|p| p.rsplit('\\').next()).unwrap_or("1 file").to_string() } else { word(k, n) }, place: format!("in {}", area(&folder)), bytes: b, kind: kname(k), sample })
        .collect();
    for b in crate::organize::recent_batches(&state, 7) {
        if b.moves.iter().any(|m| m.1.to_uppercase().starts_with(l)) {
            feed.push(FeedItem { at: b.at, what: format!("Ferret moved {} files", b.moves.len()), place: format!("to {}", b.dest), bytes: 0, kind: "ferret".into(), sample: b.moves.first().map(|m| m.1.clone()) });
        }
    }
    feed.sort_by(|a, b| b.at.cmp(&a.at));
    feed.truncate(7);

    Ok(StorageView {
        files_count: count,
        lanes,
        feed,
        letter: drive.letter.clone(),
        label: if drive.label.is_empty() { "Local disk".into() } else { drive.label.clone() },
        total: drive.total_bytes,
        free: drive.free_bytes,
        indexed_bytes: indexed,
        deep_at,
        parts,
        folders: children_of(l, &format!("{l}:\\")),
        files: top,
        used_delta,
        changes,
        since,
    })
}

/// The biggest folders inside one folder, from the last `storage` load of its drive.
#[tauri::command]
pub async fn storage_children(path: String) -> Vec<Folder> {
    let l = path.chars().next().unwrap_or('C').to_ascii_uppercase();
    children_of(l, &path)
}
