//! SQLite 访问：数据库路径、建表与迁移、示例任务、任务读写和备份。

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub(crate) const SEED_TASKS_V2_SETTING_KEY: &str = "seed_tasks_v2";

pub(crate) struct SeedTaskSpec {
    pub(crate) id: &'static str,
    pub(crate) title: &'static str,
    pub(crate) day_offset: i64,
    pub(crate) due_time: &'static str,
    pub(crate) priority: &'static str,
    pub(crate) notes: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeadlineTask {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) due_at: String,
    pub(crate) priority: String,
    pub(crate) status: String,
    pub(crate) notes: String,
    pub(crate) source: String,
    pub(crate) is_current: bool,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
    pub(crate) completed_at: Option<String>,
}

pub(crate) fn query_tasks(db: &Connection) -> Result<Vec<DeadlineTask>, String> {
    let mut statement = db
        .prepare(
            "SELECT id, title, due_at, priority, status, notes, source, is_current, created_at, updated_at, completed_at
             FROM tasks
             ORDER BY due_at ASC,
                      CASE priority
                        WHEN 'urgent' THEN 4
                        WHEN 'high' THEN 3
                        WHEN 'medium' THEN 2
                        ELSE 1
                      END DESC,
                      created_at ASC",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok(DeadlineTask {
                id: row.get(0)?,
                title: row.get(1)?,
                due_at: row.get(2)?,
                priority: row.get(3)?,
                status: row.get(4)?,
                notes: row.get(5)?,
                source: row.get(6)?,
                is_current: row.get::<_, i64>(7)? != 0,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
                completed_at: row.get(10)?,
            })
        })
        .map_err(|error| error.to_string())?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

pub(crate) fn write_task(db: &Connection, task: &DeadlineTask) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO tasks (
            id, title, due_at, priority, status, notes, source, is_current, created_at, updated_at, completed_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            due_at = excluded.due_at,
            priority = excluded.priority,
            status = excluded.status,
            notes = excluded.notes,
            source = excluded.source,
            is_current = excluded.is_current,
            updated_at = excluded.updated_at,
            completed_at = excluded.completed_at",
        params![
            &task.id,
            &task.title,
            &task.due_at,
            &task.priority,
            &task.status,
            &task.notes,
            &task.source,
            if task.is_current { 1 } else { 0 },
            &task.created_at,
            &task.updated_at,
            &task.completed_at
        ],
    )
    ?;

    Ok(())
}

pub(crate) fn persist_tasks(db: &mut Connection, tasks: &[DeadlineTask]) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    for task in tasks {
        write_task(&tx, task)?;
    }
    tx.commit()
}

pub(crate) fn patch_existing_task(
    db: &Connection,
    id: &str,
    fields: serde_json::Value,
) -> Result<DeadlineTask, String> {
    let task = db.query_row("SELECT id, title, due_at, priority, status, notes, source, is_current, created_at, updated_at, completed_at FROM tasks WHERE id = ?1", params![id], |row| {
        Ok(DeadlineTask { id: row.get(0)?, title: row.get(1)?, due_at: row.get(2)?, priority: row.get(3)?, status: row.get(4)?, notes: row.get(5)?, source: row.get(6)?, is_current: row.get::<_, i64>(7)? != 0, created_at: row.get(8)?, updated_at: row.get(9)?, completed_at: row.get(10)? })
    }).map_err(|error| error.to_string())?;
    let mut value = serde_json::to_value(&task).map_err(|error| error.to_string())?;
    for (key, field) in fields.as_object().ok_or("invalid task patch")? {
        if ![
            "title",
            "dueAt",
            "priority",
            "status",
            "notes",
            "source",
            "isCurrent",
            "completedAt",
            "updatedAt",
        ]
        .contains(&key.as_str())
        {
            return Err(format!("unsupported task field: {key}"));
        }
        value[key] = field.clone();
    }
    let updated: DeadlineTask = serde_json::from_value(value).map_err(|error| error.to_string())?;
    if updated.title.trim().is_empty()
        || !["urgent", "high", "medium", "low"].contains(&updated.priority.as_str())
        || !["active", "completed", "postponed"].contains(&updated.status.as_str())
    {
        return Err("invalid task fields".into());
    }
    if updated.is_current && updated.status != "completed" && !task.is_current {
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE is_current = 1 AND status != 'completed'",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        if count >= 2 {
            return Err("current_task_limit".into());
        }
    }
    write_task(db, &updated).map_err(|error| error.to_string())?;
    Ok(updated)
}

