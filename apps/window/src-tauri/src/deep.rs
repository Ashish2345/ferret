//! Deep clean: space that lives outside your own files.
//!
//! `deep_scan` looks in known places (developer caches, old project build folders,
//! Docker, Linux disks, AI models, Steam games, app and browser caches, Windows
//! leftovers) and reports what each holds and why it is safe to clear. It never
//! touches anything. `deep_clean` then acts only on ids from the last scan; the
//! paths and commands behind each id stay here and never come from the window.
//!
//! How each thing is cleared:
//! - Caches are emptied for good: the app that owns them rebuilds them on demand.
//! - Docker, Ollama and Steam are cleared with their own commands or dialogs.
//! - Windows leftovers open Windows' own Disk Cleanup, which needs admin rights.
//! - Linux disk files are shrunk with diskpart after an admin prompt.
//!
//! Walks never follow links or junctions, so a cache that points elsewhere is
//! never followed out of its folder.

use crate::state::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::os::windows::fs::MetadataExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};

type CmdResult<T> = Result<T, String>;

const DAY_MS: i64 = 86_400_000;
const NO_WINDOW: u32 = 0x0800_0000;
const REPARSE: u32 = 0x400;

#[derive(Serialize, Clone)]
pub struct Spot {
    pub id: String,
    /// "dev", "apps", "caches" or "system".
    pub group: &'static str,
    pub title: String,
    pub why: String,
    /// What happens when it is cleared, in one short line.
    pub how: String,
    pub bytes: u64,
    /// False when `bytes` is a size on disk rather than space that would come back.
    pub counts: bool,
    pub last_used: Option<i64>,
    pub pick: bool,
    pub admin: bool,
    /// "rebuilds", "review", "uninstall", "windows" or "shrink".
    pub tag: &'static str,
    pub note: Option<String>,
    pub subs: Vec<Sub>,
}

#[derive(Serialize, Clone)]
pub struct Sub {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub bytes: u64,
    pub last_used: Option<i64>,
    pub pick: bool,
}

#[derive(Clone)]
enum Action {
    /// Empty these folders (keep the folders). Only files older than `days` when set.
    Clear { paths: Vec<PathBuf>, days: Option<u64> },
    /// Remove this folder entirely.
    Remove(PathBuf),
    /// Move one file to the Recycle Bin.
    RemoveFile(PathBuf),
    /// Run a program; `est` is what it should free.
    Run { program: String, args: Vec<String>, est: u64 },
    RecycleBin,
    /// Open a link or program for the person to finish there.
    Open(String),
    /// Shrink these virtual disk files.
    Shrink(Vec<PathBuf>),
    /// Run a program as admin (Windows asks first).
    Elevated { program: String, args: String, est: u64 },
}

#[derive(Serialize)]
pub struct Cleaned {
    pub freed: u64,
    pub done: usize,
    pub notes: Vec<String>,
}

fn actions() -> &'static Mutex<HashMap<String, Action>> {
    static A: OnceLock<Mutex<HashMap<String, Action>>> = OnceLock::new();
    A.get_or_init(|| Mutex::new(HashMap::new()))
}

type Found = Vec<(Spot, Vec<(String, Action)>)>;

/// What the last scan found, per drive letter: (group, title, bytes). Read by the Storage page.
pub struct ByDrive {
    pub at: i64,
    pub map: HashMap<char, Vec<(&'static str, String, u64)>>,
}

pub fn by_drive() -> &'static Mutex<Option<ByDrive>> {
    static B: OnceLock<Mutex<Option<ByDrive>>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(None))
}

fn drive_of(p: &Path) -> Option<char> {
    p.to_string_lossy().chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase())
}

fn action_drive(a: &Action) -> Option<char> {
    match a {
        Action::Clear { paths, .. } => paths.first().and_then(|p| drive_of(p)),
        Action::Remove(p) | Action::RemoveFile(p) => drive_of(p),
        Action::Shrink(ps) => ps.first().and_then(|p| drive_of(p)),
        _ => None,
    }
}

// ---------------------------------------------------------------- helpers

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn env_path(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).map(PathBuf::from)
}

fn home() -> PathBuf {
    env_path("USERPROFILE").unwrap_or_else(|| PathBuf::from("C:\\"))
}
fn local() -> PathBuf {
    env_path("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData\\Local"))
}
fn roaming() -> PathBuf {
    env_path("APPDATA").unwrap_or_else(|| home().join("AppData\\Roaming"))
}

#[derive(Default, Clone, Copy)]
struct Size {
    bytes: u64,
    files: u64,
    newest: i64,
}

/// Size of a folder tree. Links and junctions are not followed. With `older`,
/// only files last changed before that time count.
fn measure(p: &Path, older: Option<SystemTime>) -> Size {
    let mut s = Size::default();
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if md.file_attributes() & REPARSE != 0 {
                continue;
            }
            if md.is_dir() {
                stack.push(e.path());
            } else {
                let m = md.modified().unwrap_or(UNIX_EPOCH);
                if older.is_some_and(|o| m >= o) {
                    continue;
                }
                s.bytes += md.len();
                s.files += 1;
                s.newest = s.newest.max(ms(m));
            }
        }
    }
    s
}

fn measure_all(ps: &[PathBuf], older: Option<SystemTime>) -> Size {
    let mut t = Size::default();
    for p in ps {
        let s = measure(p, older);
        t.bytes += s.bytes;
        t.files += s.files;
        t.newest = t.newest.max(s.newest);
    }
    t
}

