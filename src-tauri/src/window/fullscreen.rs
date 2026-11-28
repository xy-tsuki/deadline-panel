//! 前台全屏检测和全屏时自动隐藏。

use std::thread;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Manager};
#[cfg(windows)]
use windows::Win32::Foundation::{HWND, RECT};
#[cfg(windows)]
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONEAREST, MonitorFromWindow,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, IsIconic, IsWindowVisible,
};

use crate::state::AppState;
use crate::window::commands::{report_panel_result, set_panel_auto_hidden};
#[cfg(windows)]
use crate::window::win32::{
    foreground_window_is_owned_by_explorer, is_windows_shell_window,
    window_belongs_to_current_process, window_is_desktop_assistant,
};

pub(crate) fn fullscreen_auto_hide_enabled(value: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(value).ok()
        .and_then(|value| value.get("fullscreenAutoHide").and_then(|value| value.as_bool()))
        .unwrap_or(true)
}

pub(crate) fn update_fullscreen_auto_hide(app: &AppHandle, state: &AppState, value: &str) -> Result<(), String> {
    let enabled = fullscreen_auto_hide_enabled(value);
    state.fullscreen_auto_hide.store(enabled, Ordering::Relaxed);
    if !enabled { set_panel_auto_hidden(false, app.clone(), app.state::<AppState>())?; }
    Ok(())
}

pub(crate) fn start_fullscreen_watcher(app: AppHandle) {
    thread::spawn(move || {
        let mut previous = None;
        loop {
            let enabled = app.state::<AppState>().fullscreen_auto_hide.load(Ordering::Relaxed);
            // No foreground-window probes when the preference is disabled.
            let hidden = enabled && foreground_window_is_fullscreen(&app).unwrap_or(false);
            if previous != Some((enabled, hidden)) {
                previous = Some((enabled, hidden));
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let state = handle.state::<AppState>();
                    let enabled_now = state.fullscreen_auto_hide.load(Ordering::Relaxed);
                    report_panel_result(&handle, set_panel_auto_hidden(hidden && enabled_now, handle.clone(), state));
                });
            }
            thread::sleep(Duration::from_millis(1200));
        }
    });
}

#[tauri::command]
pub(crate) fn is_foreground_window_fullscreen(app: AppHandle) -> Result<bool, String> {
    foreground_window_is_fullscreen(&app).map_err(|error| error.to_string())
}

#[cfg(windows)]
pub(crate) fn foreground_window_is_fullscreen(_app: &AppHandle) -> Result<bool, Box<dyn std::error::Error>> {
    let foreground: HWND = unsafe { GetForegroundWindow() };
    if foreground.0.is_null() {
        return Ok(false);
    }

    if unsafe { !IsWindowVisible(foreground).as_bool() || IsIconic(foreground).as_bool() } {
        return Ok(false);
    }

    if is_windows_shell_window(foreground) {
        return Ok(false);
    }

    if window_belongs_to_current_process(foreground) { return Ok(false); }

    if foreground_window_is_owned_by_explorer(foreground) {
        return Ok(false);
    }

    if window_is_desktop_assistant(foreground) {
        return Ok(false);
    }

    let monitor = unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONEAREST) };
    if monitor.0.is_null() {
        return Ok(false);
    }

    let mut monitor_info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { !GetMonitorInfoW(monitor, &mut monitor_info).as_bool() } {
        return Ok(false);
    }

    let mut window_rect = RECT::default();
    unsafe { GetWindowRect(foreground, &mut window_rect)? };

    let monitor_rect = monitor_info.rcMonitor;
    const TOLERANCE: i32 = 2;
    Ok(window_rect.left <= monitor_rect.left + TOLERANCE
        && window_rect.top <= monitor_rect.top + TOLERANCE
        && window_rect.right >= monitor_rect.right - TOLERANCE
        && window_rect.bottom >= monitor_rect.bottom - TOLERANCE)
}

#[cfg(not(windows))]
pub(crate) fn foreground_window_is_fullscreen(_app: &AppHandle) -> Result<bool, Box<dyn std::error::Error>> {
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_preference_defaults_and_explicit_disable() {
        assert!(fullscreen_auto_hide_enabled("{}"));
        assert!(fullscreen_auto_hide_enabled("invalid"));
        assert!(!fullscreen_auto_hide_enabled(r#"{"fullscreenAutoHide":false}"#));
        assert!(fullscreen_auto_hide_enabled(r#"{"fullscreenAutoHide":true}"#));
    }
}
