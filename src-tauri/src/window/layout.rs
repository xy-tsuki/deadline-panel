//! 窗口尺寸常量和定位：贴右下角、记住位置、展开方向、显示折叠条、同步可见性。

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, Size};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

use crate::db::get_app_setting_value;
use crate::state::AppState;
use crate::window::commands::emit_panel_visibility;

pub(crate) const PANEL_WIDTH: f64 = 372.0;

pub(crate) const PANEL_EXPANDED_HEIGHT: f64 = 600.0;

pub(crate) const PANEL_MIN_HEIGHT: f64 = 180.0;

pub(crate) const PANEL_COLLAPSED_HEIGHT: f64 = 44.0;

pub(crate) const PANEL_GAP: f64 = 10.0;

pub(crate) const PANEL_MARGIN: i32 = 18;

pub(crate) const PANEL_POSITION_SETTING_KEY: &str = "panel_position";

pub(crate) const PANEL_ANCHOR_POSITION_SETTING_KEY: &str = "panel_anchor_position_v2";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PanelExpandResult {
    pub(crate) direction: &'static str,
    pub(crate) expanded: bool,
}

pub(crate) fn position_main_window(
    app: &mut tauri::App,
    db: &Connection,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(strip_window) = app.get_webview_window("main") else {
        return Ok(());
    };

    strip_window.set_shadow(false)?;
    strip_window.set_skip_taskbar(true)?;
    let anchor = get_saved_panel_anchor_position(db, collapsed_strip_offset(&strip_window)?)?;
    let _ = set_strip_bounds_from_saved_or_bottom_right(&strip_window, anchor)?;
    strip_window.set_focusable(false)?;
    strip_window.set_ignore_cursor_events(false)?;

    if let Some(panel_window) = app.get_webview_window("panel") {
        panel_window.set_shadow(false)?;
        panel_window.set_skip_taskbar(true)?;
        panel_window.set_focusable(false)?;
        panel_window.set_ignore_cursor_events(false)?;
        let _ = panel_window.hide();
    }
    Ok(())
}

pub(crate) fn show_panel_collapsed(
    app: &AppHandle,
    clear_hidden: bool,
    reset_position: bool,
) -> Result<(), String> {
    if clear_hidden {
        let state = app.state::<AppState>();
        let mut panel = state.panel.lock().map_err(|error| error.to_string())?;
        panel.show();
    }

    let Some(strip_window) = app.get_webview_window("main") else {
        return Ok(());
    };
    if let Some(panel_window) = app.get_webview_window("panel") {
        let _ = panel_window.hide();
        let _ = panel_window.set_focusable(false);
    }

    strip_window
        .set_skip_taskbar(true)
        .map_err(|error| error.to_string())?;
    strip_window
        .set_shadow(false)
        .map_err(|error| error.to_string())?;
    // Restore the normal rectangle before applying saved/clamped coordinates.
    // SetPosition while iconic moves the minimized icon, not that rectangle.
    strip_window.unminimize().map_err(|error| error.to_string())?;
    if reset_position {
        set_window_bounds_bottom_right(&strip_window, PANEL_WIDTH, PANEL_COLLAPSED_HEIGHT)
            .map_err(|error| error.to_string())?;
        let state = app.state::<AppState>();
        {
            if let Ok(mut panel) = state.panel.lock() {
                panel.open_down = false;
            }
        };
    } else {
        let open_down = restore_strip_bounds(app, &strip_window)?;
        let state = app.state::<AppState>();
        {
            if let Ok(mut panel) = state.panel.lock() {
                panel.open_down = open_down;
            }
        };
    }
    strip_window
        .set_focusable(false)
        .map_err(|error| error.to_string())?;
    strip_window
        .set_ignore_cursor_events(false)
        .map_err(|error| error.to_string())?;
    strip_window.set_always_on_top(true).map_err(|error| error.to_string())?;
    strip_window.show().map_err(|error| error.to_string())?;
    emit_panel_visibility(app)?;
    Ok(())
}