/// Delete what is inside `p`, keeping `p`. Files in use are skipped.
fn empty_dir(p: &Path, older: Option<SystemTime>) {
    let Ok(rd) = std::fs::read_dir(p) else { return };
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        let path = e.path();
        if md.file_attributes() & REPARSE != 0 {
            // A link: remove the link itself, never what it points to.
            if older.is_none() {
                let _ = if md.is_dir() { std::fs::remove_dir(&path) } else { std::fs::remove_file(&path) };
            }
            continue;
        }
        if md.is_dir() {
            empty_dir(&path, older);
            let _ = std::fs::remove_dir(&path); // only goes if now empty
        } else {
            let m = md.modified().unwrap_or(UNIX_EPOCH);
            if older.is_some_and(|o| m >= o) {
                continue;
            }
            if md.permissions().readonly() {
                let mut perm = md.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                let _ = std::fs::set_permissions(&path, perm);
            }
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).creation_flags(NO_WINDOW).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Lower-case names of every running program.
fn running() -> HashSet<String> {
    run("tasklist", &["/fo", "csv", "/nh"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split(',').next())
        .map(|n| n.trim_matches('"').to_lowercase())
        .collect()
}

/// "12.3GB", "4.7 GB", "512kB" -> bytes.
fn parse_size(s: &str) -> u64 {
    let s = s.trim();
    let i = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let n: f64 = s[..i].parse().unwrap_or(0.0);
    let unit = s[i..].trim().to_ascii_uppercase();
    let m = match unit.as_str() {
        "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => 1.0,
    };
    (n * m) as u64
}

fn spot(id: &str, group: &'static str, tag: &'static str, title: &str, why: &str, how: &str) -> Spot {
    Spot {
        id: id.into(),
        group,
        title: title.into(),
        why: why.into(),
        how: how.into(),
        bytes: 0,
        counts: true,
        last_used: None,
        pick: false,
        admin: false,
        tag,
        note: None,
        subs: vec![],
    }
}

fn existing(ps: Vec<PathBuf>) -> Vec<PathBuf> {
    ps.into_iter().filter(|p| p.is_dir()).collect()
}

/// A spot whose subs are each a set of cache folders that rebuild themselves.
fn cache_spot(mut s: Spot, list: Vec<(&str, Vec<PathBuf>, Option<&str>)>, busy: &HashSet<String>, min: u64) -> Option<(Spot, Vec<(String, Action)>)> {
    let mut acts = vec![];
    for (name, paths, exe) in list {
        let paths = existing(paths);
        if paths.is_empty() {
            continue;
        }
        let m = measure_all(&paths, None);
        if m.bytes < min {
            continue;
        }
        let open = exe.is_some_and(|e| busy.contains(e));
        let id = format!("{}/{}", s.id, name.to_lowercase().replace(' ', "-"));
        s.subs.push(Sub {
            id: id.clone(),
            name: name.into(),
            detail: if open { format!("{name} is in use right now") } else { format!("{} files", m.files) },
            bytes: m.bytes,
            last_used: (m.newest > 0).then_some(m.newest),
            pick: !open,
        });
        acts.push((id, Action::Clear { paths, days: None }));
    }
    if s.subs.is_empty() {
        return None;
    }
    s.subs.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    s.pick = s.subs.iter().any(|x| x.pick);
    Some((s, acts))
}

/// Child folders of `dir` whose names start with `prefix`.
fn children(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(&prefix.to_lowercase()) && e.path().is_dir()).map(|e| e.path()).collect())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- detectors

fn dev_caches(busy: &HashSet<String>) -> Found {
    let h = home();
    let l = local();
    let s = spot(
        "devcache",
        "dev",
        "rebuilds",
        "Developer caches",
        "Packages that npm, pip, Cargo, Gradle and others downloaded once. They download again only if a project needs them.",
        "Deleted for good · rebuilds itself",
    );
    let list = vec![
        ("npm", vec![l.join("npm-cache")], None),
        ("Yarn", vec![l.join("Yarn\\Cache")], None),
        ("pip", vec![l.join("pip\\Cache")], None),
        ("uv", vec![l.join("uv\\cache")], None),
        ("Cargo", vec![h.join(".cargo\\registry\\cache"), h.join(".cargo\\registry\\src"), h.join(".cargo\\git\\checkouts")], Some("cargo.exe")),
        ("Gradle", vec![h.join(".gradle\\caches")], Some("java.exe")),
        ("Maven", vec![h.join(".m2\\repository")], Some("java.exe")),
        ("NuGet", vec![h.join(".nuget\\packages")], Some("devenv.exe")),
        ("Go", vec![l.join("go-build")], None),
        ("Bun", vec![h.join(".bun\\install\\cache")], None),
        ("Conda", vec![h.join("anaconda3\\pkgs"), h.join("miniconda3\\pkgs"), h.join(".conda\\pkgs"), PathBuf::from("C:\\ProgramData\\anaconda3\\pkgs"), PathBuf::from("C:\\ProgramData\\miniconda3\\pkgs")], None),
        ("Gradle versions", vec![h.join(".gradle\\wrapper\\dists")], Some("java.exe")),
        ("Playwright browsers", vec![l.join("ms-playwright")], None),
        ("Puppeteer browsers", vec![h.join(".cache\\puppeteer")], None),
        ("Cypress", vec![l.join("Cypress\\Cache")], None),
        ("Electron", vec![l.join("electron\\Cache"), l.join("electron-builder\\Cache")], None),
        ("Android Studio caches", children(&l.join("Google"), "AndroidStudio").into_iter().map(|p| p.join("caches")).chain(children(&l.join("JetBrains"), "").into_iter().map(|p| p.join("caches"))).collect(), Some("studio64.exe")),
        ("Android build cache", vec![h.join(".android\\cache"), h.join(".android\\build-cache")], Some("studio64.exe")),
        ("Composer", vec![l.join("Composer\\files"), l.join("Composer\\repo")], None),
        ("Deno", vec![l.join("deno")], None),
    ];
    cache_spot(s, list, busy, 20_000_000).into_iter().collect()
}

/// Build folders of projects: node_modules, Rust target, Python venvs, .next.
fn projects(db: &Path) -> Found {
    let Ok(c) = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else { return vec![] };
    let mut q = match c.prepare(
        "SELECT fo.path, lower(f.name) FROM files f JOIN folders fo ON fo.id = f.folder_id
         WHERE f.deleted_at IS NULL
           AND lower(f.name) IN ('package.json','cargo.toml','pyproject.toml','requirements.txt')
           AND fo.path_lc NOT LIKE '%\\node_modules\\%' AND fo.path_lc NOT LIKE '%\\node_modules'",
    ) {
        Ok(q) => q,
        Err(_) => return vec![],
    };
    let rows: Vec<(String, String)> = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map(|it| it.flatten().collect())
        .unwrap_or_default();
    let me = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut seen = HashSet::new();
    let mut found: Vec<(PathBuf, String, &str)> = vec![];
    for (dir, marker) in rows {
        let d = PathBuf::from(&dir);
        let builds: &[&str] = match marker.as_str() {
            "package.json" => &["node_modules", ".next"],
            "cargo.toml" => &["target"],
            _ => &[".venv", "venv"],
        };
        for b in builds {
            let p = d.join(b);
            let key = p.to_string_lossy().to_lowercase();
            // Never the folder this app runs from.
            if me.starts_with(&(key.clone() + "\\")) || !p.is_dir() || !seen.insert(key) {
                continue;
            }
            found.push((p, dir.clone(), b));
        }
    }
    let now = now_ms();
    let mut s = spot(
        "projects",
        "dev",
        "rebuilds",
        "Build folders in old projects",
        "node_modules, Rust target and Python venv folders. One install or build command brings them back when you open the project again.",
        "Deleted for good · rebuilt by npm install, cargo build or pip install",
    );
    let mut acts = vec![];
    let mut last = c.prepare(
        "SELECT max(f.modified_at) FROM files f JOIN folders fo ON fo.id = f.folder_id
         WHERE f.deleted_at IS NULL AND (fo.path_lc = ?1 OR fo.path_lc LIKE ?2 ESCAPE '^')
           AND fo.path_lc NOT LIKE '%\\target\\%' AND fo.path_lc NOT LIKE '%\\.next\\%'",
    );
    for (p, dir, b) in found {
        let m = measure(&p, None);
        if m.bytes < 50_000_000 {
            continue;
        }
        let lc = dir.to_lowercase();
        let pat = lc.replace('^', "^^").replace('%', "^%").replace('_', "^_") + "\\%";
        let touched: Option<i64> = last.as_mut().ok().and_then(|q| q.query_row(rusqlite::params![lc, pat], |r| r.get(0)).ok().flatten());
        let name = Path::new(&dir).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(dir.clone());
        let old = touched.is_some_and(|t| now - t > 90 * DAY_MS);
        let id = format!("projects/{}", acts.len());
        s.subs.push(Sub { id: id.clone(), name: format!("{name} · {b}"), detail: dir, bytes: m.bytes, last_used: touched, pick: old });
        acts.push((id, Action::Remove(p)));
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.subs.sort_by(|a, b| a.last_used.unwrap_or(0).cmp(&b.last_used.unwrap_or(0)).then(b.bytes.cmp(&a.bytes)));
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    s.pick = s.subs.iter().any(|x| x.pick);
    vec![(s, acts)]
}

fn docker(busy: &HashSet<String>) -> Found {
    let l = local();
    let has_desktop = l.join("Docker").is_dir() || busy.contains("docker desktop.exe");
    let out = run("docker", &["system", "df", "--format", "{{json .}}"]);
    if out.is_none() && !has_desktop {
        return vec![];
    }
    let mut s = spot(
        "docker",
        "dev",
        "review",
        "Docker",
        "Images, build cache and stopped containers that nothing is using. Docker downloads or builds them again if a project asks.",
        "Cleared with Docker's own prune commands",
    );
    let mut acts = vec![];
    match out {
        None => {
            s.note = Some("Start Docker Desktop to see what Docker isn't using.".into());
        }
        Some(text) => {
            for line in text.lines() {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
                let ty = v["Type"].as_str().unwrap_or("");
                let rec = v["Reclaimable"].as_str().unwrap_or("0B");
                let bytes = parse_size(rec.split(' ').next().unwrap_or("0"));
                let total = v["TotalCount"].as_str().map(str::to_string).unwrap_or_else(|| v["TotalCount"].to_string());
                let active = v["Active"].as_str().map(str::to_string).unwrap_or_else(|| v["Active"].to_string());
                let (key, name, args, pick, detail): (&str, &str, &[&str], bool, String) = match ty {
                    "Images" => ("images", "Unused images", &["image", "prune", "-a", "-f"], true, format!("{total} images, {active} in use")),
                    "Build Cache" => ("build", "Build cache", &["builder", "prune", "-a", "-f"], true, "Rebuilt on the next docker build".into()),
                    "Containers" => ("containers", "Stopped containers", &["container", "prune", "-f"], true, format!("{total} containers, {active} running")),
                    "Local Volumes" => ("volumes", "Unused volumes", &["volume", "prune", "-a", "-f"], false, "May hold database data. Check before clearing".into()),
                    _ => continue,
                };
                if bytes < 1_000_000 {
                    continue;
                }
                let id = format!("docker/{key}");
                s.subs.push(Sub { id: id.clone(), name: name.into(), detail, bytes, last_used: None, pick });
                acts.push((id, Action::Run { program: "docker".into(), args: args.iter().map(|a| a.to_string()).collect(), est: bytes }));
            }
            if s.subs.is_empty() {
                return vec![];
            }
        }
    }
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    s.pick = s.subs.iter().any(|x| x.pick);
    vec![(s, acts)]
}

/// Virtual disks of WSL and Docker: they grow but never give space back by themselves.
fn linux_disks() -> Found {
    let l = local();
    let mut disks: Vec<(String, PathBuf)> = vec![];
    for (n, p) in [("Docker", l.join("Docker\\wsl\\disk\\docker_data.vhdx")), ("Docker", l.join("Docker\\wsl\\data\\ext4.vhdx"))] {
        if p.is_file() {
            disks.push((n.into(), p));
        }
    }
    for base in [l.join("Packages"), l.join("wsl")] {
        let Ok(rd) = std::fs::read_dir(&base) else { continue };
        for e in rd.flatten() {
            for p in [e.path().join("LocalState\\ext4.vhdx"), e.path().join("ext4.vhdx")] {
                if p.is_file() {
                    let raw = e.file_name().to_string_lossy().into_owned();
                    let name = raw.split('_').next().unwrap_or(&raw).replace("CanonicalGroupLimited.", "").replace("Ubuntu", "Ubuntu ").trim().to_string();
                    disks.push((format!("Linux: {name}"), p));
                }
            }
        }
    }
    if disks.is_empty() {
        return vec![];
    }
    let mut s = spot(
        "vdisk",
        "dev",
        "shrink",
        "Linux disk files (WSL and Docker)",
        "These files grow as Linux or Docker uses space, but never shrink by themselves. Shrinking gives back what was freed inside them.",
        "Shrunk with diskpart · asks for admin · closes WSL and Docker while it runs",
    );
    s.counts = false;
    s.admin = true;
    let mut acts = vec![];
    for (i, (name, p)) in disks.into_iter().enumerate() {
        let md = std::fs::metadata(&p).ok();
        let id = format!("vdisk/{i}");
        s.subs.push(Sub {
            id: id.clone(),
            name,
            detail: p.to_string_lossy().into_owned(),
            bytes: md.as_ref().map(|m| m.len()).unwrap_or(0),
            last_used: md.and_then(|m| m.modified().ok()).map(ms),
            pick: false,
        });
        acts.push((id, Action::Shrink(vec![p])));
    }
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    vec![(s, acts)]
}

fn ai_models(db: &Path) -> Found {
    let mut s = spot(
        "models",
        "apps",
        "review",
        "AI models",
        "Local models are several gigabytes each. Remove the ones you no longer run; you can download them again.",
        "Removed with ollama rm; model files go to the Recycle Bin",
    );
    let mut acts = vec![];
    if let Some(list) = run("ollama", &["list"]) {
        for line in list.lines().skip(1) {
            let cols: Vec<&str> = line.split("  ").map(str::trim).filter(|c| !c.is_empty()).collect();
            if cols.len() < 4 {
                continue;
            }
            let id = format!("models/ollama/{}", cols[0]);
            s.subs.push(Sub { id: id.clone(), name: cols[0].into(), detail: format!("Ollama · downloaded {}", cols[3]), bytes: parse_size(cols[2]), last_used: None, pick: false });
            acts.push((id, Action::Run { program: "ollama".into(), args: vec!["rm".into(), cols[0].into()], est: parse_size(cols[2]) }));
        }
    }
    let hub = home().join(".cache\\huggingface\\hub");
    if let Ok(rd) = std::fs::read_dir(&hub) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !n.starts_with("models--") && !n.starts_with("datasets--") {
                continue;
            }
            let m = measure(&e.path(), None);
            if m.bytes < 100_000_000 {
                continue;
            }
            let id = format!("models/hf/{n}");
            let pretty = n.splitn(2, "--").nth(1).unwrap_or(&n).replace("--", "/");
            s.subs.push(Sub { id: id.clone(), name: pretty, detail: "Hugging Face cache".into(), bytes: m.bytes, last_used: Some(m.newest), pick: false });
            acts.push((id, Action::Remove(e.path())));
        }
    }
    // Model files saved anywhere you have told Ferret to look (ComfyUI, LM Studio, downloads).
    if let Ok(c) = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) {
        if let Ok(mut q) = c.prepare(
            "SELECT fo.path, f.name, f.size, f.modified_at FROM files f JOIN folders fo ON fo.id = f.folder_id
             WHERE f.deleted_at IS NULL AND f.size > 500000000
               AND lower(f.ext) IN ('gguf','safetensors','ckpt','pt','pth','onnx','ggml','bin')
               AND fo.path_lc NOT LIKE '%\\.ollama\\%' AND fo.path_lc NOT LIKE '%huggingface%'
             ORDER BY f.size DESC LIMIT 40",
        ) {
            let rows: Vec<(String, String, i64, Option<i64>)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map(|it| it.flatten().collect()).unwrap_or_default();
            for (dir, name, size, m) in rows {
                if name.to_lowercase().ends_with(".bin") && !dir.to_lowercase().contains("model") {
                    continue;
                }
                let p = Path::new(&dir).join(&name);
                let id = format!("models/file/{}", acts.len());
                s.subs.push(Sub { id: id.clone(), name, detail: dir, bytes: size as u64, last_used: m, pick: false });
                acts.push((id, Action::RemoveFile(p)));
            }
        }
    }
    for p in children(&home().join(".lmstudio\\models"), "").into_iter().chain(children(&home().join(".cache\\lm-studio\\models"), "")) {
        for m in children(&p, "") {
            let sz = measure(&m, None);
            if sz.bytes < 300_000_000 {
                continue;
            }
            let id = format!("models/lms/{}", acts.len());
            s.subs.push(Sub { id: id.clone(), name: m.file_name().unwrap().to_string_lossy().into(), detail: "LM Studio".into(), bytes: sz.bytes, last_used: Some(sz.newest), pick: false });
            acts.push((id, Action::Remove(m)));
        }
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.subs.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    vec![(s, acts)]
}

