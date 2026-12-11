//! What the window process holds in memory.

use anyhow::Result;
use ferret_index::ScanProgress;
use ferret_store::{NameIndex, Store};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

pub struct AppState {
    pub db_path: PathBuf,
    /// Read connections for the screens. Each call gets its own, so a slow question
    /// (duplicates across millions of files) never makes search or status wait.
    /// Scans use their own connection.
    pub reader: ReaderPool,
    /// Every file name, swapped for a fresh one after each scan.
    pub index: RwLock<Arc<NameIndex>>,
    /// Files Ferret deleted since the names were last loaded; search leaves them out.
    pub gone: RwLock<std::collections::HashSet<i64>>,
    /// The Clean up summary, kept until the index changes: (index version, groups).
    pub cleanup_cache: Mutex<Option<((usize, usize), Vec<crate::library::Group>)>>,
    /// True until the first load of the names after start.
    pub index_loading: AtomicBool,
    pub scan: Arc<ScanState>,
}

#[derive(Default)]
pub struct ScanState {
    pub running: AtomicBool,
    pub progress: Arc<ScanProgress>,
    /// The root being scanned right now.
    pub current: Mutex<Option<String>>,
    pub last: Mutex<Option<ScanSummary>>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ScanSummary {
    pub roots: usize,
    pub files: u64,
    pub folders: u64,
    pub bytes: u64,
    pub removed: u64,
    pub unreadable: u64,
    pub seconds: f64,
    pub error: Option<String>,
    pub finished_at: i64,
}

impl AppState {
    pub fn open() -> Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        // Ferret used to be called Ordela: carry the old index, undo log and settings over once.
        for (old, new) in [("Ordela", "Ferret"), ("app.ordela.desktop", "app.ferret.desktop")] {
            let (o, n) = (base.join(old), base.join(new));
            if o.is_dir() && !n.exists() {
                let _ = std::fs::rename(&o, &n);
            }
        }
        let db_path = base.join("Ferret").join("index.db");
        let reader = Store::open(&db_path)?;
        // The names load in the background after the window shows (see main.rs), so
        // Ferret opens at once even with millions of files.
        Ok(Self {
            reader: ReaderPool::new(db_path.clone(), reader),
            db_path,
            index: RwLock::new(Arc::new(NameIndex::default())),
            index_loading: AtomicBool::new(true),
            gone: RwLock::new(Default::default()),
            cleanup_cache: Mutex::new(None),
            scan: Arc::new(ScanState::default()),
        })
    }

