//! Library, Important and Clean up: browsing files by kind and finding what can go.
//!
//! Everything here reads the index database. The only thing that touches the disk
//! is `recycle`, which moves files the person picked to the Recycle Bin (never a
//! permanent delete), and it checks duplicates byte by byte first.

use crate::state::AppState;
use ferret_store::{flags, kind, now_ms};
use rusqlite::{params_from_iter, Connection};
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::State;

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

const DAY: i64 = 86_400_000;

/// One file as the library screens show it.
#[derive(Serialize, Clone)]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub folder: String,
    pub path: String,
    pub kind: &'static str,
    pub ext: String,
    pub size: i64,
    pub modified: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub screenshot: bool,
    #[serde(skip)]
    pub flags: u32,
}

const ITEM_COLS: &str = "f.id, f.name, fo.path, f.kind, coalesce(f.ext, ''), f.size, coalesce(f.modified_at, 0), f.width, f.height, f.flags";

fn item(r: &rusqlite::Row) -> rusqlite::Result<Item> {
    let name: String = r.get(1)?;
    let folder: String = r.get(2)?;
    let path = if folder.ends_with('\\') { format!("{folder}{name}") } else { format!("{folder}\\{name}") };
    let k: u8 = r.get(3)?;
    let fl: u32 = r.get(9)?;
    Ok(Item {
        id: r.get(0)?,
        name,
        folder,
        path,
        kind: kind::label(k),
        ext: r.get(4)?,
        size: r.get(5)?,
        modified: r.get(6)?,
        width: r.get(7)?,
        height: r.get(8)?,
        screenshot: fl & flags::SCREENSHOT != 0,
        flags: fl,
    })
}

fn kind_code(k: &str) -> Option<u8> {
    Some(match k {
        "image" => kind::IMAGE,
        "video" => kind::VIDEO,
        "audio" => kind::AUDIO,
        "document" => kind::DOCUMENT,
        "archive" => kind::ARCHIVE,
        "installer" => kind::INSTALLER,
        _ => return None,
    })
}

// ---------- library ----------

#[derive(Serialize)]
pub struct Shelf {
    pub kind: &'static str,
    pub count: i64,
    pub bytes: i64,
    /// Two recent files, for the peeking previews on Home.
    pub peek: Vec<Item>,
}

#[derive(Serialize)]
pub struct Library {
    pub shelves: Vec<Shelf>,
    pub screenshots: i64,
    pub important: usize,
}

#[tauri::command]
pub async fn library(app: tauri::AppHandle) -> CmdResult<Library> {
    crate::state::off(app, move |state| library_now(state)).await
}