pub(crate) fn sync_panel_visibility(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let (should_show, expanded) = {
        let panel = state.panel.lock().map_err(|error| error.to_string())?;
        (!panel.manual_hidden && !panel.auto_hidden, panel.expanded)
    };

    let Some(strip_window) = app.get_webview_window("main") else {
        return Ok(());
    };
    let panel_window = app.get_webview_window("panel");

    if should_show {
        strip_window
            .set_skip_taskbar(true)
            .map_err(|error| error.to_string())?;
        strip_window
            .set_shadow(false)
            .map_err(|error| error.to_string())?;
        strip_window.unminimize().map_err(|error| error.to_string())?;
        let open_down = restore_strip_bounds(app, &strip_window)?;
        if let Ok(mut panel) = state.panel.lock() {
            panel.open_down = open_down;
        }
        strip_window
            .set_focusable(false)
            .map_err(|error| error.to_string())?;
        strip_window
            .set_ignore_cursor_events(false)
            .map_err(|error| error.to_string())?;
        strip_window.set_always_on_top(true).map_err(|error| error.to_string())?;
        strip_window.show().map_err(|error| error.to_string())?;
        if let Some(panel_window) = panel_window {
            if expanded {
                let anchor = current_panel_anchor(&strip_window, open_down, expanded)
                    .map_err(|error| error.to_string())?;
                position_expanded_panel(
                    &strip_window,
                    &panel_window,
                    anchor.0,
                    anchor.1,
                    open_down,
                )
                .map_err(|error| error.to_string())?;
                panel_window.show().map_err(|error| error.to_string())?;
                panel_window
                    .set_focusable(true)
                    .map_err(|error| error.to_string())?;
            } else {
                panel_window.hide().map_err(|error| error.to_string())?;
                panel_window
                    .set_focusable(false)
                    .map_err(|error| error.to_string())?;
            }
        }
    } else {
        strip_window.hide().map_err(|error| error.to_string())?;
        if let Some(panel_window) = panel_window {
            panel_window.hide().map_err(|error| error.to_string())?;
        }
    }

    emit_panel_visibility(app)
}

pub(crate) fn set_window_bounds_bottom_right(
    window: &tauri::WebviewWindow,
    logical_width: f64,
    logical_height: f64,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(monitor) = window.current_monitor()? else {
        return Ok(());
    };

    let work_area = monitor.work_area();
    let work_position = work_area.position;
    let work_size = work_area.size;
    let scale = monitor.scale_factor();
    let width = (logical_width * scale).round() as i32;
    let height = (logical_height * scale).round() as i32;
    let margin = (PANEL_MARGIN as f64 * scale).round() as i32;
    let x = work_position.x + work_size.width as i32 - width - margin;
    let y = work_position.y + work_size.height as i32 - height - margin;

    window.set_size(Size::Logical(LogicalSize {
        width: logical_width,
        height: logical_height,
    }))?;
    window.set_position(PhysicalPosition::new(x, y))?;
    Ok(())
}

pub(crate) fn set_strip_bounds_from_saved_or_bottom_right(
    window: &tauri::WebviewWindow,
    anchor: Option<(i32, i32)>,
) -> Result<bool, Box<dyn std::error::Error>> {
    if let Some((anchor_x, anchor_y)) = anchor {
        let monitors = window.available_monitors()?;
        // Saved coordinates can belong to a disconnected display. Only reuse
        // them on a current work area, keeping the complete strip on screen.
        if let Some(monitor) = monitors.iter().find(|monitor| {
            let area = monitor.work_area();
            anchor_x >= area.position.x && anchor_y >= area.position.y
                && i64::from(anchor_x) < i64::from(area.position.x) + i64::from(area.size.width)
                && i64::from(anchor_y) < i64::from(area.position.y) + i64::from(area.size.height)
        }) {
            let area = monitor.work_area();
            let (anchor_x, anchor_y) = clamp_strip_anchor(
                (anchor_x, anchor_y), (area.position.x, area.position.y),
                (area.size.width, area.size.height), monitor.scale_factor());
            window.set_size(Size::Logical(LogicalSize {
                width: PANEL_WIDTH,
                height: PANEL_COLLAPSED_HEIGHT,
            }))?;
            window.set_position(PhysicalPosition::new(anchor_x, anchor_y))?;
            return should_expand_panel_down(window, anchor_y);
        }
    }

    set_window_bounds_bottom_right(window, PANEL_WIDTH, PANEL_COLLAPSED_HEIGHT)?;
    Ok(false)
}