    /// Older scans called every .exe an installer, including a program's own (`env\\Scripts\\httpx.exe`).
    /// Put those right without a rescan. Cheap: only folders holding a .exe are read.
    pub fn fix_installer_kinds(&self) -> Result<usize> {
        use ferret_store::kind::{INSTALLER, OTHER};
        let store = Store::open(&self.db_path)?;
        let c = store.connection();
        let folders: Vec<(i64, String)> = c
            .prepare(&format!(
                "SELECT id, path_lc FROM folders WHERE id IN (
                   SELECT DISTINCT folder_id FROM files WHERE kind = {INSTALLER} AND ext = 'exe' AND deleted_at IS NULL)"
            ))?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let tx = c.unchecked_transaction()?;
        let mut fixed = 0;
        for (id, path_lc) in folders.iter().filter(|(_, p)| ferret_index::kind::is_program_dir(p)) {
            let _ = path_lc;
            fixed += tx.execute(
                &format!(
                    "UPDATE files SET kind = {OTHER} WHERE folder_id = ?1 AND kind = {INSTALLER} AND ext = 'exe'
                       AND lower(name) NOT LIKE '%setup%' AND lower(name) NOT LIKE '%install%'"
                ),
                [id],
            )?;
        }
        tx.commit()?;
        Ok(fixed)
    }

    /// Indexes made before Ferret knew about code projects: mark the files inside them once,
    /// so the Library and Clean up skip them without a rescan. New scans mark them as they go.
    pub fn fix_project_flags(&self) -> Result<usize> {
        let done_file = self.db_path.with_file_name("fixups.txt");
        let done = std::fs::read_to_string(&done_file).unwrap_or_default();
        if done.lines().any(|l| l == "projects-1") {
            return Ok(0);
        }
        let store = Store::open(&self.db_path)?;
        let c = store.connection();
        let mut roots: Vec<(i64, String)> = c
            .prepare(
                "SELECT DISTINCT d.volume_id, d.path_lc FROM files f JOIN folders d ON d.id = f.folder_id
                 WHERE f.deleted_at IS NULL AND (lower(f.name) IN ('package.json', 'cargo.toml', 'pyproject.toml',
                   'setup.py', 'setup.cfg', 'requirements.txt', 'pipfile', 'go.mod', 'pom.xml', 'build.gradle',
                   'build.gradle.kts', 'settings.gradle', 'composer.json', 'gemfile', 'wrangler.toml',
                   'cmakelists.txt', 'makefile', 'pubspec.yaml', 'deno.json', 'tsconfig.json', '.gitignore', 'pyvenv.cfg')
                   OR lower(f.name) LIKE '%.sln' OR lower(f.name) LIKE '%.csproj' OR lower(f.name) LIKE '%.vcxproj')
                 UNION
                 SELECT p.volume_id, p.path_lc FROM folders d JOIN folders p ON p.id = d.parent_id
                 WHERE lower(d.name) IN ('venv', '.venv', '__pycache__', '.idea')",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        roots.retain(|(_, p)| !ferret_index::kind::is_personal_root(p));
        roots.sort_by(|a, b| a.1.cmp(&b.1));
        // A project inside a project is already covered.
        let mut top: Vec<(i64, String)> = Vec::new();
        for (v, p) in roots {
            if top.last().map_or(true, |(_, t)| !(p == *t || p.starts_with(&format!("{t}\\")))) {
                top.push((v, p));
            }
        }
        let tx = c.unchecked_transaction()?;
        let mut marked = 0;
        {
            let mut st = tx.prepare(&format!(
                "UPDATE files SET flags = flags | {p} WHERE (flags & {p}) = 0 AND folder_id IN (
                   SELECT id FROM folders WHERE volume_id = ?1 AND (path_lc = ?2 OR (path_lc >= ?3 AND path_lc < ?4)))",
                p = ferret_store::flags::PROJECT
            ))?;
            for (v, p) in &top {
                let base = p.trim_end_matches('\\');
                marked += st.execute(rusqlite::params![v, p, format!("{base}\\"), format!("{base}]")])?;
            }
        }
        tx.commit()?;
        let _ = std::fs::write(&done_file, format!("{done}projects-1\n"));
        Ok(marked)
    }

    /// Mark paths Ferret just deleted or moved as gone, everywhere at once.
    pub fn forget(&self, paths: &[String]) {
        if let Ok(ids) = self.reader.lock().and_then(|r| r.forget_paths(paths).map_err(|e| e.to_string())) {
            self.gone.write().expect("gone lock").extend(ids);
        }
    }

    pub fn index(&self) -> Arc<NameIndex> {
        self.index.read().expect("index lock").clone()
    }

    pub fn reload_index(&self) -> Result<()> {
        // Its own connection: loading millions of names must not hold the shared reader,
        // or every screen waits on it.
        // One reload at a time, so an older snapshot can never be installed last.
        static RELOAD: Mutex<()> = Mutex::new(());
        let _one = RELOAD.lock().unwrap_or_else(|e| e.into_inner());
        // Deletions marked before this load began are in it; later ones must stay hidden.
        let before: std::collections::HashSet<i64> = self.gone.read().expect("gone lock").clone();
        let fresh = Store::open(&self.db_path)?.load_name_index()?;
        *self.index.write().expect("index lock") = Arc::new(fresh);
        self.gone.write().expect("gone lock").retain(|id| !before.contains(id));
        Ok(())
    }
}

/// A few SQLite read connections, handed out one per call. WAL lets them all read at
/// once. `lock()` keeps the shape of the old single `Mutex<Store>`.
pub struct ReaderPool {
    db: PathBuf,
    free: Mutex<Vec<Store>>,
}

pub struct Reader<'a> {
    pool: &'a ReaderPool,
    store: Option<Store>,
}

impl ReaderPool {
    fn new(db: PathBuf, first: Store) -> Self {
        Self { db, free: Mutex::new(vec![first]) }
    }
    pub fn lock(&self) -> std::result::Result<Reader<'_>, String> {
        let spare = self.free.lock().map_err(|e| e.to_string())?.pop();
        let store = match spare {
            Some(s) => s,
            None => Store::open(&self.db).map_err(|e| format!("{e:#}"))?,
        };
        Ok(Reader { pool: self, store: Some(store) })
    }
}

impl std::ops::Deref for Reader<'_> {
    type Target = Store;
    fn deref(&self) -> &Store {
        self.store.as_ref().expect("reader")
    }
}
impl std::ops::DerefMut for Reader<'_> {
    fn deref_mut(&mut self) -> &mut Store {
        self.store.as_mut().expect("reader")
    }
}
impl Drop for Reader<'_> {
    fn drop(&mut self) {
        if let (Some(s), Ok(mut free)) = (self.store.take(), self.pool.free.lock()) {
            if free.len() < 4 {
                free.push(s);
            }
        }
    }
}

/// Run a command's work on a blocking thread, so SQLite, disk or network work never holds
/// one of the few async workers (with them all busy, search stops answering).
pub async fn off<T: Send + 'static>(
    app: tauri::AppHandle,
    f: impl FnOnce(&AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<AppState>())).await.map_err(|e| e.to_string())?
}
