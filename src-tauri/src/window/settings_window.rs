//! 设置窗口的创建和窗口按钮操作。

use std::sync::Mutex;

use tauri::{AppHandle, Manager};

pub(crate) static SETTINGS_WINDOW_CREATION: Mutex<()> = Mutex::new(());

#[tauri::command]
pub(crate) async fn open_settings_window(app: AppHandle, title: String) -> Result<(), String> {
    // WebView2 creation waits on the UI thread. A synchronous IPC command runs
    // on that same thread and deadlocks; keep this command on Tauri's runtime.
    let _creation = SETTINGS_WINDOW_CREATION.lock().map_err(|error| error.to_string())?;
    if let Some(window) = app.get_webview_window("settings") {
        window
            .set_title(&title)
            .map_err(|error| error.to_string())?;
        window.show().map_err(|error| error.to_string())?;
        window.unminimize().map_err(|error| error.to_string())?;
        return window.set_focus().map_err(|error| error.to_string());
    }
    let monitor = app.get_webview_window("main")
        .and_then(|window| window.current_monitor().ok().flatten())
        .or(app.primary_monitor().map_err(|error| error.to_string())?);
    let (width, height) = monitor.map(|monitor| {
        let area = monitor.work_area();
        let scale = monitor.scale_factor();
        ((area.size.width as f64 / scale - 24.0).clamp(320.0, 600.0),
         (area.size.height as f64 / scale - 24.0).clamp(320.0, 900.0))
    }).unwrap_or((600.0, 900.0));
    tauri::WebviewWindowBuilder::new(
        &app,
        "settings",
        tauri::WebviewUrl::App("index.html?window=settings".into()),
    )
    .title(title)
    .inner_size(width, height)
    .resizable(false)
    .maximizable(false)
    .decorations(false)
    .shadow(false)
    .transparent(true)
    .center()
    .build()
    .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn settings_window_action(window: tauri::WebviewWindow, action: String) -> Result<(), String> {
    if window.label() != "settings" { return Err("Settings controls belong to the settings window".into()); }
    match action.as_str() {
        "hide" => window.hide(),
        "minimize" => window.minimize(),
        "drag" => window.start_dragging(),
        _ => return Err("Unknown settings window action".into()),
    }.map_err(|error| error.to_string())
}
