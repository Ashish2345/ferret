//! `ferret`: a developer command line over the engine crates.
//!
//!   ferret scan "C:\Users\me\Documents" D:\
//!   ferret search invoice 4471
//!   ferret shell            (load once, then type searches)
//!   ferret stats

use anyhow::Result;
use clap::{Parser, Subcommand};
use ferret_index::{scan_root, ScanOptions};
use ferret_store::{kind, NameIndex, Store};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Parser)]
#[command(name = "ferret", version, about = "Ferret engine, developer tools")]
struct Cli {
    /// Database file. Default: %LOCALAPPDATA%\Ferret\dev\index.db
    #[arg(long, global = true)]
    db: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Scan folders or whole drives into the index.
    Scan {
        #[arg(required = true)]
        paths: Vec<PathBuf>,
    },
    /// Search file names.
    Search {
        #[arg(required = true)]
        query: Vec<String>,
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
    },
    /// Load the index once, then search line by line (empty line quits).
    Shell {
        #[arg(short, long, default_value_t = 15)]
        limit: usize,
    },
    /// Counts and database size.
    Stats,
}

fn default_db() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Ferret").join("dev").join("index.db")
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let db = cli.db.unwrap_or_else(default_db);
    let store = Store::open(&db)?;

    match cli.cmd {
        Cmd::Scan { paths } => scan(store, &paths),
        Cmd::Search { query, limit } => {
            let started = Instant::now();
            let ix = store.load_name_index()?;
            println!("loaded {} names in {}", ix.len(), ms(started.elapsed()));
            search(&store, &ix, &query.join(" "), limit)
        }
        Cmd::Shell { limit } => shell(&store, limit),
        Cmd::Stats => stats(&store, &db),
    }
}

fn scan(mut store: Store, paths: &[PathBuf]) -> Result<()> {
    let opts = ScanOptions::default();
    for path in paths {
        println!("scanning {} ...", path.display());
        let (s, r) = scan_root(store, path, &opts)?;
        store = s;
        let secs = r.elapsed.as_secs_f64().max(0.001);
        println!(
            "  {} files, {} folders, {} in {:.1} s ({:.0} files/s)",
            r.files,
            r.folders,
            size(r.bytes as i64),
            secs,
            r.files as f64 / secs
        );
        println!(
            "  {} removed since last scan, {} folders skipped, {} unreadable, {} commits",
            r.removed, r.skipped, r.errors, r.commits
        );
    }
    Ok(())
}

fn search(store: &Store, ix: &NameIndex, query: &str, limit: usize) -> Result<()> {
    // Time several runs: the first can include page faults.
    let mut times = Vec::new();
    let mut hits = Vec::new();
    for _ in 0..7 {
        let t = Instant::now();
        hits = ix.search(query, limit);
        times.push(t.elapsed());
    }
    times.sort();
    let total = ix.count(query);
    println!("{total} matches, best {} shown, search took {} (median of 7)", hits.len(), ms(times[3]));
    for h in &hits {
        let i = h.index;
        let folder = store.folder_path(ix.folder_ids[i])?.unwrap_or_default();
        println!(
            "  {:<48} {:>9}  {:<9} {}",
            truncate(ix.name(i), 48),
            size(ix.sizes[i]),
            kind::label(ix.kinds[i]),
            folder
        );
    }
    Ok(())
}

fn shell(store: &Store, limit: usize) -> Result<()> {
    let started = Instant::now();
    let ix = store.load_name_index()?;
    println!(
        "loaded {} names in {} ({} in memory). Type a search, empty line to quit.",
        ix.len(),
        ms(started.elapsed()),
        size(ix.memory_bytes() as i64)
    );
    let stdin = std::io::stdin();
    loop {
        print!("> ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 || line.trim().is_empty() {
            return Ok(());
        }
        search(store, &ix, line.trim(), limit)?;
    }
}

fn stats(store: &Store, db: &std::path::Path) -> Result<()> {
    let c = store.counts()?;
    let file_size = |p: PathBuf| std::fs::metadata(p).map(|m| m.len() as i64).unwrap_or(0);
    let db_bytes = file_size(db.to_path_buf()) + file_size(db.with_extension("db-wal"));
    println!("database   {}", db.display());
    println!("size       {}", size(db_bytes));
    println!("drives     {}", c.volumes);
    println!("folders    {}", c.folders);
    println!("files      {} ({})", c.files, size(c.bytes));
    println!("deleted    {} (tombstones)", c.deleted);
    Ok(())
}

fn ms(d: Duration) -> String {
    let v = d.as_secs_f64() * 1000.0;
    if v < 10.0 {
        format!("{v:.2} ms")
    } else {
        format!("{v:.0} ms")
    }
}

fn size(bytes: i64) -> String {
    let b = bytes as f64;
    match bytes {
        b0 if b0 < 1024 => format!("{bytes} B"),
        b0 if b0 < 1024 * 1024 => format!("{:.1} KB", b / 1024.0),
        b0 if b0 < 1024 * 1024 * 1024 => format!("{:.1} MB", b / 1048576.0),
        _ => format!("{:.2} GB", b / 1073741824.0),
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}