pub(crate) fn get_saved_panel_anchor_position(
    db: &Connection,
    legacy_offset: i32,
) -> Result<Option<(i32, i32)>, Box<dyn std::error::Error>> {
    if let Some(anchor) = get_saved_position_value(db, PANEL_ANCHOR_POSITION_SETTING_KEY)? {
        return Ok(Some(anchor));
    }

    let Some((x, y)) = get_saved_position_value(db, PANEL_POSITION_SETTING_KEY)? else {
        return Ok(None);
    };
    Ok(Some((x, y.saturating_add(legacy_offset))))
}

pub(crate) fn restore_strip_bounds(app: &AppHandle, window: &tauri::WebviewWindow) -> Result<bool, String> {
    let legacy_offset = collapsed_strip_offset(window).map_err(|error| error.to_string())?;
    let anchor = {
        let state = app.state::<AppState>();
        let db = state.db.lock().map_err(|error| error.to_string())?;
        get_saved_panel_anchor_position(&db, legacy_offset).map_err(|error| error.to_string())?
    };
    // Release the database before any operation that dispatches to the UI.
    set_strip_bounds_from_saved_or_bottom_right(window, anchor).map_err(|error| error.to_string())
}

pub(crate) fn clamp_strip_anchor(anchor: (i32, i32), origin: (i32, i32), size: (u32, u32), scale: f64) -> (i32, i32) {
    let width = (PANEL_WIDTH * scale).round() as i64;
    let height = (PANEL_COLLAPSED_HEIGHT * scale).round() as i64;
    let max_x = (i64::from(origin.0) + i64::from(size.0) - width).max(i64::from(origin.0));
    let max_y = (i64::from(origin.1) + i64::from(size.1) - height).max(i64::from(origin.1));
    (i64::from(anchor.0).clamp(i64::from(origin.0), max_x) as i32,
     i64::from(anchor.1).clamp(i64::from(origin.1), max_y) as i32)
}

pub(crate) fn get_saved_position_value(
    db: &Connection,
    key: &str,
) -> Result<Option<(i32, i32)>, Box<dyn std::error::Error>> {
    let Some(value) = get_app_setting_value(db, key)? else {
        return Ok(None);
    };
    let Some((x_text, y_text)) = value.split_once(',') else {
        return Ok(None);
    };
    let Ok(x) = x_text.parse::<i32>() else {
        return Ok(None);
    };
    let Ok(y) = y_text.parse::<i32>() else {
        return Ok(None);
    };
    Ok(Some((x, y)))
}

pub(crate) fn collapsed_strip_offset(
    window: &tauri::WebviewWindow,
) -> Result<i32, Box<dyn std::error::Error>> {
    let scale = window.scale_factor()?;
    Ok(((PANEL_EXPANDED_HEIGHT - PANEL_COLLAPSED_HEIGHT) * scale).round() as i32)
}

pub(crate) fn collapsed_strip_height(
    window: &tauri::WebviewWindow,
) -> Result<i32, Box<dyn std::error::Error>> {
    let scale = window.scale_factor()?;
    Ok((PANEL_COLLAPSED_HEIGHT * scale).round() as i32)
}

pub(crate) fn expanded_panel_height(window: &tauri::WebviewWindow) -> Result<i32, Box<dyn std::error::Error>> {
    let scale = window.scale_factor()?;
    Ok((PANEL_EXPANDED_HEIGHT * scale).round() as i32)
}

pub(crate) fn min_panel_height(window: &tauri::WebviewWindow) -> Result<i32, Box<dyn std::error::Error>> {
    let scale = window.scale_factor()?;
    Ok((PANEL_MIN_HEIGHT * scale).round() as i32)
}