/// Quoted pairs from a Steam .vdf/.acf file, first value per key.
fn vdf_pairs(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let q: Vec<&str> = l.split('"').collect();
            (q.len() >= 5).then(|| (q[1].to_string(), q[3].replace("\\\\", "\\")))
        })
        .collect()
}

fn steam() -> Found {
    let root = run("reg", &["query", "HKCU\\Software\\Valve\\Steam", "/v", "SteamPath"])
        .and_then(|o| o.lines().find(|l| l.contains("SteamPath")).and_then(|l| l.split("REG_SZ").nth(1)).map(|p| PathBuf::from(p.trim().replace('/', "\\"))))
        .or_else(|| Some(PathBuf::from("C:\\Program Files (x86)\\Steam")))
        .filter(|p| p.is_dir());
    let Some(root) = root else { return vec![] };
    let mut libs = vec![root.clone()];
    if let Ok(t) = std::fs::read_to_string(root.join("steamapps\\libraryfolders.vdf")) {
        for (k, v) in vdf_pairs(&t) {
            if k == "path" {
                let p = PathBuf::from(v);
                if !libs.iter().any(|l| l.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
                    libs.push(p);
                }
            }
        }
    }
    let now = now_ms();
    let mut s = spot(
        "steam",
        "apps",
        "uninstall",
        "Games",
        "Installed Steam, Riot and Epic games, with when you last played. Your saves usually stay in Steam Cloud, and you can install a game again any time.",
        "Uninstalled through Steam, Riot or Epic · each asks you to confirm",
    );
    let mut acts = vec![];
    let mut shader = vec![];
    for lib in &libs {
        let apps = lib.join("steamapps");
        shader.push(apps.join("shadercache"));
        let Ok(rd) = std::fs::read_dir(&apps) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !n.starts_with("appmanifest_") {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
            let kv: HashMap<String, String> = vdf_pairs(&t).into_iter().rev().collect();
            let get = |k: &str| kv.get(k).cloned().unwrap_or_default();
            let appid = get("appid");
            let bytes: u64 = get("SizeOnDisk").parse().unwrap_or(0);
            if appid.is_empty() || appid == "228980" || bytes < 200_000_000 {
                continue; // 228980 is Steamworks redistributables
            }
            let played: i64 = get("LastPlayed").parse().unwrap_or(0);
            let last = (played > 0).then_some(played * 1000);
            let id = format!("steam/{appid}");
            s.subs.push(Sub {
                id: id.clone(),
                name: get("name"),
                detail: if last.is_some() { lib.to_string_lossy().into_owned() } else { "Never played".into() },
                bytes,
                last_used: last,
                pick: last.is_some_and(|t| now - t > 180 * DAY_MS),
            });
            acts.push((id, Action::Open(format!("steam://uninstall/{appid}"))));
        }
    }
    // Riot (Valorant, League) and Epic games, which Windows' app list often misses.
    for d in b'C'..=b'Z' {
        let base = PathBuf::from(format!("{}:\\Riot Games", d as char));
        for g in children(&base, "") {
            let n = g.file_name().unwrap().to_string_lossy().into_owned();
            if n.eq_ignore_ascii_case("Riot Client") {
                continue;
            }
            let m = measure(&g, None);
            if m.bytes < 500_000_000 {
                continue;
            }
            let id = format!("steam/riot/{n}");
            s.subs.push(Sub { id: id.clone(), name: n.clone(), detail: "Riot Games".into(), bytes: m.bytes, last_used: None, pick: false });
            let client = base.join("Riot Client\\RiotClientServices.exe");
            let product = if n.to_lowercase().contains("league") { "league_of_legends" } else { "valorant" };
            acts.push((id, Action::Run { program: client.to_string_lossy().into(), args: vec![format!("--uninstall-product={product}"), "--uninstall-patchline=live".into()], est: 0 }));
        }
    }
    for e in std::fs::read_dir("C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests").into_iter().flatten().flatten() {
        let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
        let bytes = v["InstallSize"].as_u64().unwrap_or(0);
        if bytes < 500_000_000 {
            continue;
        }
        let id = format!("steam/epic/{}", v["AppName"].as_str().unwrap_or(""));
        s.subs.push(Sub { id: id.clone(), name: v["DisplayName"].as_str().unwrap_or("Epic game").into(), detail: "Epic Games".into(), bytes, last_used: None, pick: false });
        acts.push((id, Action::Open("com.epicgames.launcher://library".into())));
    }
    let mut out = vec![];
    if !s.subs.is_empty() {
        s.subs.sort_by(|a, b| a.last_used.unwrap_or(0).cmp(&b.last_used.unwrap_or(0)).then(b.bytes.cmp(&a.bytes)));
        s.bytes = s.subs.iter().map(|x| x.bytes).sum();
        s.pick = s.subs.iter().any(|x| x.pick);
        out.push((s, acts));
    }
    let sh = existing(shader);
    let m = measure_all(&sh, None);
    if m.bytes > 200_000_000 {
        let mut c = spot("steamshader", "caches", "rebuilds", "Steam shader cache", "Graphics data Steam prepares per game. It rebuilds the next time each game starts.", "Deleted for good · rebuilds itself");
        c.bytes = m.bytes;
        c.last_used = Some(m.newest);
        c.pick = true;
        out.push((c, vec![("steamshader".into(), Action::Clear { paths: sh, days: None })]));
    }
    out
}