pub(crate) fn persist_delete(db: &mut Connection, id: &str, namespace: Option<&str>) -> rusqlite::Result<()> {
    let tx = db.transaction()?;
    if let Some(namespace) = namespace {
        tx.execute(
            "INSERT OR IGNORE INTO pending_deletes(namespace, task_id) VALUES (?1, ?2)",
            params![namespace, &id],
        )?;
    }
    tx.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn database_path(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    // Debug-only acceptance profile: never redirect a distributed build's data.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("DEADLINE_PANEL_ACCEPTANCE_DATA_DIR") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir)?;
        return Ok(dir.join("deadline-panel.sqlite3"));
    }
    let dir = app.path().app_data_dir()?;
    fs::create_dir_all(&dir)?;
    Ok(dir.join("deadline-panel.sqlite3"))
}

pub(crate) fn backup_database_file(
    db_path: &PathBuf,
    label: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let parent = db_path
        .parent()
        .ok_or_else(|| "database parent directory not found".to_string())?;
    let backup_dir = parent.join("backups");
    fs::create_dir_all(&backup_dir)?;
    let backup_path = backup_dir.join(format!(
        "deadline-panel-{}-{}.sqlite3",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
        label
    ));
    let source = Connection::open(db_path)?;
    source.execute(
        "VACUUM INTO ?1",
        params![backup_path.to_string_lossy().to_string()],
    )?;
    Ok(backup_path.to_string_lossy().to_string())
}

pub(crate) fn chrono_like_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default();
    seconds.to_string()
}

pub(crate) fn get_app_setting_value(db: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .ok())
}

pub(crate) fn set_app_setting_value(db: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    let now = chrono_like_now();
    db.execute(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now],
    )?;
    Ok(())
}

pub(crate) fn configure_database(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA busy_timeout = 5000;
        PRAGMA foreign_keys = ON;
        ",
    )?;
    Ok(())
}

pub(crate) fn initialize_database(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS pending_deletes (namespace TEXT NOT NULL, task_id TEXT NOT NULL, PRIMARY KEY(namespace, task_id));")?;
    db.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS tasks (
          id TEXT PRIMARY KEY,
          title TEXT NOT NULL,
          due_at TEXT NOT NULL,
          priority TEXT NOT NULL CHECK (priority IN ('low', 'medium', 'high', 'urgent')),
          status TEXT NOT NULL CHECK (status IN ('active', 'completed', 'postponed')),
          notes TEXT NOT NULL DEFAULT '',
          source TEXT NOT NULL DEFAULT 'manual',
          is_current INTEGER NOT NULL DEFAULT 0,
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL,
          completed_at TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_tasks_status_due_at
        ON tasks (status, due_at);

        CREATE INDEX IF NOT EXISTS idx_tasks_due_priority
        ON tasks (due_at, priority);

        CREATE TABLE IF NOT EXISTS app_settings (
          key TEXT PRIMARY KEY,
          value TEXT NOT NULL,
          updated_at TEXT NOT NULL
        );
        ",
    )?;

    ensure_task_columns(db)?;
    seed_initial_tasks(db)?;
    migrate_seed_tasks_v2(db)
}

pub(crate) fn ensure_task_columns(db: &Connection) -> rusqlite::Result<()> {
    let mut statement = db.prepare("PRAGMA table_info(tasks)")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(1))?;
    let mut has_is_current = false;

    for row in rows {
        if row? == "is_current" {
            has_is_current = true;
            break;
        }
    }

    if !has_is_current {
        db.execute(
            "ALTER TABLE tasks ADD COLUMN is_current INTEGER NOT NULL DEFAULT 0",
            [],
        )?;
    }

    Ok(())
}

