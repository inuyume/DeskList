use super::*;
use serde_json::json;
use tempfile::tempdir;

fn sample(name: &str) -> AppData {
    let t0 = "2026-03-01T10:00:00Z";
    let t1 = "2026-03-02T20:00:00Z";
    // Task IDs are list-local. Completed timestamps and all settings survive JSON -> SQL -> JSON.
    serde_json::from_value(json!({
        "version": 1, "activeListId": "work",
        "lists": [
            {"id": "home", "name": name, "sortOrder": 0, "createdAt": t0, "updatedAt": t1,
             "tasks": [{"id": "shared", "title": "牛奶", "completed": false, "sortOrder": 0,
                        "createdAt": t0, "updatedAt": t0, "completedAt": null}]},
            {"id": "work", "name": "工作", "sortOrder": 1, "createdAt": t0, "updatedAt": t1,
             "tasks": [{"id": "shared", "title": "Send report", "completed": true, "sortOrder": 0,
                        "createdAt": t0, "updatedAt": t1, "completedAt": t1}]}
        ],
        "settings": {"alwaysOnTop": true, "floatingWindowEnabled": false, "launchAtStartup": true,
                     "startHidden": false, "showCompleted": true, "moveCompletedToBottom": false, "closeToTrayHintShown": true}
    })).unwrap()
}

fn assert_file(path: &Path, expected: &AppData) {
    match inspect(path).unwrap() {
        Snapshot::Valid(actual) => assert_eq!(&actual, expected),
        _ => panic!("Expected a valid database at {}", path.display()),
    }
}

#[test]
fn initialize_round_trips_and_never_reimports_legacy() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path().join("资料 O'Brien");
    let original = sample("current");
    let old = sample("legacy backup");
    assert!(load(&dir).unwrap().is_none());
    assert!(!dir.exists());
    assert!(
        !initialize(&dir, original.clone(), Some(&old))
            .unwrap()
            .recovered
    );
    let loaded = load(&dir).unwrap().unwrap();
    assert_eq!(
        serde_json::to_value(loaded).unwrap(),
        json!({"data": original, "recovered": false})
    );
    assert_eq!(
        initialize(&dir, sample("other window"), None).unwrap().data,
        original
    );
    assert_file(&dir.join(BACKUP), &old);
}

#[test]
fn saves_keep_previous_or_explicit_snapshot_and_remove_old_rows() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let original = sample("original");
    let mut next = sample("next");
    next.lists.remove(0);
    next.lists[0].sort_order = 0;
    next.lists[0].tasks.clear();
    initialize(dir, original.clone(), None).unwrap();
    save(dir, &next, None).unwrap();
    assert_file(&dir.join(PRIMARY), &next);
    assert_file(&dir.join(BACKUP), &original);
    let pre_edit = sample("pending edits before import");
    save(dir, &original, Some(&pre_edit)).unwrap();
    assert_file(&dir.join(PRIMARY), &original);
    assert_file(&dir.join(BACKUP), &pre_edit);
}

#[test]
fn load_repairs_corrupt_empty_and_missing_primary_from_backup() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let previous = sample("previous");
    initialize(dir, sample("current"), Some(&previous)).unwrap();
    for damage in [
        Some(b"not a database".as_slice()),
        Some(b"".as_slice()),
        None,
    ] {
        let path = dir.join(PRIMARY);
        match damage {
            Some(bytes) => fs::write(&path, bytes).unwrap(),
            None => fs::remove_file(&path).unwrap(),
        }
        let recovered = load(dir).unwrap().unwrap();
        assert!(recovered.recovered);
        assert_eq!(recovered.data, previous);
        assert_file(&path, &previous);
        assert_file(&dir.join(BACKUP), &previous);
        assert!(!load(dir).unwrap().unwrap().recovered);
    }
}

#[test]
fn load_recovers_missing_singletons_and_broken_references() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let old = sample("previous");
    initialize(dir, sample("current"), Some(&old)).unwrap();
    for damage in [
        "DELETE FROM app",
        "DELETE FROM settings",
        "PRAGMA foreign_keys=OFF; UPDATE app SET active_list_id='missing'",
    ] {
        open(&dir.join(PRIMARY))
            .unwrap()
            .execute_batch(damage)
            .unwrap();
        let restored = load(dir).unwrap().unwrap();
        assert!(restored.recovered);
        assert_eq!(restored.data, old);
    }
}

#[test]
fn save_repairs_backup_with_broken_header_or_task_page() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let path = dir.join(BACKUP);
    let original = sample("original");
    let updated = sample("updated");
    initialize(dir, original.clone(), Some(&sample("older"))).unwrap();
    fs::write(&path, b"bad header").unwrap();
    save(dir, &updated, None).unwrap();
    assert_file(&path, &original);

    // The header, app row and settings remain readable. SQLite discovers the broken
    // b-tree page only when touching tasks; the ordinary fast path cannot detect it.
    let conn = open(&path).unwrap();
    let page: usize = conn
        .query_row(
            "SELECT rootpage FROM sqlite_schema WHERE name = 'tasks'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let size: usize = conn
        .query_row("PRAGMA page_size", [], |r| r.get(0))
        .unwrap();
    drop(conn);
    let mut bytes = fs::read(&path).unwrap();
    bytes[(page - 1) * size] = 0xff;
    fs::write(&path, bytes).unwrap();
    assert!(matches!(inspect(&path).unwrap(), Snapshot::Corrupt(_)));
    save(dir, &original, None).unwrap();
    assert_file(&path, &updated);
    assert_file(&dir.join(PRIMARY), &original);
}

#[test]
fn initialization_never_replaces_unreadable_or_future_databases() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let primary = dir.join(PRIMARY);
    fs::write(&primary, b"unreadable").unwrap();
    assert!(initialize(dir, sample("default"), None).is_err());
    assert_eq!(fs::read(&primary).unwrap(), b"unreadable");
    fs::remove_file(&primary).unwrap();
    initialize(dir, sample("future"), Some(&sample("fallback"))).unwrap();
    open(&primary)
        .unwrap()
        .execute_batch("PRAGMA user_version=2")
        .unwrap();
    assert!(initialize(dir, sample("default"), None).is_err());
    assert!(save(dir, &sample("overwrite"), None).is_err());
    let schema: i64 = open(&primary)
        .unwrap()
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(schema, 2);
    fs::remove_file(&primary).unwrap();
    fs::create_dir(&primary).unwrap();
    assert!(load(dir).is_err()); // Non-corruption filesystem errors don't trigger recovery.
    assert!(primary.is_dir());
}

#[test]
fn save_refuses_newer_backup_and_rolls_back_both_files_on_constraint_failure() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    let current = sample("current");
    let backup = sample("older");
    let backup_path = dir.join(BACKUP);
    initialize(dir, current.clone(), Some(&backup)).unwrap();
    let mut duplicate = sample("new");
    let task = duplicate.lists[0].tasks[0].clone();
    duplicate.lists[0].tasks.push(task);
    assert!(save(dir, &duplicate, Some(&sample("transient backup"))).is_err());
    assert_file(&dir.join(PRIMARY), &current);
    assert_file(&backup_path, &backup);
    open(&backup_path)
        .unwrap()
        .execute_batch("PRAGMA user_version=99")
        .unwrap();
    assert!(save(dir, &sample("attempt"), None).is_err());
    assert_file(&dir.join(PRIMARY), &current);
    assert!(inspect(&backup_path)
        .err()
        .unwrap()
        .to_string()
        .contains("99"));
}