fn app_caches(busy: &HashSet<String>) -> Found {
    let l = local();
    let r = roaming();
    let mut out = vec![];

    let mut browsers = vec![];
    for (name, dir, exe) in [
        ("Chrome", l.join("Google\\Chrome\\User Data"), "chrome.exe"),
        ("Edge", l.join("Microsoft\\Edge\\User Data"), "msedge.exe"),
        ("Brave", l.join("BraveSoftware\\Brave-Browser\\User Data"), "brave.exe"),
    ] {
        let mut paths = vec![];
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n == "Default" || n.starts_with("Profile ") {
                    for c in ["Cache", "Code Cache", "GPUCache", "Service Worker\\CacheStorage"] {
                        paths.push(e.path().join(c));
                    }
                }
            }
        }
        browsers.push((name, paths, Some(exe)));
    }
    let s = spot("browsers", "caches", "rebuilds", "Browser caches", "Copies of websites kept to load them faster. Your passwords, history and logins are not touched.", "Deleted for good · rebuilds as you browse");
    out.extend(cache_spot(s, browsers, busy, 50_000_000));

    let s = spot("apps", "caches", "rebuilds", "App caches", "Temporary data kept by Claude, ChatGPT, Discord, Slack, VS Code, Cursor, Postman and other apps. Your chats, messages and settings are not touched.", "Deleted for good · rebuilds itself");
    let mut apps: Vec<(String, Vec<PathBuf>)> = vec![("Spotify".into(), vec![l.join("Spotify\\Data")])];
    let names = ["Cache", "Code Cache", "GPUCache", "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "Service Worker\\CacheStorage", "CachedData", "CachedExtensionVSIXs", "Crashpad\\completed"];
    let mut seen = HashSet::new();
    for base in [r.clone(), l.clone()] {
        for app in children(&base, "") {
            let an = app.file_name().unwrap().to_string_lossy().into_owned();
            if ["google", "microsoft", "bravesoftware", "packages", "temp", "docker", "npm-cache", "pip", "nvidia", "amd"].contains(&an.to_lowercase().as_str()) {
                continue;
            }
            // The app folder itself, or one level down (e.g. Microsoft\\Teams style vendors).
            for root in std::iter::once(app.clone()).chain(children(&app, "")) {
                let ps: Vec<PathBuf> = names.iter().map(|n| root.join(n)).filter(|p| p.is_dir()).collect();
                if ps.is_empty() || !seen.insert(root.to_string_lossy().to_lowercase()) {
                    continue;
                }
                let label = if root == app { an.clone() } else { format!("{an} {}", root.file_name().unwrap().to_string_lossy()) };
                apps.push((label, ps));
            }
        }
    }
    let list: Vec<(&str, Vec<PathBuf>, Option<&str>)> = apps.iter().map(|(n, p)| (n.as_str(), p.clone(), None)).collect();
    if let Some((mut sp, a)) = cache_spot(s, list, busy, 50_000_000) {
        let day = now_ms() - DAY_MS;
        for x in sp.subs.iter_mut() {
            if x.last_used.is_some_and(|t| t > day) {
                x.pick = false;
            }
        }
        sp.pick = sp.subs.iter().any(|x| x.pick);
        out.push((sp, a));
    }

    let gfx = vec![
        ("DirectX", vec![l.join("D3DSCache")], None),
        ("NVIDIA", vec![l.join("NVIDIA\\DXCache"), l.join("NVIDIA\\GLCache")], None),
        ("AMD", vec![l.join("AMD\\DxCache"), l.join("AMD\\DxcCache"), l.join("AMD\\VkCache")], None),
    ];
    let s = spot("shaders", "caches", "rebuilds", "Graphics shader caches", "Drawing data your graphics card prepares for games and apps. It is made again when needed.", "Deleted for good · rebuilds itself");
    out.extend(cache_spot(s, gfx, busy, 50_000_000));
    out
}

