//! 面板窗口相关命令：显示 / 隐藏、展开收起、自动隐藏、鼠标穿透、移动和记住位置。

use std::thread;
use std::time::Duration;

use rusqlite::params;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::db::set_app_setting_value;
use crate::panel_state::PanelVisibility;
use crate::state::AppState;
use crate::window::layout::{
    current_panel_anchor, position_expanded_panel, should_expand_panel_down, show_panel_collapsed,
    sync_panel_visibility, PANEL_ANCHOR_POSITION_SETTING_KEY, PANEL_POSITION_SETTING_KEY,
    PanelExpandResult,
};

#[tauri::command]
pub(crate) fn show_panel(app: AppHandle) -> Result<(), String> {
    show_panel_collapsed(&app, true, false)
}

#[tauri::command]
pub(crate) fn get_panel_visibility(state: tauri::State<'_, AppState>) -> Result<PanelVisibility, String> {
    Ok(state.panel.lock().map_err(|error| error.to_string())?.visibility())
}

pub(crate) fn emit_panel_visibility(app: &AppHandle) -> Result<(), String> {
    let visibility = get_panel_visibility(app.state::<AppState>())?;
    app.emit("deadline-panel-visibility", visibility).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn panel_expand_direction(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<PanelExpandResult, String> {
    let Some(strip_window) = app.get_webview_window("main") else {
        return Ok(PanelExpandResult { direction: "up", expanded: false });
    };
    let (open_down, expanded) = {
        let panel = state.panel.lock().map_err(|error| error.to_string())?;
        (panel.open_down, panel.expanded)
    };
    let anchor = current_panel_anchor(&strip_window, open_down, expanded)
        .map_err(|error| error.to_string())?;
    let should_open_down =
        should_expand_panel_down(&strip_window, anchor.1).map_err(|error| error.to_string())?;
    Ok(PanelExpandResult {
        direction: if should_open_down { "down" } else { "up" },
        expanded,
    })
}

#[tauri::command]
pub(crate) fn set_panel_expanded(
    expanded: bool,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<PanelExpandResult, String> {
    let Some(strip_window) = app.get_webview_window("main") else {
        return Ok(PanelExpandResult { direction: "up", expanded: false });
    };
    let Some(panel_window) = app.get_webview_window("panel") else {
        return Ok(PanelExpandResult { direction: "up", expanded: false });
    };

    let (previous_open_down, was_expanded, expanded) = {
        let mut panel = state.panel.lock().map_err(|error| error.to_string())?;
        let previous_open_down = panel.open_down;
        let was_expanded = panel.expanded;
        // Hover/leave callbacks must not change expansion during a drag.
        // Explicit hide operations use their own visibility commands.
        if panel.dragging {
            return Ok(PanelExpandResult {
                direction: if panel.open_down { "down" } else { "up" },
                expanded: panel.expanded,
            });
        }
        panel.expanded = expanded && panel.visibility().visible;
        (previous_open_down, was_expanded, panel.expanded)
    };

    let anchor = current_panel_anchor(&strip_window, previous_open_down, was_expanded)
        .map_err(|error| error.to_string())?;
    let open_down =
        should_expand_panel_down(&strip_window, anchor.1).map_err(|error| error.to_string())?;

    strip_window
        .set_focusable(false)
        .map_err(|error| error.to_string())?;
    strip_window
        .set_ignore_cursor_events(false)
        .map_err(|error| error.to_string())?;

    if expanded {
        panel_window
            .set_skip_taskbar(true)
            .map_err(|error| error.to_string())?;
        panel_window
            .set_shadow(false)
            .map_err(|error| error.to_string())?;
        position_expanded_panel(&strip_window, &panel_window, anchor.0, anchor.1, open_down)
            .map_err(|error| error.to_string())?;
        panel_window
            .set_focusable(true)
            .map_err(|error| error.to_string())?;
        panel_window
            .set_ignore_cursor_events(false)
            .map_err(|error| error.to_string())?;
        panel_window.show().map_err(|error| error.to_string())?;
    } else {
        panel_window.hide().map_err(|error| error.to_string())?;
        panel_window
            .set_focusable(false)
            .map_err(|error| error.to_string())?;
    }

    {
        let mut panel = state.panel.lock().map_err(|error| error.to_string())?;
        panel.open_down = open_down;
    }

    emit_panel_visibility(&app)?;
    Ok(PanelExpandResult {
        direction: if open_down { "down" } else { "up" },
        expanded,
    })
}

#[tauri::command]
pub(crate) fn hide_panel_temporarily(app: AppHandle, state: tauri::State<'_, AppState>) -> Result<(), String> {
    {
        let mut panel = state.panel.lock().map_err(|error| error.to_string())?;
        panel.hide_manually();
    }
    sync_panel_visibility(&app)
}

#[tauri::command]
pub(crate) fn hide_panel_for_minutes(minutes: u64, app: AppHandle) -> Result<(), String> {
    hide_panel_for_duration(minutes, &app)
}

pub(crate) fn hide_panel_for_duration(minutes: u64, app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let hide_token = {
        let mut panel = state.panel.lock().map_err(|error| error.to_string())?;
        panel.hide_manually()
    };
    sync_panel_visibility(app)?;

    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(minutes.saturating_mul(60)));
        let handle = app.clone();
        // Window operations belong to the UI thread. Never wait for that thread
        // while holding the DB/state mutex from this timer thread.
        let _ = app.run_on_main_thread(move || {
            let state = handle.state::<AppState>();
            let expired = state.panel.lock().map(|mut panel| panel.expire_hide(hide_token)).unwrap_or(false);
            if expired { report_panel_result(&handle, sync_panel_visibility(&handle)); }
        });
    });

    Ok(())
}

