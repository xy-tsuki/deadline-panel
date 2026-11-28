//! 系统集成：长时间运行自动重启、开机启动（注册表）、系统界面语言。

use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};
#[cfg(windows)]
use windows::Win32::Globalization::GetUserDefaultUILanguage;

use crate::commands::system::restart_app;
use crate::db::get_app_setting_value;
use crate::state::AppState;
use crate::window::pointer::get_panel_pointer_state;
#[cfg(windows)]
use crate::autostart;

pub(crate) const LONG_RUNTIME_RESTART_AFTER: Duration = Duration::from_secs(10 * 60 * 60);

pub(crate) const LONG_RUNTIME_RESTART_RETRY: Duration = Duration::from_secs(5 * 60);

#[cfg(windows)]
pub(crate) const AUTOSTART_REG_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[cfg(windows)]
pub(crate) const AUTOSTART_REG_VALUE: &str = "Deadline Panel";

pub(crate) fn start_long_runtime_watchdog(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(LONG_RUNTIME_RESTART_AFTER);
        loop {
            if should_restart_after_long_runtime(&app) {
                restart_app(app.clone());
                return;
            }
            thread::sleep(LONG_RUNTIME_RESTART_RETRY);
        }
    });
}

pub(crate) fn should_restart_after_long_runtime(app: &AppHandle) -> bool {
    let is_expanded = app
        .try_state::<AppState>()
        .and_then(|state| state.panel.lock().ok().map(|panel| panel.expanded))
        .unwrap_or(false);
    if is_expanded {
        return false;
    }

    #[cfg(windows)]
    if let Ok(pointer) = get_panel_pointer_state(app) {
        if pointer.in_window || pointer.left_down || pointer.right_down {
            return false;
        }
    }

    true
}

#[cfg(windows)]
pub(crate) fn normalized_windows_path(path: &std::path::Path) -> Option<String> {
    let text = path.to_str()?.to_string();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        Some(format!(r"\\{}", rest))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        Some(rest.to_string())
    } else {
        Some(text)
    }
}

#[cfg(windows)]
pub(crate) fn autostart_enabled(app: &AppHandle) -> Result<bool, Box<dyn std::error::Error>> {
    let exe_path = current_exe_for_shell()?;
    Ok(autostart::read(AUTOSTART_REG_KEY, &autostart_value_name(app))?
        .is_some_and(|value| autostart::matches_executable(&value, &exe_path)))
}

#[cfg(not(windows))]
pub(crate) fn autostart_enabled(_app: &AppHandle) -> Result<bool, Box<dyn std::error::Error>> {
    Ok(false)
}

#[cfg(windows)]
pub(crate) fn set_autostart_enabled_native(app: &AppHandle, enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    let value = enabled.then(|| current_exe_for_shell().map(|path| format!("\"{path}\""))).transpose()?;
    autostart::write(AUTOSTART_REG_KEY, &autostart_value_name(app), value.as_deref())
}

#[cfg(windows)]
pub(crate) fn autostart_value_name(app: &AppHandle) -> String {
    if app.config().identifier == "local.adhd-deadline-panel" { AUTOSTART_REG_VALUE.into() }
    else { format!("{} ({})", AUTOSTART_REG_VALUE, app.config().identifier) }
}

#[cfg(not(windows))]
pub(crate) fn set_autostart_enabled_native(_app: &AppHandle, _enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

#[cfg(windows)]
pub(crate) fn current_exe_for_shell() -> Result<String, Box<dyn std::error::Error>> {
    normalized_windows_path(&std::env::current_exe()?)
        .ok_or_else(|| "current executable path is not valid UTF-8".into())
}

pub(crate) fn resolved_native_language(app: &AppHandle) -> String {
    let language = app
        .try_state::<AppState>()
        .and_then(|state| {
            state
                .db
                .lock()
                .ok()
                .and_then(|db| get_app_setting_value(&db, "app_language").ok().flatten())
        })
        .unwrap_or_else(|| "system".to_string());

    match language.as_str() {
        "zh" | "ja" | "en" => language,
        _ => system_native_language().to_string(),
    }
}

#[cfg(windows)]
pub(crate) fn system_native_language() -> &'static str {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    let primary_language = lang_id & 0x03ff;
    match primary_language {
        0x04 => "zh",
        0x11 => "ja",
        _ => "en",
    }
}

#[cfg(not(windows))]
pub(crate) fn system_native_language() -> &'static str {
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_ascii_lowercase();
    if locale.starts_with("zh") {
        "zh"
    } else if locale.starts_with("ja") {
        "ja"
    } else {
        "en"
    }
}