fn temp_and_bin() -> Found {
    let mut out = vec![];
    let cutoff = SystemTime::now() - Duration::from_secs(2 * 86_400);
    let paths = existing(vec![env_path("TEMP").unwrap_or_else(|| local().join("Temp")), local().join("CrashDumps")]);
    let m = measure_all(&paths, Some(cutoff));
    if m.bytes > 10_000_000 {
        let mut s = spot("temp", "system", "rebuilds", "Temporary files", "Files apps left in your temp folder and crash reports. Only files older than two days, so nothing in use.", "Deleted for good");
        s.bytes = m.bytes;
        s.last_used = Some(m.newest);
        s.pick = true;
        out.push((s, vec![("temp".into(), Action::Clear { paths, days: Some(2) })]));
    }
    let mut bin = 0;
    for d in b'C'..=b'Z' {
        let p = PathBuf::from(format!("{}:\\$Recycle.Bin", d as char));
        if p.is_dir() {
            bin += measure(&p, None).bytes;
        }
    }
    if bin > 10_000_000 {
        let mut s = spot("bin", "system", "review", "Recycle Bin", "Files you already deleted still take space until the bin is emptied.", "Emptied for good · can't be undone");
        s.bytes = bin;
        out.push((s, vec![("bin".into(), Action::RecycleBin)]));
    }
    out
}

fn windows_leftovers() -> Found {
    let win = env_path("SystemRoot").unwrap_or_else(|| PathBuf::from("C:\\Windows"));
    let drive = win.ancestors().last().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("C:\\"));
    let list = [
        ("Previous Windows installation", drive.join("Windows.old")),
        ("Windows Update downloads", win.join("SoftwareDistribution\\Download")),
        ("Windows temp folder", win.join("Temp")),
        ("Crash memory dumps", win.join("Minidump")),
        ("Error reports", PathBuf::from("C:\\ProgramData\\Microsoft\\Windows\\WER")),
        ("Delivery Optimization cache", win.join("ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization")),
    ];
    let mut s = spot(
        "windows",
        "system",
        "windows",
        "Windows leftovers",
        "Old Windows versions, update downloads and system temp files. Windows' own Disk Cleanup removes them safely.",
        "Opens Windows Disk Cleanup · choose \u{201c}Clean up system files\u{201d}",
    );
    s.admin = true;
    for (i, (name, p)) in list.iter().enumerate() {
        if !p.is_dir() {
            continue;
        }
        let m = measure(p, None);
        if m.bytes < 50_000_000 {
            continue;
        }
        s.subs.push(Sub { id: format!("windows/{i}"), name: (*name).into(), detail: format!("At least this much, some files need admin to see"), bytes: m.bytes, last_used: None, pick: true });
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    let letter = drive.to_string_lossy().chars().next().unwrap_or('C');
    let acts = s.subs.iter().map(|x| (x.id.clone(), Action::Run { program: "cleanmgr.exe".into(), args: vec!["/d".into(), letter.to_string()], est: 0 })).collect();
    vec![(s, acts)]
}

