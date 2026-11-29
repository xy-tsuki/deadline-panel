//! 拖动折叠条：同时移动两个窗口，结束后保存位置。

use std::thread;
#[cfg(windows)]
use std::time::Duration;

use tauri::{AppHandle, Manager};
#[cfg(windows)]
use tauri::PhysicalPosition;
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, POINT};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, GetCursorPos, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};

use crate::state::AppState;
use crate::window::commands::emit_panel_visibility;
#[cfg(windows)]
use crate::db::set_app_setting_value;
#[cfg(windows)]
use crate::window::layout::{
    position_expanded_panel, should_expand_panel_down, PANEL_ANCHOR_POSITION_SETTING_KEY,
};

#[tauri::command]
pub(crate) fn start_panel_drag(app: AppHandle) -> Result<(), String> {
    let Some(window) = app.get_webview_window("main") else {
        return Ok(());
    };

    let expanded = {
        let state = app.state::<AppState>();
        let panel = state.panel.lock().map_err(|error| error.to_string())?;
        if panel.dragging {
            return Ok(());
        }
        panel.expanded
    };

    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    let hwnd_value = hwnd.0 as isize;
    let start_position = window.outer_position().map_err(|error| error.to_string())?;
    let linked_panel = if expanded {
        if let Some(panel_window) = app.get_webview_window("panel") {
            let position = panel_window.outer_position().map_err(|error| error.to_string())?;
            Some((panel_window.hwnd().map_err(|error| error.to_string())?.0 as isize,
                position.x - start_position.x, position.y - start_position.y))
        } else { None }
    } else { None };
    let mut start_cursor = POINT::default();
    unsafe { GetCursorPos(&mut start_cursor).map_err(|error| error.to_string())? };

    window
        .set_ignore_cursor_events(false)
        .map_err(|error| error.to_string())?;
    window
        .set_focusable(true)
        .map_err(|error| error.to_string())?;
    {
        let state = app.state::<AppState>();
        state.panel.lock().map_err(|error| error.to_string())?.dragging = true;
    }

    let drag_app = app.clone();
    thread::spawn(move || {
        run_panel_drag_loop(
            drag_app,
            hwnd_value,
            linked_panel,
            start_position.x,
            start_position.y,
            start_cursor.x,
            start_cursor.y,
        );
    });

    emit_panel_visibility(&app)
}

#[tauri::command]
pub(crate) fn finish_panel_drag(_app: AppHandle) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub(crate) fn run_panel_drag_loop(
    app: AppHandle,
    hwnd_value: isize,
    linked_panel: Option<(isize, i32, i32)>,
    start_window_x: i32,
    start_window_y: i32,
    start_cursor_x: i32,
    start_cursor_y: i32,
) {
    let hwnd = HWND(hwnd_value as *mut _);
    let mut final_x = start_window_x;
    let mut final_y = start_window_y;
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;

    loop {
        let left_down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0;
        if !left_down {
            break;
        }

        let mut cursor = POINT::default();
        if unsafe { GetCursorPos(&mut cursor) }.is_ok() {
            let next_x = start_window_x + (cursor.x - start_cursor_x);
            let next_y = start_window_y + (cursor.y - start_cursor_y);
            if next_x != final_x || next_y != final_y {
                final_x = next_x;
                final_y = next_y;
                // Apply both top-level window positions in one native batch.
                // Keep their relative offset and size throughout the gesture.
                let batch = (|| -> windows::core::Result<()> {
                    unsafe {
                        let mut positions = BeginDeferWindowPos(if linked_panel.is_some() { 2 } else { 1 })?;
                        positions = DeferWindowPos(positions, hwnd, None, final_x, final_y, 0, 0, flags)?;
                        if let Some((panel_hwnd, offset_x, offset_y)) = linked_panel {
                            positions = DeferWindowPos(positions, HWND(panel_hwnd as *mut _), None,
                                final_x + offset_x, final_y + offset_y, 0, 0, flags)?;
                        }
                        EndDeferWindowPos(positions)
                    }
                })();
                if batch.is_err() {
                    let _ = unsafe { SetWindowPos(hwnd, None, final_x, final_y, 0, 0, flags) };
                    if let Some((panel_hwnd, offset_x, offset_y)) = linked_panel {
                        let _ = unsafe { SetWindowPos(HWND(panel_hwnd as *mut _), None,
                            final_x + offset_x, final_y + offset_y, 0, 0, flags) };
                    }
                }
            }
        }

        thread::sleep(Duration::from_millis(8));
    }

    let main_app = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = main_app.state::<AppState>();
        if let Ok(db) = state.db.lock() {
            let _ = set_app_setting_value(
                &db,
                PANEL_ANCHOR_POSITION_SETTING_KEY,
                &format!("{},{}", final_x, final_y),
            );
        }

        let next_open_down = if let Some(window) = main_app.get_webview_window("main") {
            should_expand_panel_down(&window, final_y).unwrap_or(false)
        } else {
            false
        };
        let expanded = if let Ok(mut panel) = state.panel.lock() {
            panel.dragging = false;
            panel.open_down = next_open_down;
            panel.expanded && panel.visibility().visible
        } else { false };

        if let Some(window) = main_app.get_webview_window("main") {
            if let Ok(current_position) = window.outer_position() {
                if current_position.x != final_x || current_position.y != final_y {
                    let _ = window.set_position(PhysicalPosition::new(final_x, final_y));
                }
            }
        }

        if let Some(window) = main_app.get_webview_window("main") {
            let _ = window.set_focusable(false);
            let _ = window.set_ignore_cursor_events(false);
            if expanded {
                if let Some(panel_window) = main_app.get_webview_window("panel") {
                    // Refit to the destination work area after release, while
                    // preserving the expanded state and keeping it visible.
                    let _ = position_expanded_panel(&window, &panel_window, final_x, final_y, next_open_down);
                }
            }
        }
        let _ = emit_panel_visibility(&main_app);
    });
}
