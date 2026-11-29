//! 任务相关命令：读取快照、增删改、批量替换、删除记录队列、JSON 导入导出、通知调度。

use std::fs;
use std::sync::atomic::Ordering;

use rusqlite::{params, Connection};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

use crate::notifications;
use crate::db::{
    get_app_setting_value, patch_existing_task, persist_delete, persist_tasks, query_tasks,
    write_task, DeadlineTask,
};
use crate::state::{broadcast_revision, AppState};

#[tauri::command]
pub(crate) async fn export_tasks_json(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    // Take a snapshot, then release the DB lock before the user opens a dialog.
    let payload = {
        let db = state.db.lock().map_err(|error| error.to_string())?;
        let tasks = query_tasks(&db).map_err(|error| error.to_string())?;
        let exported_at: String = db.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |row| row.get(0)).map_err(|error| error.to_string())?;
        serde_json::to_string_pretty(&serde_json::json!({ "version": 1, "exportedAt": exported_at, "tasks": tasks })).map_err(|error| error.to_string())?
    };
    let Some(file) = app.dialog().file().add_filter("JSON", &["json"]).set_file_name("deadline-panel.json").blocking_save_file() else { return Ok(None); };
    let path = file.into_path().map_err(|error| error.to_string())?;
    fs::write(&path, payload).map_err(|error| error.to_string())?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
pub(crate) async fn read_import_json(app: AppHandle) -> Result<Option<String>, String> {
    let Some(file) = app.dialog().file().add_filter("JSON", &["json"]).blocking_pick_file() else { return Ok(None); };
    let path = file.into_path().map_err(|error| error.to_string())?;
    if fs::metadata(&path).map_err(|error| error.to_string())?.len() > 8 * 1024 * 1024 { return Err("JSON exceeds the 8 MiB import limit".into()); }
    fs::read_to_string(path).map(Some).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn pending_deletes(
    namespace: String,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<String>, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    let mut stmt = db
        .prepare("SELECT task_id FROM pending_deletes WHERE namespace = ?1")
        .map_err(|error| error.to_string())?;
    let rows = stmt
        .query_map(params![namespace], |row| row.get(0))
        .map_err(|error| error.to_string())?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn acknowledge_delete(
    namespace: String,
    id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    db.execute(
        "DELETE FROM pending_deletes WHERE namespace = ?1 AND task_id = ?2",
        params![namespace, id],
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) fn state_revision(state: tauri::State<'_, AppState>) -> Result<u64, String> {
    let _db = state.db.lock().map_err(|error| error.to_string())?;
    Ok(state.revision.load(Ordering::SeqCst))
}

#[tauri::command]
pub(crate) fn list_tasks(state: tauri::State<'_, AppState>) -> Result<Vec<DeadlineTask>, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    query_tasks(&db)
}

#[tauri::command]
pub(crate) fn load_snapshot(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    Ok(serde_json::json!({
        "tasks": query_tasks(&db)?,
        "focusLimit": get_app_setting_value(&db, "focus_limit").map_err(|error| error.to_string())?,
        "language": get_app_setting_value(&db, "app_language").map_err(|error| error.to_string())?,
        "appearance": get_app_setting_value(&db, "appearance_preferences").map_err(|error| error.to_string())?,
        "revision": state.revision.load(Ordering::SeqCst)
    }))
}

#[tauri::command]
pub(crate) fn save_tasks(
    tasks: Vec<DeadlineTask>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if tasks.is_empty() {
        return Ok(());
    }
    let mut db = state.db.lock().map_err(|error| error.to_string())?;
    persist_tasks(&mut db, &tasks).map_err(|error| error.to_string())?;
    refresh_scheduled_notifications(&app, &db);
    broadcast_revision(&app, &state);
    Ok(())
}

#[tauri::command]
pub(crate) fn patch_task(
    id: String,
    fields: serde_json::Value,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<DeadlineTask, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    let task = patch_existing_task(&db, &id, fields)?;
    refresh_scheduled_notifications(&app, &db);
    broadcast_revision(&app, &state);
    Ok(task)
}

#[tauri::command]
pub(crate) fn save_task(
    task: DeadlineTask,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<DeadlineTask, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    write_task(&db, &task).map_err(|error| error.to_string())?;
    refresh_scheduled_notifications(&app, &db);
    broadcast_revision(&app, &state);
    Ok(task)
}

#[tauri::command]
pub(crate) fn delete_task(
    id: String,
    namespace: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut db = state.db.lock().map_err(|error| error.to_string())?;
    persist_delete(&mut db, &id, namespace.as_deref()).map_err(|error| error.to_string())?;
    refresh_scheduled_notifications(&app, &db);
    broadcast_revision(&app, &state);
    Ok(())
}

#[tauri::command]
pub(crate) fn replace_tasks(
    tasks: Vec<DeadlineTask>,
    expected_revision: Option<u64>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let mut db = state.db.lock().map_err(|error| error.to_string())?;
    if expected_revision.is_some_and(|revision| revision != state.revision.load(Ordering::SeqCst)) {
        return Err("revision_conflict".into());
    }
    let tx = db.transaction().map_err(|error| error.to_string())?;
    tx.execute("DELETE FROM tasks", [])
        .map_err(|error| error.to_string())?;

    for task in tasks {
        tx.execute(
            "INSERT INTO tasks (
                id, title, due_at, priority, status, notes, source, is_current, created_at, updated_at, completed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                task.id,
                task.title,
                task.due_at,
                task.priority,
                task.status,
                task.notes,
                task.source,
                if task.is_current { 1 } else { 0 },
                task.created_at,
                task.updated_at,
                task.completed_at
            ],
        )
        .map_err(|error| error.to_string())?;
    }

    tx.commit().map_err(|error| error.to_string())?;
    refresh_scheduled_notifications(&app, &db);
    broadcast_revision(&app, &state);
    Ok(())
}

#[tauri::command]
pub(crate) fn schedule_notifications(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<usize, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    notifications::schedule(&db, &app.config().identifier)
}

pub(crate) fn refresh_scheduled_notifications(app: &AppHandle, db: &Connection) {
    if let Err(error) = notifications::refresh(db, &app.config().identifier) {
        let _ = app.emit("deadline-notification-error", error);
    } else {
        let _ = app.emit("deadline-notification-error", "");
    }
}