/// Apps that update by side-by-side folders (app-1.2.3) and leave old versions behind,
/// and editor extensions with several versions installed.
fn old_versions(busy: &HashSet<String>) -> Found {
    fn ver(n: &str) -> Vec<u64> {
        n.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(|x| x.parse().unwrap_or(0)).collect()
    }
    let mut s = spot("oldver", "apps", "rebuilds", "Old app versions", "When Claude, Discord, Slack, GitHub Desktop, VS Code or Cursor update, the old version can stay behind. Only versions older than the one in use.", "Folder deleted · the current version is kept");
    let mut acts = vec![];
    let mut add = |name: String, p: PathBuf| {
        let m = measure(&p, None);
        if m.bytes < 30_000_000 {
            return;
        }
        let id = format!("oldver/{}", acts.len());
        s.subs.push(Sub { id: id.clone(), name, detail: p.to_string_lossy().into_owned(), bytes: m.bytes, last_used: (m.newest > 0).then_some(m.newest), pick: true });
        acts.push((id, Action::Remove(p)));
    };
    for app in children(&local(), "") {
        let mut vs = children(&app, "app-");
        if vs.len() < 2 {
            continue;
        }
        // The app is open: after a staged update the running copy can be the "older" one.
        // Leave it until the app is closed and Ferret looks again.
        let running = vs.iter().any(|v| {
            std::fs::read_dir(v).into_iter().flatten().flatten().any(|e| busy.contains(&e.file_name().to_string_lossy().to_lowercase()))
        });
        if running {
            continue;
        }
        vs.sort_by_key(|p| ver(&p.file_name().unwrap().to_string_lossy()));
        vs.pop(); // newest stays
        let an = app.file_name().unwrap().to_string_lossy().into_owned();
        for p in vs {
            add(format!("{an} {}", p.file_name().unwrap().to_string_lossy().trim_start_matches("app-")), p);
        }
    }
    for (editor, dir) in [("VS Code", home().join(".vscode\\extensions")), ("Cursor", home().join(".cursor\\extensions")), ("Windsurf", home().join(".windsurf\\extensions"))] {
        let mut by: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in children(&dir, "") {
            let n = p.file_name().unwrap().to_string_lossy().to_lowercase();
            // publisher.name-1.2.3[-platform]
            let Some(i) = n.find(|c: char| c == '-').and_then(|_| n.char_indices().find(|(i, c)| *c == '-' && n[i + 1..].starts_with(|d: char| d.is_ascii_digit())).map(|(i, _)| i)) else { continue };
            by.entry(n[..i].to_string()).or_default().push(p);
        }
        for (name, mut vs) in by {
            if vs.len() < 2 {
                continue;
            }
            vs.sort_by_key(|p| ver(&p.file_name().unwrap().to_string_lossy()));
            vs.pop();
            for p in vs {
                add(format!("{editor}: {name} (old)"), p);
            }
        }
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.subs.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    s.pick = true;
    vec![(s, acts)]
}

/// Claude Code keeps every conversation; years of them can add up.
fn ai_tools() -> Found {
    let mut s = spot("aitools", "apps", "review", "AI coding assistant history", "Saved conversations and logs from Claude Code, Codex and similar tools. Old ones are rarely opened again.", "Only files older than 3 months are deleted");
    let mut acts = vec![];
    let cut = SystemTime::now() - Duration::from_secs(90 * 86_400);
    for (name, p) in [("Claude Code conversations", home().join(".claude\\projects")), ("Codex sessions", home().join(".codex\\sessions")), ("Claude Code shell snapshots", home().join(".claude\\shell-snapshots"))] {
        if !p.is_dir() {
            continue;
        }
        let m = measure(&p, Some(cut));
        if m.bytes < 50_000_000 {
            continue;
        }
        let id = format!("aitools/{}", acts.len());
        s.subs.push(Sub { id: id.clone(), name: name.into(), detail: format!("{} files older than 3 months", m.files), bytes: m.bytes, last_used: Some(m.newest), pick: false });
        acts.push((id, Action::Clear { paths: vec![p], days: Some(90) }));
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    vec![(s, acts)]
}

/// Old Node.js versions installed with nvm, except the one in use.
fn node_versions() -> Found {
    let root = env_path("NVM_HOME").unwrap_or_else(|| roaming().join("nvm"));
    let vs = children(&root, "v");
    if vs.len() < 2 {
        return vec![];
    }
    let cur = run("node", &["-v"]).map(|v| v.trim().to_lowercase()).unwrap_or_default();
    let mut s = spot("node", "dev", "review", "Old Node.js versions", "Node versions installed with nvm that you are not using. nvm install brings one back in a minute.", "Folder deleted · nvm install brings it back");
    let mut acts = vec![];
    for p in vs {
        let name = p.file_name().unwrap().to_string_lossy().to_lowercase();
        if name == cur {
            continue;
        }
        let m = measure(&p, None);
        let id = format!("node/{name}");
        s.subs.push(Sub { id: id.clone(), name: format!("Node {name}"), detail: if cur.is_empty() { String::new() } else { format!("You use {cur}") }, bytes: m.bytes, last_used: (m.newest > 0).then_some(m.newest), pick: false });
        acts.push((id, Action::Remove(p)));
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    vec![(s, acts)]
}

/// Android emulator images and phone emulators' virtual machines.
fn emulators() -> Found {
    let h = home();
    let l = local();
    let mut s = spot("emu", "apps", "review", "Phone emulators", "Virtual phones from Android Studio, LDPlayer or MEmu. Each one is a full phone's storage.", "Folder deleted · make the virtual phone again if you need it");
    let mut acts = vec![];
    let mut add = |name: String, p: PathBuf, detail: &str| {
        let m = measure(&p, None);
        if m.bytes < 300_000_000 {
            return;
        }
        let id = format!("emu/{}", acts.len());
        s.subs.push(Sub { id: id.clone(), name, detail: detail.into(), bytes: m.bytes, last_used: (m.newest > 0).then_some(m.newest), pick: false });
        acts.push((id, Action::Remove(p)));
    };
    for p in children(&h.join(".android\\avd"), "") {
        let n = p.file_name().unwrap().to_string_lossy().trim_end_matches(".avd").replace('_', " ");
        add(n, p, "Android Studio virtual device");
    }
    for p in children(&l.join("Android\\Sdk\\system-images"), "") {
        let n = format!("Android {} system images", p.file_name().unwrap().to_string_lossy());
        add(n, p, "Downloads again from SDK Manager");
    }
    for base in [PathBuf::from("C:\\LDPlayer\\LDPlayer9\\vms"), PathBuf::from("D:\\LDPlayer\\LDPlayer9\\vms"), PathBuf::from("E:\\LDPlayer\\LDPlayer9\\vms")] {
        for p in children(&base, "leidian") {
            let n = format!("LDPlayer {}", p.file_name().unwrap().to_string_lossy());
            add(n, p, "LDPlayer virtual phone");
        }
    }
    for base in [PathBuf::from("C:\\Program Files\\Microvirt\\MEmu\\MemuHyperv VMs"), PathBuf::from("D:\\Program Files\\Microvirt\\MEmu\\MemuHyperv VMs")] {
        for p in children(&base, "MEmu") {
            let n = format!("MEmu {}", p.file_name().unwrap().to_string_lossy());
            add(n, p, "MEmu virtual phone");
        }
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.subs.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    vec![(s, acts)]
}

/// Old iPhone and iPad backups, Outlook mail copies, the hibernation file.
fn personal_system() -> Found {
    let mut out = vec![];
    let mut s = spot("phone", "apps", "review", "iPhone and iPad backups", "Full copies of a phone, made by iTunes or Apple Devices. Old ones are often for phones you no longer have.", "Folder deleted · can't be undone");
    let mut acts = vec![];
    for base in [roaming().join("Apple Computer\\MobileSync\\Backup"), home().join("Apple\\MobileSync\\Backup")] {
        for p in children(&base, "") {
            let m = measure(&p, None);
            if m.bytes < 100_000_000 {
                continue;
            }
            let id = format!("phone/{}", acts.len());
            s.subs.push(Sub { id: id.clone(), name: "Backup".into(), detail: p.file_name().unwrap().to_string_lossy().into(), bytes: m.bytes, last_used: Some(m.newest), pick: false });
            acts.push((id, Action::Remove(p)));
        }
    }
    if !s.subs.is_empty() {
        s.bytes = s.subs.iter().map(|x| x.bytes).sum();
        out.push((s, acts));
    }

    let ol = local().join("Microsoft\\Outlook");
    let osts: Vec<(PathBuf, u64)> = std::fs::read_dir(&ol)
        .map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".ost")).filter_map(|e| e.metadata().ok().map(|m| (e.path(), m.len()))).collect())
        .unwrap_or_default();
    let total: u64 = osts.iter().map(|x| x.1).sum();
    if total > 1_000_000_000 {
        let mut s = spot("outlook", "apps", "review", "Outlook mail copies", "Offline copies of your mailboxes. Your mail stays on the server; Outlook downloads it again. Lower \u{201c}Mail to keep offline\u{201d} in Outlook to keep this small.", "Opens Outlook's account settings");
        s.bytes = total;
        s.counts = false;
        out.push((s, vec![("outlook".into(), Action::Open("outlook.exe".into()))]));
    }

    let sys = env_path("SystemDrive").map(|d| PathBuf::from(format!("{}\\", d.to_string_lossy()))).unwrap_or_else(|| PathBuf::from("C:\\"));
    let hib = std::fs::read_dir(&sys).ok().and_then(|rd| rd.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case("hiberfil.sys")).and_then(|e| e.metadata().ok()).map(|m| m.len()));
    if let Some(b) = hib.filter(|b| *b > 1_000_000_000) {
        let mut s = spot("hiber", "system", "review", "Hibernation file", "Windows keeps your memory here to resume from hibernate and for Fast Startup. Turning hibernate off removes it; sleep still works.", "Turns off hibernate with powercfg · asks for admin");
        s.bytes = b;
        s.admin = true;
        out.push((s, vec![("hiber".into(), Action::Elevated { program: "powercfg".into(), args: "/h off".into(), est: b })]));
    }
    out
}

