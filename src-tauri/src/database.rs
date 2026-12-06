use rusqlite::{params, Connection, ErrorCode, OpenFlags, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::{error::Error, fs, io::ErrorKind, path::Path, sync::Mutex};
use tauri::Manager;
use tempfile::TempPath;

const PRIMARY: &str = "desklist.sqlite3";
const BACKUP: &str = "desklist.backup.sqlite3";
const SCHEMA_VERSION: i64 = 1;
const DATA_VERSION: i64 = 1;
const SCHEMA: &str = "
    CREATE TABLE lists (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, sort_order INTEGER NOT NULL,
        created_at TEXT NOT NULL, updated_at TEXT NOT NULL
    ) STRICT;
    CREATE TABLE tasks (
        list_id TEXT NOT NULL REFERENCES lists(id) ON DELETE CASCADE, id TEXT NOT NULL,
        title TEXT NOT NULL, completed INTEGER NOT NULL CHECK(completed IN (0, 1)),
        sort_order INTEGER NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
        completed_at TEXT, PRIMARY KEY(list_id, id)
    ) STRICT;
    CREATE TABLE app (
        id INTEGER PRIMARY KEY CHECK(id = 1), version INTEGER NOT NULL,
        active_list_id TEXT NOT NULL REFERENCES lists(id)
    ) STRICT;
    CREATE TABLE settings (
        id INTEGER PRIMARY KEY CHECK(id = 1), always_on_top INTEGER NOT NULL,
        floating_window_enabled INTEGER NOT NULL, launch_at_startup INTEGER NOT NULL,
        start_hidden INTEGER NOT NULL, show_completed INTEGER NOT NULL,
        move_completed_to_bottom INTEGER NOT NULL, close_to_tray_hint_shown INTEGER NOT NULL
    ) STRICT;
    PRAGMA user_version = 1;";

type DbResult<T> = Result<T, Box<dyn Error>>;
static DATABASE_LOCK: Mutex<()> = Mutex::new(());

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppData {
    version: i64,
    active_list_id: String,
    lists: Vec<TodoList>,
    settings: AppSettings,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TodoList {
    id: String,
    name: String,
    sort_order: i64,
    created_at: String,
    updated_at: String,
    tasks: Vec<TodoTask>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TodoTask {
    id: String,
    title: String,
    completed: bool,
    sort_order: i64,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppSettings {
    always_on_top: bool,
    floating_window_enabled: bool,
    launch_at_startup: bool,
    start_hidden: bool,
    show_completed: bool,
    move_completed_to_bottom: bool,
    close_to_tray_hint_shown: bool,
}

#[derive(Debug, Serialize)]
pub struct LoadResult {
    data: AppData,
    recovered: bool,
}

fn with_database<T>(
    app: &tauri::AppHandle,
    f: impl FnOnce(&Path) -> DbResult<T>,
) -> Result<T, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let _guard = DATABASE_LOCK.lock().map_err(|_| "Database lock poisoned")?;
    f(&dir).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn db_load(app: tauri::AppHandle) -> Result<Option<LoadResult>, String> {
    with_database(&app, load)
}

#[tauri::command(async)]
pub fn db_initialize(
    app: tauri::AppHandle,
    data: AppData,
    backup: Option<AppData>,
) -> Result<LoadResult, String> {
    with_database(&app, |dir| initialize(dir, data, backup.as_ref()))
}

#[tauri::command(async)]
pub fn db_save(
    app: tauri::AppHandle,
    data: AppData,
    backup: Option<AppData>,
) -> Result<(), String> {
    with_database(&app, |dir| save(dir, &data, backup.as_ref()))
}

// Opening without CREATE is important: inspecting a missing database must never create one.
fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA trusted_schema = OFF;")?;
    Ok(conn)
}

fn read_rows(db: &Connection) -> DbResult<AppData> {
    let active_list_id = db.query_row("SELECT active_list_id FROM app WHERE id = 1", [], |r| {
        r.get(0)
    })?;
    let settings = db.query_row(
        "SELECT always_on_top, floating_window_enabled, launch_at_startup, start_hidden,
         show_completed, move_completed_to_bottom, close_to_tray_hint_shown FROM settings WHERE id = 1",
        [],
        |r| Ok(AppSettings {
            always_on_top: r.get(0)?,
            floating_window_enabled: r.get(1)?,
            launch_at_startup: r.get(2)?,
            start_hidden: r.get(3)?,
            show_completed: r.get(4)?,
            move_completed_to_bottom: r.get(5)?,
            close_to_tray_hint_shown: r.get(6)?,
        }),
    )?;
    let mut list_query = db.prepare(
        "SELECT id, name, sort_order, created_at, updated_at FROM lists ORDER BY sort_order, rowid",
    )?;
    let mut task_query = db.prepare(
        "SELECT id, title, completed, sort_order, created_at, updated_at, completed_at
        FROM tasks WHERE list_id = ? ORDER BY sort_order, rowid",
    )?;
    let mut lists = Vec::new();
    let mut rows = list_query.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let tasks = task_query
            .query_map([&id], |r| {
                Ok(TodoTask {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    completed: r.get(2)?,
                    sort_order: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                    completed_at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        lists.push(TodoList {
            id,
            name: row.get(1)?,
            sort_order: row.get(2)?,
            created_at: row.get(3)?,
            updated_at: row.get(4)?,
            tasks,
        });
    }
    Ok(AppData {
        version: DATA_VERSION,
        active_list_id,
        lists,
        settings,
    })
}

// `schema` is a hard-coded SQLite attachment name (main or previous), never caller input.
fn clear_rows(tx: &Transaction<'_>, schema: &str) -> rusqlite::Result<()> {
    tx.execute_batch(&format!(
        "DELETE FROM {schema}.app; DELETE FROM {schema}.settings;
         DELETE FROM {schema}.tasks; DELETE FROM {schema}.lists;"
    ))
}

fn insert_rows(tx: &Transaction<'_>, schema: &str, data: &AppData) -> DbResult<()> {
    if data.version != DATA_VERSION {
        return Err(format!("Unsupported app data version {}", data.version).into());
    }
    let mut insert_list = tx.prepare(&format!("INSERT INTO {schema}.lists (id, name, sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?)"))?;
    let mut insert_task = tx.prepare(&format!("INSERT INTO {schema}.tasks (list_id, id, title, completed, sort_order, created_at, updated_at, completed_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)"))?;
    for list in &data.lists {
        insert_list.execute(params![
            list.id,
            list.name,
            list.sort_order,
            list.created_at,
            list.updated_at
        ])?;
        for task in &list.tasks {
            insert_task.execute(params![
                list.id,
                task.id,
                task.title,
                task.completed,
                task.sort_order,
                task.created_at,
                task.updated_at,
                task.completed_at
            ])?;
        }
    }
    tx.execute(
        &format!("INSERT INTO {schema}.app (id, version, active_list_id) VALUES (1, ?, ?)"),
        params![data.version, data.active_list_id],
    )?;
    let s = &data.settings;
    tx.execute(&format!("INSERT INTO {schema}.settings (id, always_on_top, floating_window_enabled, launch_at_startup,
        start_hidden, show_completed, move_completed_to_bottom, close_to_tray_hint_shown) VALUES (1, ?, ?, ?, ?, ?, ?, ?)"),
        params![s.always_on_top, s.floating_window_enabled, s.launch_at_startup, s.start_hidden, s.show_completed, s.move_completed_to_bottom, s.close_to_tray_hint_shown])?;
    Ok(())
}

enum Snapshot<T> {
    Missing,
    Corrupt(String),
    Valid(T),
}

fn is_sqlite_corruption(err: &(dyn Error + 'static)) -> bool {
    matches!(
        err.downcast_ref::<rusqlite::Error>()
            .and_then(|e| e.sqlite_error_code()),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

fn inspect(path: &Path) -> DbResult<Snapshot<AppData>> {
    examine(path, true, read_rows)
}

// Probe format and singleton rows cheaply on save. Scan and materialize the snapshot
// only for loading, recovery, or diagnosing a SQLite corruption error during a save.
fn examine<T>(
    path: &Path,
    full_check: bool,
    read: impl FnOnce(&Connection) -> DbResult<T>,
) -> DbResult<Snapshot<T>> {
    let metadata = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Snapshot::Missing),
        other => other?,
    };
    if !metadata.is_file() {
        return Err(format!("Not a regular database file: {}", path.display()).into());
    }
    let check = || -> DbResult<Snapshot<T>> {
        let mut conn = open(path)?;
        let tx = conn.transaction()?;
        let schema: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if schema == 0 && metadata.len() == 0 {
            return Ok(Snapshot::Corrupt("Empty database file".into()));
        }
        if schema != SCHEMA_VERSION {
            return Err(format!("Unsupported database schema version {schema}").into());
        }
        let version: Option<i64> = tx
            .query_row("SELECT version FROM app WHERE id = 1", [], |r| r.get(0))
            .optional()?;
        if let Some(v) = version {
            if v != DATA_VERSION {
                return Err(format!("Unsupported app data version {v}").into());
            }
        }
        if version.is_none()
            || !tx
                .prepare("SELECT 1 FROM settings WHERE id = 1")?
                .exists([])?
        {
            return Ok(Snapshot::Corrupt("Missing app or settings row".into()));
        }
        if full_check {
            let result: String = tx.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
            if result != "ok" {
                // Some I/O failures are reported as diagnostic rows by quick_check rather than SQLite errors.
                if result.contains("error code=") {
                    return Err(result.into());
                }
                return Ok(Snapshot::Corrupt(result));
            }
            if tx.prepare("PRAGMA foreign_key_check")?.exists([])? {
                return Ok(Snapshot::Corrupt("Broken database foreign keys".into()));
            }
        }
        Ok(Snapshot::Valid(read(&tx)?))
    };
    match check() {
        Err(e) if is_sqlite_corruption(e.as_ref()) => Ok(Snapshot::Corrupt(e.to_string())),
        Err(e) => Err(format!("{}: {e}", path.display()).into()),
        ok => ok,
    }
}

// Finish and close a standalone database in the same directory before publishing it.
// Readers never encounter a half-created schema or partially restored database.
fn stage(dir: &Path, data: &AppData) -> DbResult<TempPath> {
    let temp = tempfile::NamedTempFile::new_in(dir)?.into_temp_path();
    let mut conn = open(&temp)?;
    let tx = conn.transaction()?;
    tx.execute_batch(SCHEMA)?;
    insert_rows(&tx, "main", data)?;
    tx.commit()?;
    Ok(temp)
}

fn ensure_no_sidecars(path: &Path) -> DbResult<()> {
    // A hot rollback journal or WAL must not be replayed against a different database.
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut sidecar = path.as_os_str().to_owned();
        sidecar.push(suffix);
        match fs::symlink_metadata(&sidecar) {
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
            Ok(_) => {
                return Err(format!(
                    "Refusing to replace database with pending sidecar {sidecar:?}"
                )
                .into())
            }
        }
    }
    Ok(())
}

fn load(dir: &Path) -> DbResult<Option<LoadResult>> {
    let path = dir.join(PRIMARY);
    let problem = match inspect(&path)? {
        Snapshot::Valid(data) => {
            return Ok(Some(LoadResult {
                data,
                recovered: false,
            }))
        }
        Snapshot::Corrupt(why) => Some(why),
        Snapshot::Missing => None,
    };
    ensure_no_sidecars(&path)?;
    match inspect(&dir.join(BACKUP))? {
        Snapshot::Valid(data) => {
            let temp = stage(dir, &data)?;
            if problem.is_some() {
                temp.persist(&path)?;
            } else {
                temp.persist_noclobber(&path)?;
            }
            Ok(Some(LoadResult {
                data,
                recovered: true,
            }))
        }
        Snapshot::Corrupt(why) => {
            Err(format!("No usable database; backup is corrupt: {why}").into())
        }
        Snapshot::Missing => match problem {
            Some(why) => {
                Err(format!("Primary database is corrupt and no backup exists: {why}").into())
            }
            None => {
                ensure_no_sidecars(&dir.join(BACKUP))?;
                Ok(None)
            }
        },
    }
}

fn initialize(dir: &Path, data: AppData, backup: Option<&AppData>) -> DbResult<LoadResult> {
    if let Some(current) = load(dir)? {
        return Ok(current);
    }
    fs::create_dir_all(dir)?;
    let primary = stage(dir, &data)?;
    let previous = backup.map(|b| stage(dir, b)).transpose()?;
    // An interrupted legacy seed must never leave only a stale backup to recover from.
    primary.persist_noclobber(dir.join(PRIMARY))?;
    if let Some(previous) = previous {
        previous.persist_noclobber(dir.join(BACKUP))?;
    }
    Ok(LoadResult {
        data,
        recovered: false,
    })
}

fn prepare_save(dir: &Path, full_check: bool) -> DbResult<()> {
    let probe = |path: &Path| examine(path, full_check, |_| Ok(()));
    if !matches!(probe(&dir.join(PRIMARY))?, Snapshot::Valid(())) {
        load(dir)?.ok_or("Database is not initialized")?;
    }
    let path = dir.join(BACKUP);
    let replace = match probe(&path)? {
        Snapshot::Valid(()) => return Ok(()),
        Snapshot::Missing => false,
        Snapshot::Corrupt(_) => true,
    };
    ensure_no_sidecars(&path)?;
    let current = load(dir)?.ok_or("Database is not initialized")?.data;
    let temp = stage(dir, &current)?;
    if replace {
        temp.persist(path)?;
    } else {
        temp.persist_noclobber(path)?;
    }
    Ok(())
}

fn save(dir: &Path, data: &AppData, backup: Option<&AppData>) -> DbResult<()> {
    prepare_save(dir, false)?;
    match write_pair(dir, data, backup) {
        // Corruption on a non-header page may only be reported while actually copying
        // the rows. Fully inspect both files, recover from the valid one, and retry once.
        Err(e) if is_sqlite_corruption(e.as_ref()) => {
            prepare_save(dir, true)?;
            write_pair(dir, data, backup)
        }
        other => other,
    }
}

fn write_pair(dir: &Path, data: &AppData, backup: Option<&AppData>) -> DbResult<()> {
    let path = dir.join(BACKUP);
    // With on-disk databases in rollback-journal mode SQLite commits (or rolls back)
    // the primary and its attached backup together, including pre-import/reset backups.
    let mut conn = open(&dir.join(PRIMARY))?;
    conn.execute(
        "ATTACH DATABASE ? AS previous",
        [path.to_str().ok_or("Non-UTF-8 database path")?],
    )?;
    for schema in ["main", "previous"] {
        let mode: String =
            conn.query_row(&format!("PRAGMA {schema}.journal_mode = DELETE"), [], |r| {
                r.get(0)
            })?;
        if mode != "delete" {
            return Err("Cannot enable SQLite rollback journal".into());
        }
        conn.execute_batch(&format!("PRAGMA {schema}.synchronous = FULL"))?;
    }
    let tx = conn.transaction()?;
    clear_rows(&tx, "previous")?;
    if let Some(backup) = backup {
        insert_rows(&tx, "previous", backup)?;
    } else {
        // Both schemas were version-checked. Copy the committed rows directly in SQLite.
        for table in ["lists", "tasks", "app", "settings"] {
            tx.execute_batch(&format!(
                "INSERT INTO previous.{table} SELECT * FROM main.{table}"
            ))?;
        }
    }
    clear_rows(&tx, "main")?;
    insert_rows(&tx, "main", data)?;
    tx.commit()?;
    Ok(())
}