fn library_now(state: &AppState) -> CmdResult<Library> {
    let reader = state.reader.lock().map_err(err)?;
    let c = reader.connection();
    let mut shelves = Vec::new();
    for k in [kind::IMAGE, kind::VIDEO, kind::AUDIO, kind::DOCUMENT, kind::ARCHIVE, kind::INSTALLER] {
        let (count, bytes): (i64, i64) = c
            .query_row(
                "SELECT count(*), coalesce(sum(size), 0) FROM files WHERE deleted_at IS NULL AND kind = ?1 AND (flags & 32) = 0",
                [k],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        let peek = items(
            c,
            &format!("SELECT {ITEM_COLS} FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE f.deleted_at IS NULL AND f.kind = ?1 AND (f.flags & 32) = 0 ORDER BY f.modified_at DESC LIMIT 2"),
            &[k as i64],
        )?;
        shelves.push(Shelf { kind: kind::label(k), count, bytes, peek });
    }
    let screenshots: i64 = c
        .query_row(
            "SELECT count(*) FROM files WHERE deleted_at IS NULL AND (flags & ?1) != 0",
            [flags::SCREENSHOT],
            |r| r.get(0),
        )
        .map_err(err)?;
    Ok(Library { shelves, screenshots, important: load_stars(&state).len() })
}

fn items(c: &Connection, sql: &str, args: &[i64]) -> CmdResult<Vec<Item>> {
    let mut st = c.prepare_cached(sql).map_err(err)?;
    let rows = st.query_map(params_from_iter(args.iter()), item).map_err(err)?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
}

#[derive(Serialize)]
pub struct Page {
    pub items: Vec<Item>,
    pub total: i64,
    pub bytes: i64,
}

/// Files of one kind. `group` narrows images ("screenshots", "photos");
/// `since_days` and `min_bytes` are the Date and Size filters; `sort` is "date", "name" or "size".
#[tauri::command]
pub async fn browse(app: tauri::AppHandle, kind: String,
    group: Option<String>,
    sort: Option<String>,
    since_days: Option<i64>,
    min_bytes: Option<i64>,
    limit: Option<i64>) -> CmdResult<Page> {
    crate::state::off(app, move |state| browse_now(state, kind, group, sort, since_days, min_bytes, limit)).await
}

fn browse_now(state: &AppState, kind: String,
    group: Option<String>,
    sort: Option<String>,
    since_days: Option<i64>,
    min_bytes: Option<i64>,
    limit: Option<i64>) -> CmdResult<Page> {
    let k = kind_code(&kind).ok_or("Unknown kind")?;
    // Project files (flags::PROJECT = 32) are code, not the person's library.
    let mut filter = String::from("f.deleted_at IS NULL AND f.kind = ?1 AND (f.flags & 32) = 0");
    let mut args: Vec<i64> = vec![k as i64];
    match group.as_deref() {
        Some("screenshots") => filter.push_str(&format!(" AND (f.flags & {}) != 0", flags::SCREENSHOT)),
        Some("photos") => filter.push_str(&format!(" AND (f.flags & {}) = 0", flags::SCREENSHOT)),
        _ => {}
    }
    if let Some(d) = since_days.filter(|d| *d > 0) {
        args.push(now_ms() - d * DAY);
        filter.push_str(&format!(" AND f.modified_at >= ?{}", args.len()));
    }
    if let Some(b) = min_bytes.filter(|b| *b > 0) {
        args.push(b);
        filter.push_str(&format!(" AND f.size >= ?{}", args.len()));
    }
    let order = match sort.as_deref() {
        Some("name") => "f.name COLLATE NOCASE ASC",
        Some("size") => "f.size DESC",
        _ => "f.modified_at DESC",
    };
    let limit = limit.unwrap_or(120).clamp(1, 1000);
    let reader = state.reader.lock().map_err(err)?;
    let c = reader.connection();
    let (total, bytes): (i64, i64) = c
        .query_row(
            &format!("SELECT count(*), coalesce(sum(f.size), 0) FROM files f WHERE {filter}"),
            params_from_iter(args.iter()),
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?;
    let items = items(
        c,
        &format!("SELECT {ITEM_COLS} FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE {filter} ORDER BY {order} LIMIT {limit}"),
        &args,
    )?;
    Ok(Page { items, total, bytes })
}

// ---------- important (starred files) ----------

fn stars_path(state: &AppState) -> PathBuf {
    state.db_path.with_file_name("important.json")
}

fn load_stars(state: &AppState) -> BTreeSet<i64> {
    std::fs::read(stars_path(state))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<i64>>(&b).ok())
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

fn save_stars(state: &AppState, s: &BTreeSet<i64>) -> CmdResult<()> {
    let v: Vec<i64> = s.iter().copied().collect();
    std::fs::write(stars_path(state), serde_json::to_vec(&v).map_err(err)?).map_err(err)
}

/// Star or unstar a file. Returns whether it is starred now.
#[tauri::command]
pub async fn toggle_star(state: State<'_, AppState>, id: i64) -> CmdResult<bool> {
    let mut s = load_stars(&state);
    let on = if s.remove(&id) { false } else { s.insert(id) };
    save_stars(&state, &s)?;
    Ok(on)
}

#[tauri::command]
pub async fn starred_ids(state: State<'_, AppState>) -> CmdResult<Vec<i64>> {
    Ok(load_stars(&state).into_iter().collect())
}

#[tauri::command]
pub async fn important(state: State<'_, AppState>) -> CmdResult<Page> {
    let ids: Vec<i64> = load_stars(&state).into_iter().collect();
    if ids.is_empty() {
        return Ok(Page { items: vec![], total: 0, bytes: 0 });
    }
    let marks = vec!["?"; ids.len()].join(",");
    let reader = state.reader.lock().map_err(err)?;
    let items = items(
        reader.connection(),
        &format!("SELECT {ITEM_COLS} FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE f.deleted_at IS NULL AND f.id IN ({marks}) ORDER BY f.modified_at DESC"),
        &ids,
    )?;
    let bytes = items.iter().map(|i| i.size).sum();
    Ok(Page { total: items.len() as i64, bytes, items })
}

// ---------- clean up ----------

#[derive(Serialize, Clone)]
pub struct Group {
    pub id: &'static str,
    pub title: &'static str,
    pub sub: &'static str,
    pub count: i64,
    pub bytes: i64,
    pub peek: Vec<Item>,
}

/// (id, title, explanation, WHERE clause over `f` and `fo`). Duplicates are separate.
fn rules() -> Vec<(&'static str, &'static str, &'static str, String)> {
    let now = now_ms();
    vec![
        ("installers", "Old installers", "Setup files older than a month",
            format!("f.kind = {} AND f.modified_at < {}", kind::INSTALLER, now - 30 * DAY)),
        ("downloads", "Forgotten downloads", "In Downloads, untouched for 6 months",
            format!("(fo.path_lc LIKE '%\\downloads' OR fo.path_lc LIKE '%\\downloads\\%') AND f.kind != {} AND f.modified_at < {}", kind::INSTALLER, now - 180 * DAY)),
        ("screenshots", "Old screenshots", "Screenshots older than 3 months",
            format!("(f.flags & {}) != 0 AND f.modified_at < {}", flags::SCREENSHOT, now - 90 * DAY)),
        ("videos", "Large old videos", "Over 1 GB, unchanged for a year",
            format!("f.kind = {} AND f.size > 1073741824 AND f.modified_at < {}", kind::VIDEO, now - 365 * DAY)),
    ]
}

/// Same name and size, found in the in-memory names: sorting 2 million entries takes
/// about a second, where the same GROUP BY in SQLite took over 40.
/// Each group is (the copy that stays: newest, the extra copies as (id, size)).
fn dup_groups(state: &AppState) -> Vec<(i64, Vec<(i64, i64)>)> {
    let ix = state.index();
    let gone = state.gone.read().map(|g| g.clone()).unwrap_or_default();
    let mut order: Vec<u32> = (0..ix.len() as u32)
        // Only people's own files. Code, config and app files repeat by design
        // (git worktrees, package caches, copies of a project) and must never be "cleaned".
        .filter(|&i| ix.kinds[i as usize] < kind::CODE && ix.flags_of(i as usize) & flags::PROJECT == 0)
        .filter(|&i| ix.sizes[i as usize] > 0 && (gone.is_empty() || !gone.contains(&ix.ids[i as usize])))
        .collect();
    order.sort_unstable_by(|&a, &b| {
        let (a, b) = (a as usize, b as usize);
        ix.sizes[a].cmp(&ix.sizes[b]).then_with(|| ix.lower_name(a).cmp(ix.lower_name(b)))
    });
    let mut out = Vec::new();
    let mut i = 0;
    while i < order.len() {
        let first = order[i] as usize;
        let mut j = i + 1;
        while j < order.len() {
            let o = order[j] as usize;
            if ix.sizes[o] != ix.sizes[first] || ix.lower_name(o) != ix.lower_name(first) {
                break;
            }
            j += 1;
        }
        if j - i > 1 {
            let mut g: Vec<usize> = order[i..j].iter().map(|&x| x as usize).collect();
            g.sort_by(|&a, &b| ix.modified[b].cmp(&ix.modified[a]));
            let keep = ix.ids[g[0]];
            out.push((keep, g[1..].iter().map(|&x| (ix.ids[x], ix.sizes[x])).collect()));
        }
        i = j;
    }
    out
}

/// The extra copies, biggest first, as (file id, size, id of the copy that stays).
fn dup_extras(state: &AppState) -> Vec<(i64, i64, i64)> {
    let mut v: Vec<(i64, i64, i64)> = dup_groups(state)
        .into_iter()
        .flat_map(|(keep, extra)| extra.into_iter().map(move |(id, size)| (id, size, keep)))
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    v
}

/// Library items for these file ids, in the same order.
fn items_by_ids(c: &Connection, ids: &[i64]) -> CmdResult<Vec<Item>> {
    let mut found: std::collections::HashMap<i64, Item> = std::collections::HashMap::new();
    for chunk in ids.chunks(500) {
        let marks = vec!["?"; chunk.len()].join(",");
        let sql = format!("SELECT {ITEM_COLS} FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE f.deleted_at IS NULL AND f.id IN ({marks})");
        for it in items(c, &sql, chunk)? {
            found.insert(it.id, it);
        }
    }
    Ok(ids.iter().filter_map(|id| found.remove(id)).collect())
}

#[tauri::command]
pub async fn cleanup(app: tauri::AppHandle) -> CmdResult<Vec<Group>> {
    crate::state::off(app, move |state| cleanup_cached(state)).await
}

fn cleanup_cached(state: &AppState) -> CmdResult<Vec<Group>> {
    // Every screen asks for this; work it out once per version of the index. Holding the
    // lock while working means a second caller waits for this answer instead of starting over.
    let mut cache = state.cleanup_cache.lock().map_err(err)?;
    let ix = state.index();
    let key = (std::sync::Arc::as_ptr(&ix) as usize ^ ix.len(), state.gone.read().map(|g| g.len()).unwrap_or(0));
    if let Some((k, groups)) = cache.as_ref() {
        if *k == key {
            return Ok(groups.clone());
        }
    }
    let groups = cleanup_now(&state)?;
    // Still loading the names: the duplicates aren't known yet, so don't keep this answer.
    let loading = state.index_loading.load(std::sync::atomic::Ordering::SeqCst);
    let same = std::sync::Arc::ptr_eq(&ix, &state.index());
    if !loading && same {
        *cache = Some((key, groups.clone()));
    }
    Ok(groups)
}

fn cleanup_now(state: &AppState) -> CmdResult<Vec<Group>> {
    let reader = state.reader.lock().map_err(err)?;
    let c = reader.connection();
    let mut out = Vec::new();

    let extras = dup_extras(state);
    let count = extras.len() as i64;
    let bytes = extras.iter().map(|e| e.1).sum();
    let peek = items_by_ids(c, &extras.iter().take(3).map(|e| e.0).collect::<Vec<_>>())?;
    out.push(Group { id: "duplicates", title: "Duplicates", sub: "Same file saved twice; the newest copy stays", count, bytes, peek });

    for (id, title, sub, w) in rules() {
        let base = format!("FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE f.deleted_at IS NULL AND (f.flags & 32) = 0 AND {w}");
        let (count, bytes): (i64, i64) = c
            .query_row(&format!("SELECT count(*), coalesce(sum(f.size), 0) {base}"), [], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?;
        let peek = items(c, &format!("SELECT {ITEM_COLS} {base} ORDER BY f.size DESC LIMIT 3"), &[])?;
        out.push(Group { id, title, sub, count, bytes, peek });
    }
    Ok(out)
}

/// The files in one clean-up group. For duplicates, only the extra copies (the newest stays).
fn group_items(state: &AppState, c: &Connection, id: &str, limit: i64) -> CmdResult<Vec<Item>> {
    if id == "duplicates" {
        let ids: Vec<i64> = dup_extras(state).into_iter().take(limit as usize).map(|e| e.0).collect();
        return items_by_ids(c, &ids);
    }
    let (_, _, _, w) = rules().into_iter().find(|r| r.0 == id).ok_or("Unknown group")?;
    items(c, &format!("SELECT {ITEM_COLS} FROM files f JOIN folders fo ON fo.id = f.folder_id WHERE f.deleted_at IS NULL AND (f.flags & 32) = 0 AND {w} ORDER BY f.size DESC LIMIT {limit}"), &[])
}

#[tauri::command]
pub async fn cleanup_items(app: tauri::AppHandle, group: String, limit: Option<i64>) -> CmdResult<Vec<Item>> {
    crate::state::off(app, move |state| cleanup_items_now(state, group, limit)).await
}

fn cleanup_items_now(state: &AppState, group: String, limit: Option<i64>) -> CmdResult<Vec<Item>> {
    let reader = state.reader.lock().map_err(err)?;
    group_items(&state, reader.connection(), &group, limit.unwrap_or(200).clamp(1, 5000))
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(mut fa), Ok(mut fb)) = (File::open(a), File::open(b)) else { return false };
    let (mut ba, mut bb) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let (Ok(na), Ok(nb)) = (fa.read(&mut ba), fb.read(&mut bb)) else { return false };
        if na != nb || ba[..na] != bb[..nb] {
            return false;
        }
        if na == 0 {
            return true;
        }
    }
}

#[derive(Serialize)]
pub struct Recycled {
    pub files: usize,
    pub bytes: i64,
    pub skipped: usize,
}

/// Move the files of the chosen groups to the Recycle Bin. Duplicates go only when
/// their bytes match the copy that stays. Nothing is deleted permanently.
#[tauri::command]
pub async fn recycle(app: tauri::AppHandle, groups: Vec<String>) -> CmdResult<Recycled> {
    crate::state::off(app, move |state| recycle_now(state, groups)).await
}

fn recycle_now(state: &AppState, groups: Vec<String>) -> CmdResult<Recycled> {
    if state.scan.running.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("Wait for the index update to finish first.".into());
    }
    let mut picked: Vec<Item> = Vec::new();
    let mut skipped = 0;
    // Copies that stay as the original of a duplicate: never recycled, whatever else is picked.
    let mut keep_all: std::collections::HashSet<i64> = std::collections::HashSet::new();
    {
        let reader = state.reader.lock().map_err(err)?;
        let c = reader.connection();
        for g in &groups {
            if g == "duplicates" {
                let extras = dup_extras(&state);
                let keep_of: std::collections::HashMap<i64, i64> = extras.iter().map(|e| (e.0, e.2)).collect();
                let list = items_by_ids(c, &extras.iter().map(|e| e.0).collect::<Vec<_>>())?;
                keep_all.extend(keep_of.values().copied());
                let mut keep_ids: Vec<i64> = keep_of.values().copied().collect();
                keep_ids.sort_unstable();
                keep_ids.dedup();
                // Kept copies that are only in the cloud can't be compared without downloading them.
                let keep_path: std::collections::HashMap<i64, String> = items_by_ids(c, &keep_ids)?
                    .into_iter()
                    .filter(|i| i.flags & flags::CLOUD_ONLY == 0)
                    .map(|i| (i.id, i.path))
                    .collect();
                for it in list {
                    // The copy that stays: the newest file with the same name and size.
                    let keep = keep_of.get(&it.id).and_then(|k| keep_path.get(k));
                    // Comparing a cloud-only file would download it: leave those alone.
                    let cloud = it.flags & flags::CLOUD_ONLY != 0;
                    match keep {
                        Some(k) if !cloud && same_bytes(Path::new(&k), Path::new(&it.path)) => picked.push(it),
                        _ => skipped += 1,
                    }
                }
            } else {
                picked.extend(group_items(&state, c, g, 100_000)?);
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    picked.retain(|i| !keep_all.contains(&i.id) && seen.insert(i.id) && Path::new(&i.path).exists());
    if picked.is_empty() {
        return Ok(Recycled { files: 0, bytes: 0, skipped });
    }
    crate::thumbs::to_recycle_bin(&picked.iter().map(|i| i.path.as_str()).collect::<Vec<_>>()).map_err(err)?;

    // Forget the ones that are really gone.
    let gone: Vec<&Item> = picked.iter().filter(|i| !Path::new(&i.path).exists()).collect();
    let bytes = gone.iter().map(|i| i.size).sum();
    {
        let reader = state.reader.lock().map_err(err)?;
        let c = reader.connection();
        let now = now_ms();
        let tx = c.unchecked_transaction().map_err(err)?;
        for i in &gone {
            tx.execute("UPDATE files SET deleted_at = ?1 WHERE id = ?2", rusqlite::params![now, i.id]).map_err(err)?;
        }
        tx.commit().map_err(err)?;
    }
    // Search and the lists drop them now; no need to reload every name.
    state.gone.write().map_err(err)?.extend(gone.iter().map(|i| i.id));
    Ok(Recycled { files: gone.len(), bytes, skipped: skipped + (picked.len() - gone.len()) })
}