pub(crate) fn panel_gap(window: &tauri::WebviewWindow) -> Result<i32, Box<dyn std::error::Error>> {
    let scale = window.scale_factor()?;
    Ok((PANEL_GAP * scale).round() as i32)
}

pub(crate) fn current_panel_anchor(
    window: &tauri::WebviewWindow,
    _open_down: bool,
    _expanded: bool,
) -> Result<(i32, i32), Box<dyn std::error::Error>> {
    let position = window.outer_position()?;
    Ok((position.x, position.y))
}

pub(crate) fn position_expanded_panel(
    strip_window: &tauri::WebviewWindow,
    panel_window: &tauri::WebviewWindow,
    anchor_x: i32,
    anchor_y: i32,
    open_down: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(monitor) = strip_window.current_monitor()? else {
        return Ok(());
    };
    let scale = strip_window.scale_factor()?;
    let width = (PANEL_WIDTH * scale).round() as i32;
    let max_height = expanded_panel_height(strip_window)?;
    let min_height = min_panel_height(strip_window)?;
    let collapsed_height = collapsed_strip_height(strip_window)?;
    let gap = panel_gap(strip_window)?;
    let margin = (PANEL_MARGIN as f64 * scale).round() as i32;
    let work_area = monitor.work_area();
    let work_top = work_area.position.y + margin;
    let work_bottom = work_area.position.y + work_area.size.height as i32 - margin;
    let strip_top = anchor_y;
    let strip_bottom = anchor_y + collapsed_height;
    let down_y = strip_bottom + gap;
    let up_bottom = strip_top - gap;
    let available_down = (work_bottom - down_y).max(0);
    let available_up = (up_bottom - work_top).max(0);
    let available_height = if open_down {
        available_down
    } else {
        available_up
    };
    let height = max_height.min(available_height.max(min_height));
    let y = if open_down {
        down_y
    } else {
        up_bottom - height
    };

    #[cfg(windows)]
    {
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let hwnd = panel_window.hwnd()?;
        unsafe { SetWindowPos(hwnd, None, anchor_x, y, width, height, flags)? };
        return Ok(());
    }

    #[cfg(not(windows))]
    {
        panel_window.set_size(Size::Logical(LogicalSize {
            width: PANEL_WIDTH,
            height: height as f64 / scale,
        }))?;
        panel_window.set_position(PhysicalPosition::new(anchor_x, y))?;
        Ok(())
    }
}

pub(crate) fn should_expand_panel_down(
    window: &tauri::WebviewWindow,
    anchor_y: i32,
) -> Result<bool, Box<dyn std::error::Error>> {
    let Some(monitor) = window.current_monitor()? else {
        return Ok(false);
    };

    let work_area = monitor.work_area();
    let work_top = work_area.position.y;
    let work_bottom = work_area.position.y + work_area.size.height as i32;
    let scale = monitor.scale_factor();
    let margin = (PANEL_MARGIN as f64 * scale).round() as i32;
    let panel_height = expanded_panel_height(window)?;
    let collapsed_height = collapsed_strip_height(window)?;
    let gap = panel_gap(window)?;
    let required_above = panel_height + gap + margin;
    let required_below = panel_height + gap + margin;
    let available_above = anchor_y - work_top;
    let available_below = work_bottom - (anchor_y + collapsed_height);

    if available_above >= required_above {
        return Ok(false);
    }
    if available_below >= required_below {
        return Ok(true);
    }
    Ok(available_below > available_above)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_anchor_stays_inside_current_work_area() {
        assert_eq!(clamp_strip_anchor((1900, 1030), (0, 0), (1920, 1040), 1.5), (1362, 974));
        assert_eq!(clamp_strip_anchor((-5, -5), (0, 0), (1920, 1040), 1.0), (0, 0));
        assert_eq!(clamp_strip_anchor((-20, 999), (-1920, 0), (1920, 1080), 1.0), (-372, 999));
        assert_eq!(clamp_strip_anchor((100, 100), (0, 0), (200, 30), 1.0), (0, 0));
    }
}