/// Installed programs and games, biggest first, from Windows' own list.
fn big_apps() -> Found {
    let script = "$k='Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*'; Get-ItemProperty \"HKLM:\\$k\",\"HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*\",\"HKCU:\\$k\" -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -and $_.EstimatedSize -gt 800000 -and -not $_.SystemComponent } | Select-Object DisplayName,EstimatedSize,InstallDate,InstallLocation,UninstallString,Publisher | ConvertTo-Json -Compress";
    let Some(out) = run("powershell", &["-NoProfile", "-Command", script]) else { return vec![] };
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap_or(serde_json::Value::Null);
    let list = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => return vec![],
    };
    let mut s = spot("bigapps", "apps", "uninstall", "Big apps and games", "Programs over 800 MB, biggest first. Remove the ones you don't open any more; you can install them again.", "Opens the app's own uninstaller");
    let mut acts = vec![];
    let mut seen = HashSet::new();
    for a in list {
        let name = a["DisplayName"].as_str().unwrap_or("").to_string();
        let un = a["UninstallString"].as_str().unwrap_or("").to_string();
        if name.is_empty() || un.is_empty() || un.contains("steam://") || un.to_lowercase().contains("steam.exe") || !seen.insert(name.to_lowercase()) {
            continue;
        }
        let bytes = a["EstimatedSize"].as_u64().unwrap_or(0) * 1024;
        let loc = a["InstallLocation"].as_str().unwrap_or("").trim_matches('"').to_string();
        // When the program last ran: the newest .exe in its folder that was opened.
        let _ = &loc; // Windows rarely records when a program last ran, so no date is shown.
        let last: Option<i64> = None;
        let date = a["InstallDate"].as_str().unwrap_or("");
        let detail = if date.len() == 8 { format!("{} · installed {}-{}-{}", a["Publisher"].as_str().unwrap_or(""), &date[..4], &date[4..6], &date[6..]) } else { a["Publisher"].as_str().unwrap_or("").into() };
        let id = format!("bigapps/{}", acts.len());
        s.subs.push(Sub { id: id.clone(), name, detail, bytes, last_used: last, pick: false });
        acts.push((id, Action::Run { program: "cmd".into(), args: vec!["/c".into(), "start".into(), String::new(), "ms-settings:appsfeatures".into()], est: 0 }));
        let _ = un;
    }
    if s.subs.is_empty() {
        return vec![];
    }
    s.subs.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    s.subs.truncate(25);
    s.bytes = s.subs.iter().map(|x| x.bytes).sum();
    s.counts = false;
    vec![(s, acts)]
}

// ---------------------------------------------------------------- commands