pub(crate) fn seed_initial_tasks(db: &Connection) -> rusqlite::Result<()> {
    let seed_flag: Option<String> = db
        .query_row(
            "SELECT value FROM app_settings WHERE key = 'seed_tasks_v1'",
            [],
            |row| row.get(0),
        )
        .ok();

    if seed_flag.is_some() {
        return Ok(());
    }

    let task_count: i64 = db.query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))?;
    if task_count == 0 {
        for task in seed_task_specs() {
            let day_modifier = format!("+{} days", task.day_offset);
            db.execute(
                "INSERT INTO tasks (
                    id, title, due_at, priority, status, notes, source, is_current, created_at, updated_at, completed_at
                 ) VALUES (
                    ?1,
                    ?2,
                    date('now', 'localtime', ?3) || 'T' || ?4 || ':00',
                    ?5,
                    'active',
                    ?6,
                    'seed',
                    0,
                    strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'),
                    strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'),
                    NULL
                 )",
                params![
                    task.id,
                    task.title,
                    day_modifier,
                    task.due_time,
                    task.priority,
                    task.notes,
                ],
            )?;
        }
    }

    db.execute(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params!["seed_tasks_v1", "done", chrono_like_now()],
    )?;

    Ok(())
}

pub(crate) fn migrate_seed_tasks_v2(db: &Connection) -> rusqlite::Result<()> {
    if get_app_setting_value(db, SEED_TASKS_V2_SETTING_KEY)?.is_some() {
        return Ok(());
    }

    for task in seed_task_specs() {
        let day_modifier = format!("+{} days", task.day_offset);
        db.execute(
            "UPDATE tasks
             SET title = ?1,
                 due_at = date('now', 'localtime', ?2) || 'T' || ?3 || ':00',
                 priority = ?4,
                 notes = ?5,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')
             WHERE id = ?6 AND source = 'seed'",
            params![
                task.title,
                day_modifier,
                task.due_time,
                task.priority,
                task.notes,
                task.id
            ],
        )?;
    }

    set_app_setting_value(db, SEED_TASKS_V2_SETTING_KEY, "done")?;
    Ok(())
}

pub(crate) fn seed_task_specs() -> Vec<SeedTaskSpec> {
    vec![
        SeedTaskSpec {
            id: "seed-graph-mining-quiz",
            title: "示例：课程小测",
            day_offset: 1,
            due_time: "23:59",
            priority: "high",
            notes: "示例任务，可直接修改或删除",
        },
        SeedTaskSpec {
            id: "seed-lab-report",
            title: "示例：提交报告",
            day_offset: 3,
            due_time: "18:00",
            priority: "medium",
            notes: "示例任务，可直接修改或删除",
        },
        SeedTaskSpec {
            id: "seed-paper-reading",
            title: "示例：阅读材料",
            day_offset: 7,
            due_time: "23:59",
            priority: "medium",
            notes: "示例任务，可直接修改或删除",
        },
    ]
}

