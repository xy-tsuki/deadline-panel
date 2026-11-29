//! 系统相关命令：系统语言、退出 / 重启、开机启动开关。

use tauri::AppHandle;

use crate::system::{autostart_enabled, set_autostart_enabled_native, system_native_language};

#[tauri::command]
pub(crate) fn system_language() -> String {
    system_native_language().to_string()
}

#[tauri::command]
pub(crate) fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub(crate) fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    autostart_enabled(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    set_autostart_enabled_native(&app, enabled).map_err(|error| error.to_string())?;
    autostart_enabled(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn restart_app(app: AppHandle) {
    // Deliver RunEvent::Exit so the single-instance mutex/window is released
    // before Tauri starts the replacement process.
    app.request_restart();
}