#[tauri::command]
pub(crate) fn set_panel_auto_hidden(
    hidden: bool,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let changed = {
        let mut panel = state.panel.lock().map_err(|error| error.to_string())?;
        panel.observe_fullscreen(hidden)
    };
    if changed { sync_panel_visibility(&app)?; }
    Ok(())
}

pub(crate) fn report_panel_result(app: &AppHandle, result: Result<(), String>) {
    if let Err(error) = result {
        eprintln!("Panel recovery failed: {error}");
        let _ = app.emit("deadline-panel-error", error);
    }
}

#[tauri::command]
pub(crate) fn set_panel_accepts_input(accepts_input: bool, app: AppHandle) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };

    window
        .set_ignore_cursor_events(false)
        .map_err(|error| error.to_string())?;
    if accepts_input {
        window
            .set_focusable(false)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn move_panel_window(x: i32, y: i32, app: AppHandle) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };

    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn remember_panel_position(app: AppHandle) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let state = app.state::<AppState>();
    let (open_down, expanded) = {
        let panel = state.panel.lock().map_err(|error| error.to_string())?;
        (panel.open_down, panel.expanded)
    };
    let (anchor_x, anchor_y) =
        current_panel_anchor(&window, open_down, expanded).map_err(|error| error.to_string())?;
    let db = state.db.lock().map_err(|error| error.to_string())?;
    set_app_setting_value(
        &db,
        PANEL_ANCHOR_POSITION_SETTING_KEY,
        &format!("{},{}", anchor_x, anchor_y),
    )
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn reset_panel_position(app: AppHandle) -> Result<(), String> {
    {
        let state = app.state::<AppState>();
        let db = state.db.lock().map_err(|error| error.to_string())?;
        db.execute(
            "DELETE FROM app_settings WHERE key IN (?1, ?2)",
            params![
                PANEL_POSITION_SETTING_KEY,
                PANEL_ANCHOR_POSITION_SETTING_KEY
            ],
        )
        .map_err(|error| error.to_string())?;
    }
    show_panel_collapsed(&app, true, true)
}
