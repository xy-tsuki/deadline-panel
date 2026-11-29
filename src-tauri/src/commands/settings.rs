//! 设置相关命令：键值设置、外观偏好、数据目录与备份、窗口材质。

use std::process::Command;
use std::time::Duration;

use rusqlite::{params, Connection};
use tauri::{AppHandle, Manager};

use crate::db::{backup_database_file, get_app_setting_value, set_app_setting_value};
use crate::state::{broadcast_revision, AppState};
use crate::system::resolved_native_language;
use crate::tray::refresh_tray_menu;
use crate::window::fullscreen::update_fullscreen_auto_hide;
#[cfg(windows)]
use crate::material;

/// Reports the current no-blur renderer and native material request count.
#[tauri::command]
pub(crate) fn get_material_diagnostics()->serde_json::Value {
    #[cfg(windows)] {material::diagnostics()}
    #[cfg(not(windows))] {serde_json::json!({})}
}

#[tauri::command]
pub(crate) async fn set_window_material(window: tauri::WebviewWindow, dark: bool, low_power: Option<bool>) -> Result<String, String> {
    #[cfg(windows)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let target = window.clone();
        window.run_on_main_thread(move || {
            // Keep native title bars and system controls in the selected theme.
            let result = target.set_theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }))
                .map_err(|error|error.to_string())
                .and_then(|_| material::apply(&target,dark,low_power.unwrap_or(false)));
            let _ = tx.send(result);
        }).map_err(|error| error.to_string())?;
        let mode = rx.recv_timeout(Duration::from_secs(5)).map_err(|error| error.to_string())??;
        Ok(mode.into())
    }
    #[cfg(not(windows))]
    { let _ = (window, dark); Ok("compatibility".into()) }
}

#[tauri::command]
pub(crate) fn get_app_settings(keys: Vec<String>, state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    let mut values = serde_json::Map::new();
    for key in keys { values.insert(key.clone(), serde_json::json!(get_app_setting_value(&db, &key).map_err(|error| error.to_string())?)); }
    Ok(values.into())
}

#[tauri::command]
pub(crate) fn set_app_settings(values: std::collections::HashMap<String, String>, app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    // This batch is for sync configuration; unrelated preference side effects
    // remain on their dedicated commands.
    if values.keys().any(|key| !matches!(key.as_str(), "sync_supabase_url" | "sync_supabase_anon_key" | "sync_code")) { return Err("Unsupported batch setting".into()); }
    let mut db = state.db.lock().map_err(|error| error.to_string())?;
    let tx = db.transaction().map_err(|error| error.to_string())?;
    for (key, value) in values { set_app_setting_value(&tx, &key, &value).map_err(|error| error.to_string())?; }
    tx.commit().map_err(|error| error.to_string())?;
    broadcast_revision(&app, &state);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_app_setting(
    key: String,
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>, String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    let value = db
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .ok();
    Ok(value)
}

pub(crate) fn merge_appearance_preferences(
    db: &Connection,
    changes: serde_json::Value,
) -> Result<String, String> {
    let stored =
        get_app_setting_value(db, "appearance_preferences").map_err(|error| error.to_string())?;
    let mut current = stored
        .and_then(|value| serde_json::from_str::<serde_json::Value>(&value).ok())
        .filter(|value| value.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    for (key, value) in changes.as_object().ok_or("invalid preferences")? {
        match key.as_str() {
            "theme" if matches!(value.as_str(), Some("system" | "light" | "dark")) => {}
            "lowPowerMode" | "fullscreenAutoHide" if value.is_boolean() => {}
            _ => return Err("invalid appearance preference".into()),
        }
        current[key] = value.clone();
    }
    let value = current.to_string();
    set_app_setting_value(db, "appearance_preferences", &value)
        .map_err(|error| error.to_string())?;
    Ok(value)
}

#[tauri::command]
pub(crate) fn set_appearance_preferences(
    changes: serde_json::Value,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    let value = {
        let db = state.db.lock().map_err(|error| error.to_string())?;
        merge_appearance_preferences(&db, changes)?
    };
    update_fullscreen_auto_hide(&app, &state, &value)?;
    broadcast_revision(&app, &state);
    Ok(value)
}

#[tauri::command]
pub(crate) fn set_app_setting(
    key: String,
    value: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|error| error.to_string())?;
    set_app_setting_value(&db, &key, &value).map_err(|error| error.to_string())?;
    drop(db);

    if key == "appearance_preferences" {
        update_fullscreen_auto_hide(&app, &state, &value)?;
    }

    broadcast_revision(&app, &state);
    if key == "app_language" {
        refresh_tray_menu(&app);
        if let Some(window) = app.get_webview_window("settings") {
            let title = match resolved_native_language(&app).as_str() {
                "ja" => "設定とツール",
                "en" => "Settings and tools",
                _ => "设置与工具",
            };
            let _ = window.set_title(title);
        }
    }

    Ok(())
}

#[tauri::command]
pub(crate) fn data_file_path(state: tauri::State<'_, AppState>) -> Result<String, String> {
    Ok(state.db_path.to_string_lossy().to_string())
}

#[tauri::command]
pub(crate) fn open_data_dir(state: tauri::State<'_, AppState>) -> Result<(), String> {
    let Some(dir) = state.db_path.parent() else {
        return Err("data directory not found".into());
    };

    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map_err(|error| error.to_string())?;
    }

    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        Command::new(opener)
            .arg(dir)
            .spawn()
            .map_err(|error| error.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub(crate) fn backup_database(state: tauri::State<'_, AppState>) -> Result<String, String> {
    backup_database_file(&state.db_path, "manual").map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::initialize_database;

    #[test]
    fn appearance_changes_preserve_other_preferences() {
        let db = Connection::open_in_memory().unwrap();
        initialize_database(&db).unwrap();
        merge_appearance_preferences(&db, serde_json::json!({"theme":"light"})).unwrap();
        let value =
            merge_appearance_preferences(&db, serde_json::json!({"lowPowerMode":true})).unwrap();
        let current: serde_json::Value = serde_json::from_str(&value).unwrap();
        assert_eq!(current["theme"], "light");
        assert_eq!(current["lowPowerMode"], true);
        assert!(merge_appearance_preferences(&db, serde_json::json!({"theme":"invalid"})).is_err());
    }
}