#[allow(dead_code)]
pub(crate) fn default_tasks() -> Vec<DeadlineTask> {
    vec![
        DeadlineTask {
            id: "seed-graph-mining-quiz".into(),
            title: "示例：课程小测".into(),
            due_at: "2026-06-23T23:59:00+09:00".into(),
            priority: "high".into(),
            status: "active".into(),
            notes: "示例任务，可直接修改或删除".into(),
            source: "seed".into(),
            is_current: false,
            created_at: "2026-06-21T09:00:00+09:00".into(),
            updated_at: "2026-06-21T09:00:00+09:00".into(),
            completed_at: None,
        },
        DeadlineTask {
            id: "seed-lab-report".into(),
            title: "示例：提交报告".into(),
            due_at: "2026-06-25T18:00:00+09:00".into(),
            priority: "medium".into(),
            status: "active".into(),
            notes: "示例任务，可直接修改或删除".into(),
            source: "seed".into(),
            is_current: false,
            created_at: "2026-06-21T09:05:00+09:00".into(),
            updated_at: "2026-06-21T09:05:00+09:00".into(),
            completed_at: None,
        },
        DeadlineTask {
            id: "seed-paper-reading".into(),
            title: "示例：阅读材料".into(),
            due_at: "2026-06-28T23:59:00+09:00".into(),
            priority: "medium".into(),
            status: "active".into(),
            notes: "示例任务，可直接修改或删除".into(),
            source: "seed".into(),
            is_current: false,
            created_at: "2026-06-21T09:10:00+09:00".into(),
            updated_at: "2026-06-21T09:10:00+09:00".into(),
            completed_at: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_database_seeds_once() {
        let db = Connection::open_in_memory().expect("open in-memory database");

        initialize_database(&db).expect("initialize database");
        let first_count: i64 = db
            .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
            .expect("count seeded tasks");
        assert_eq!(first_count, 3);

        initialize_database(&db).expect("initialize database again");
        let second_count: i64 = db
            .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
            .expect("count seeded tasks after second init");
        assert_eq!(second_count, 3);
    }

    #[test]
    fn deletion_outbox_survives_reopen_and_is_atomic() {
        let path = std::env::temp_dir().join(format!(
            "deadline-outbox-test-{}-{}.sqlite3",
            std::process::id(),
            chrono_like_now()
        ));
        {
            let mut db = Connection::open(&path).unwrap();
            initialize_database(&db).unwrap();
            let id: String = db
                .query_row("SELECT id FROM tasks LIMIT 1", [], |row| row.get(0))
                .unwrap();
            db.execute_batch("CREATE TRIGGER block_delete BEFORE DELETE ON tasks BEGIN SELECT RAISE(ABORT, 'test failure'); END;").unwrap();
            assert!(persist_delete(&mut db, &id, Some("account-a")).is_err());
            let count: i64 = db
                .query_row("SELECT COUNT(*) FROM pending_deletes", [], |row| row.get(0))
                .unwrap();
            assert_eq!(count, 0, "failed delete must roll back the outbox insert");
            db.execute_batch("DROP TRIGGER block_delete").unwrap();
            persist_delete(&mut db, &id, Some("account-a")).unwrap();
        }
        {
            let db = Connection::open(&path).unwrap();
            let count: i64 = db
                .query_row(
                    "SELECT COUNT(*) FROM pending_deletes WHERE namespace = 'account-a'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1);
            let count: i64 = db
                .query_row(
                    "SELECT COUNT(*) FROM pending_deletes WHERE namespace = 'account-b'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 0);
        }
        std::fs::remove_file(path).unwrap();
    }

    fn synthetic_task(id: &str, title: &str) -> DeadlineTask {
        serde_json::from_value(serde_json::json!({"id":id,"title":title,"dueAt":"2026-12-01T00:00:00Z","priority":"medium","status":"active","notes":"","source":"manual","isCurrent":false,"createdAt":"2026-10-03T00:00:00Z","updatedAt":"2026-10-03T00:00:00Z","completedAt":null})).unwrap()
    }

    #[test]
    fn batch_failure_rolls_back_all_tasks() {
        let mut db = Connection::open_in_memory().unwrap();
        initialize_database(&db).unwrap();
        db.execute_batch("CREATE TRIGGER reject_synthetic BEFORE INSERT ON tasks WHEN NEW.title = 'reject' BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;").unwrap();
        let tasks = vec![
            synthetic_task("batch-first", "accept"),
            synthetic_task("batch-second", "reject"),
        ];
        assert!(persist_tasks(&mut db, &tasks).is_err());
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM tasks WHERE id LIKE 'batch-%'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn backup_includes_uncheckpointed_wal() {
        let dir = std::env::temp_dir().join(format!(
            "deadline-backup-test-{}-{}",
            std::process::id(),
            chrono_like_now()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("source.sqlite3");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE evidence(value TEXT); INSERT INTO evidence VALUES ('in-wal');").unwrap();
        let backup = backup_database_file(&path, "test").unwrap();
        {
            let copied = Connection::open(&backup).unwrap();
            let value: String = copied
                .query_row("SELECT value FROM evidence", [], |row| row.get(0))
                .unwrap();
            assert_eq!(value, "in-wal");
        }
        drop(db);
        std::fs::remove_file(backup).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir.join("backups")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn independent_patches_preserve_other_task_fields() {
        let db = Connection::open_in_memory().unwrap();
        initialize_database(&db).unwrap();
        write_task(&db, &synthetic_task("partial", "initial")).unwrap();
        patch_existing_task(&db, "partial", serde_json::json!({"title":"new title"})).unwrap();
        let updated =
            patch_existing_task(&db, "partial", serde_json::json!({"notes":"new notes"})).unwrap();
        assert_eq!(updated.title, "new title");
        assert_eq!(updated.notes, "new notes");
        assert!(
            patch_existing_task(&db, "partial", serde_json::json!({"id":"different"})).is_err()
        );
    }
}
