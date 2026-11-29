//! 全局鼠标位置：是否在触发区、是否在窗口内（决定悬停展开 / 收起）。

use serde::Serialize;
use tauri::{AppHandle, Manager};
#[cfg(windows)]
use windows::Win32::Foundation::POINT;
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[cfg(windows)]
use crate::state::AppState;
#[cfg(windows)]
use crate::window::win32::{cursor_is_occluded_above_panel, foreground_shell_overlay_covers_cursor};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PanelPointerState {
    pub(crate) in_trigger: bool,
    pub(crate) in_window: bool,
    pub(crate) expand_direction: &'static str,
    pub(crate) left_down: bool,
    pub(crate) right_down: bool,
    pub(crate) cursor_x: i32,
    pub(crate) cursor_y: i32,
    pub(crate) window_x: i32,
    pub(crate) window_y: i32,
}

#[tauri::command]
pub(crate) fn cursor_in_panel_trigger(app: AppHandle) -> Result<bool, String> {
    cursor_is_in_panel_trigger(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn panel_pointer_state(app: AppHandle) -> Result<PanelPointerState, String> {
    get_panel_pointer_state(&app).map_err(|error| error.to_string())
}

#[cfg(windows)]
pub(crate) fn cursor_is_in_panel_trigger(app: &AppHandle) -> Result<bool, Box<dyn std::error::Error>> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(false);
    };

    let position = window.outer_position()?;
    let size = window.outer_size()?;
    let panel_hwnd = window.hwnd()?;
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor)? };

    let left = position.x;
    let right = position.x + size.width as i32;
    let bottom = position.y + size.height as i32;
    let top = position.y;

    let raw_in_trigger =
        cursor.x >= left && cursor.x <= right && cursor.y >= top && cursor.y <= bottom;
    Ok(raw_in_trigger
        && !cursor_is_occluded_above_panel(panel_hwnd, cursor)
        && !foreground_shell_overlay_covers_cursor(cursor))
}

#[cfg(not(windows))]
pub(crate) fn cursor_is_in_panel_trigger(_app: &AppHandle) -> Result<bool, Box<dyn std::error::Error>> {
    Ok(false)
}

#[cfg(windows)]
pub(crate) fn get_panel_pointer_state(
    app: &AppHandle,
) -> Result<PanelPointerState, Box<dyn std::error::Error>> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(PanelPointerState {
            in_trigger: false,
            in_window: false,
            expand_direction: "up",
            left_down: false,
            right_down: false,
            cursor_x: 0,
            cursor_y: 0,
            window_x: 0,
            window_y: 0,
        });
    };

    let open_down = app
        .try_state::<AppState>()
        .and_then(|state| state.panel.lock().ok().map(|panel| panel.open_down))
        .unwrap_or(false);
    let panel_hwnd = window.hwnd()?;
    let position = window.outer_position()?;
    let size = window.outer_size()?;
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor)? };

    let left = position.x;
    let right = position.x + size.width as i32;
    let bottom = position.y + size.height as i32;
    let window_top = position.y;
    let in_strip =
        cursor.x >= left && cursor.x <= right && cursor.y >= window_top && cursor.y <= bottom;
    let in_panel = app
        .get_webview_window("panel")
        .and_then(|panel_window| cursor_in_window_rect(&panel_window, cursor).ok())
        .unwrap_or(false);
    let in_window = in_strip || in_panel;
    let raw_in_trigger =
        cursor.x >= left && cursor.x <= right && cursor.y >= window_top && cursor.y <= bottom;
    let in_trigger = raw_in_trigger
        && !cursor_is_occluded_above_panel(panel_hwnd, cursor)
        && !foreground_shell_overlay_covers_cursor(cursor);
    let left_down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
    let right_down = unsafe { GetAsyncKeyState(VK_RBUTTON.0 as i32) } < 0;

    Ok(PanelPointerState {
        in_trigger,
        in_window,
        expand_direction: if open_down { "down" } else { "up" },
        left_down,
        right_down,
        cursor_x: cursor.x,
        cursor_y: cursor.y,
        window_x: position.x,
        window_y: position.y,
    })
}

#[cfg(windows)]
pub(crate) fn cursor_in_window_rect(
    window: &tauri::WebviewWindow,
    cursor: POINT,
) -> Result<bool, Box<dyn std::error::Error>> {
    let position = window.outer_position()?;
    let size = window.outer_size()?;
    Ok(cursor.x >= position.x
        && cursor.x <= position.x + size.width as i32
        && cursor.y >= position.y
        && cursor.y <= position.y + size.height as i32)
}

#[cfg(not(windows))]
pub(crate) fn get_panel_pointer_state(
    _app: &AppHandle,
) -> Result<PanelPointerState, Box<dyn std::error::Error>> {
    Ok(PanelPointerState {
        in_trigger: false,
        in_window: false,
        expand_direction: "up",
        left_down: false,
        right_down: false,
        cursor_x: 0,
        cursor_y: 0,
        window_x: 0,
        window_y: 0,
    })
}