/// Look everywhere. Each place found is also sent as a `deep-spot` event as soon as
/// it is measured, so the list fills in while slower places are still being read.
#[tauri::command]
pub async fn deep_scan(app: AppHandle, state: State<'_, AppState>) -> CmdResult<Vec<Spot>> {
    let db = state.db_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let busy = running();
        let found: Mutex<Found> = Mutex::new(vec![]);
        let push = |f: Found| {
            for (s, _) in &f {
                let _ = app.emit("deep-spot", s);
            }
            found.lock().unwrap().extend(f);
        };
        std::thread::scope(|sc| {
            sc.spawn(|| push(dev_caches(&busy)));
            sc.spawn(|| push(projects(&db)));
            sc.spawn(|| push(docker(&busy)));
            sc.spawn(|| push(linux_disks()));
            sc.spawn(|| push(ai_models(&db)));
            sc.spawn(|| push(old_versions(&busy)));
            sc.spawn(|| push(ai_tools()));
            sc.spawn(|| push(steam()));
            sc.spawn(|| push(app_caches(&busy)));
            sc.spawn(|| push(temp_and_bin()));
            sc.spawn(|| push(windows_leftovers()));
            sc.spawn(|| push(node_versions()));
            sc.spawn(|| push(emulators()));
            sc.spawn(|| push(personal_system()));
            sc.spawn(|| push(big_apps()));
        });
        let found = found.into_inner().unwrap();
        // Space per drive for the Storage page. Docker's prune numbers live inside its
        // disk file, which is already counted, so they are left out here.
        let sys = home().to_string_lossy().chars().next().unwrap_or('C').to_ascii_uppercase();
        let mut per: HashMap<char, Vec<(&'static str, String, u64)>> = HashMap::new();
        for (sp, acts) in &found {
            if sp.id == "docker" {
                continue;
            }
            let lookup: HashMap<&str, &Action> = acts.iter().map(|(k, a)| (k.as_str(), a)).collect();
            let mut add = |id: &str, bytes: u64, detail: &str| {
                let d = lookup.get(id).and_then(|a| action_drive(a)).or_else(|| drive_of(Path::new(detail)).filter(|_| detail.chars().nth(1) == Some(':'))).unwrap_or(sys);
                let v = per.entry(d).or_default();
                match v.iter_mut().find(|x| x.1 == sp.title) {
                    Some(x) => x.2 += bytes,
                    None => v.push((sp.group, sp.title.clone(), bytes)),
                }
            };
            if sp.subs.is_empty() {
                add(&sp.id, sp.bytes, "");
            } else {
                for x in &sp.subs {
                    add(&x.id, x.bytes, &x.detail);
                }
            }
        }
        *by_drive().lock().unwrap() = Some(ByDrive { at: now_ms(), map: per });
        let mut map = actions().lock().unwrap();
        map.clear();
        let mut spots = vec![];
        for (s, acts) in found {
            map.extend(acts);
            spots.push(s);
        }
        spots.sort_by(|a, b| b.counts.cmp(&a.counts).then(b.bytes.cmp(&a.bytes)));
        spots
    })
    .await
    .map_err(|e| e.to_string())
}

/// Clear the picked ids from the last scan.
#[tauri::command]
pub async fn deep_clean(ids: Vec<String>) -> CmdResult<Cleaned> {
    tauri::async_runtime::spawn_blocking(move || {
        let map = actions().lock().unwrap().clone();
        let mut freed = 0u64;
        let mut done = 0;
        let mut notes = vec![];
        let mut opened = HashSet::new();
        let mut shrink = vec![];
        for id in &ids {
            let Some(a) = map.get(id) else { continue };
            match a {
                Action::Clear { paths, days } => {
                    let cut = days.map(|d| SystemTime::now() - Duration::from_secs(d * 86_400));
                    let before = measure_all(paths, cut).bytes;
                    for p in paths {
                        empty_dir(p, cut);
                    }
                    let after = measure_all(paths, cut).bytes;
                    freed += before.saturating_sub(after);
                    if after > before / 10 && after > 50_000_000 {
                        notes.push("Some files were in use and were left alone.".into());
                    }
                    done += 1;
                }
                Action::Remove(p) => {
                    let before = measure(p, None).bytes;
                    let _ = std::fs::remove_dir_all(p);
                    let after = if p.exists() { measure(p, None).bytes } else { 0 };
                    freed += before.saturating_sub(after);
                    done += 1;
                }
                Action::RemoveFile(p) => {
                    let b = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    if crate::thumbs::to_recycle_bin(&[&p.to_string_lossy()]).is_ok() && !p.exists() {
                        freed += b;
                        done += 1;
                    }
                }
                Action::Run { program, args, est } => {
                    let key = format!("{program} {}", args.join(" "));
                    if !opened.insert(key) {
                        continue;
                    }
                    if program == "cleanmgr.exe" {
                        let _ = Command::new(program).args(args).spawn();
                        notes.push("Disk Cleanup is open. Choose \u{201c}Clean up system files\u{201d} to remove the Windows leftovers.".into());
                    } else {
                        let a: Vec<&str> = args.iter().map(String::as_str).collect();
                        if run(program, &a).is_some() {
                            freed += est;
                            done += 1;
                        } else {
                            notes.push(format!("{program} couldn't finish. Is it running?"));
                        }
                    }
                }
                Action::RecycleBin => {
                    let mut before = 0;
                    for d in b'C'..=b'Z' {
                        let p = PathBuf::from(format!("{}:\\$Recycle.Bin", d as char));
                        if p.is_dir() {
                            before += measure(&p, None).bytes;
                        }
                    }
                    let _ = run("powershell", &["-NoProfile", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"]);
                    freed += before;
                    done += 1;
                }
                Action::Open(uri) => {
                    let _ = Command::new("cmd").args(["/c", "start", "", uri]).creation_flags(NO_WINDOW).spawn();
                    if uri.starts_with("steam://") && opened.insert("steam".into()) {
                        notes.push("Steam is asking to confirm each game.".into());
                    }
                }
                Action::Shrink(ps) => shrink.extend(ps.iter().cloned()),
                Action::Elevated { program, args, est } => {
                    let cmd = format!("Start-Process {program} -ArgumentList '{args}' -Verb RunAs -Wait -WindowStyle Hidden");
                    if run("powershell", &["-NoProfile", "-Command", &cmd]).is_some() {
                        freed += est;
                        done += 1;
                    } else {
                        notes.push("Cancelled at the admin prompt.".into());
                    }
                }
            }
        }
        if !shrink.is_empty() {
            if running().contains("docker desktop.exe") {
                notes.push("Quit Docker Desktop first, then shrink its disk again.".into());
            } else {
                let before: u64 = shrink.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
                let script = std::env::temp_dir().join("ferret-shrink.txt");
                let mut body = String::new();
                for p in &shrink {
                    body += &format!("select vdisk file=\"{}\"\r\nattach vdisk readonly\r\ncompact vdisk\r\ndetach vdisk\r\n", p.display());
                }
                if std::fs::write(&script, body).is_ok() {
                    let _ = run("wsl", &["--shutdown"]);
                    let cmd = format!("Start-Process diskpart -ArgumentList '/s \"{}\"' -Verb RunAs -Wait -WindowStyle Hidden", script.display());
                    if run("powershell", &["-NoProfile", "-Command", &cmd]).is_none() {
                        notes.push("Shrinking was cancelled.".into());
                    }
                    let _ = std::fs::remove_file(&script);
                    let after: u64 = shrink.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
                    freed += before.saturating_sub(after);
                    done += 1;
                }
            }
        }
        notes.dedup();
        Cleaned { freed, done, notes }
    })
    .await
    .map_err(|e| e.to_string())
}
