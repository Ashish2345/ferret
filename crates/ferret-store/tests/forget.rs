use ferret_store::Store;

#[test]
fn forget_paths_marks_files_and_folders_gone() {
    let s = Store::open_in_memory().unwrap();
    let c = s.connection();
    c.execute_batch(
        "INSERT INTO volumes (id, serial, kind, scan_mode) VALUES (1, 'X', 1, 2);
         INSERT INTO folders (id, volume_id, parent_id, name, path, path_lc) VALUES (1, 1, NULL, 'C:', 'C:\\', 'c:\\');
         INSERT INTO folders (id, volume_id, parent_id, name, path, path_lc) VALUES (2, 1, 1, 'Docs', 'C:\\Docs', 'c:\\docs');
         INSERT INTO folders (id, volume_id, parent_id, name, path, path_lc) VALUES (3, 1, 2, 'Old', 'C:\\Docs\\Old', 'c:\\docs\\old');",
    )
    .unwrap();
    for (id, folder, name) in [(1i64, 2i64, "Bill.pdf"), (2, 2, "keep.txt"), (3, 3, "a.txt"), (4, 1, "top.txt")] {
        c.execute(
            "INSERT INTO files (id, file_key, volume_id, folder_id, name, kind, size, first_seen_at) VALUES (?1, ?2, 1, ?3, ?4, 0, 1, 0)",
            rusqlite::params![id, vec![id as u8; 24], folder, name],
        )
        .unwrap();
    }
    let mut ids = s
        .forget_paths(&["C:\\Docs\\Bill.pdf".into(), "C:\\Docs\\Old".into(), "C:\\top.txt".into()])
        .unwrap();
    ids.sort();
    assert_eq!(ids, vec![1, 3, 4]);
    let left: i64 = c.query_row("SELECT count(*) FROM files WHERE deleted_at IS NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 1);
}
