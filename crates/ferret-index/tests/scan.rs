#![cfg(windows)]

use ferret_index::{scan_root, ScanOptions};
use ferret_store::Store;
use std::fs;
use std::path::Path;

fn write(root: &Path, rel: &str, bytes: usize) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, vec![b'x'; bytes]).unwrap();
}

fn names(store: &Store, q: &str) -> Vec<String> {
    let ix = store.load_name_index().unwrap();
    ix.search(q, 50).into_iter().map(|h| ix.name(h.index).to_string()).collect()
}

#[test]
fn scan_search_rename_and_delete() {
    let disk = tempfile::tempdir().unwrap();
    let root = disk.path();
    write(root, "Documents/Invoice_INV-4471.pdf", 10);
    write(root, "Documents/Bills/electricity nov.pdf", 20);
    write(root, "Pictures/Wedding/IMG_0001.jpg", 30);
    write(root, "Pictures/Screenshot 2026-12-01.png", 40);
    write(root, "code/app/node_modules/lib/index.js", 50); // excluded folder
    write(root, "code/app/main.rs", 60);

    let db_dir = tempfile::tempdir().unwrap();
    let store = Store::open(&db_dir.path().join("index.db")).unwrap();

    // First scan.
    let (store, report) = scan_root(store, root, &ScanOptions::default()).unwrap();
    assert_eq!(report.files, 5, "{report:?}");
    assert_eq!(report.bytes, 10 + 20 + 30 + 40 + 60);
    assert_eq!(report.errors, 0);
    assert!(report.skipped >= 1, "node_modules is skipped");
    assert_eq!(names(&store, "4471"), vec!["Invoice_INV-4471.pdf"]);
    assert!(names(&store, "index.js").is_empty());
    let counts = store.counts().unwrap();
    assert_eq!(counts.files, 5);

    // Screenshot flag and folder path.
    let (flags, folder): (i64, String) = store
        .connection()
        .query_row(
            "SELECT f.flags, d.path FROM files f JOIN folders d ON d.id = f.folder_id
             WHERE f.name LIKE 'Screenshot%'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(flags & 1, 1);
    assert!(folder.ends_with("Pictures"), "{folder}");

    // Rename and move a file, delete another, add one. Ids stay with moved files.
    let id_before: i64 = store
        .connection()
        .query_row("SELECT id FROM files WHERE name = 'IMG_0001.jpg'", [], |r| r.get(0))
        .unwrap();
    fs::rename(
        root.join("Pictures/Wedding/IMG_0001.jpg"),
        root.join("Pictures/Wedding cake.jpg"),
    )
    .unwrap();
    fs::remove_file(root.join("Documents/Bills/electricity nov.pdf")).unwrap();
    write(root, "Downloads/new download.zip", 70);

    let (store, report) = scan_root(store, root, &ScanOptions::default()).unwrap();
    assert_eq!(report.files, 5);
    assert_eq!(report.removed, 1, "{report:?}");
    assert_eq!(names(&store, "wedding cake"), vec!["Wedding cake.jpg"]);
    assert!(names(&store, "img_0001").is_empty());
    assert!(names(&store, "electricity").is_empty());
    assert_eq!(names(&store, "new download"), vec!["new download.zip"]);
    let id_after: i64 = store
        .connection()
        .query_row("SELECT id FROM files WHERE name = 'Wedding cake.jpg'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(id_before, id_after, "a moved file keeps its row");

    // A removed folder takes its files with it.
    fs::remove_dir_all(root.join("code")).unwrap();
    let (store, report) = scan_root(store, root, &ScanOptions::default()).unwrap();
    assert_eq!(report.removed, 1);
    assert!(names(&store, "main.rs").is_empty());
}

#[test]
fn build_folders_with_a_cache_tag_are_skipped() {
    let disk = tempfile::tempdir().unwrap();
    let root = disk.path();
    write(root, "proj/src/main.rs", 10);
    write(root, "proj/target/CACHEDIR.TAG", 5);
    write(root, "proj/target/release/dep-graph.part.bin", 50);
    write(root, "home/.cargo/registry/crate.rs", 50);

    let db_dir = tempfile::tempdir().unwrap();
    let store = Store::open(&db_dir.path().join("index.db")).unwrap();
    let (store, report) = scan_root(store, root, &ScanOptions::default()).unwrap();
    assert_eq!(report.files, 1, "{report:?}");
    assert!(names(&store, "dep-graph").is_empty());
    assert_eq!(names(&store, "main.rs"), vec!["main.rs"]);
}

#[test]
fn files_inside_code_projects_are_flagged() {
    let disk = tempfile::tempdir().unwrap();
    let root = disk.path();
    write(root, "work/api/package.json", 5);
    write(root, "work/api/docs/LICENSE-mit.txt", 5);
    write(root, "personal/notes.txt", 5);

    let db_dir = tempfile::tempdir().unwrap();
    let store = Store::open(&db_dir.path().join("index.db")).unwrap();
    let (store, _) = scan_root(store, root, &ScanOptions::default()).unwrap();
    let flag = |name: &str| -> i64 {
        store.connection().query_row("SELECT flags FROM files WHERE name = ?1", [name], |r| r.get(0)).unwrap()
    };
    let p = ferret_store::flags::PROJECT as i64;
    assert_ne!(flag("LICENSE-mit.txt") & p, 0);
    assert_ne!(flag("package.json") & p, 0);
    assert_eq!(flag("notes.txt") & p, 0);
}
