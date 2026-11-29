//! 托盘图标和右键菜单（中 / 日 / 英菜单文案）。

use tauri::{AppHandle, Manager};
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::commands::system::restart_app;
use crate::state::AppState;
use crate::system::resolved_native_language;
use crate::window::commands::{
    hide_panel_for_duration, hide_panel_temporarily, report_panel_result, reset_panel_position,
};
use crate::window::layout::show_panel_collapsed;

pub(crate) struct NativeMenuLabels {
    pub(crate) show_panel: &'static str,
    pub(crate) pause_panel: &'static str,
    pub(crate) hide_15: &'static str,
    pub(crate) hide_30: &'static str,
    pub(crate) hide_60: &'static str,
    pub(crate) reposition: &'static str,
    pub(crate) quit: &'static str,
}

#[tauri::command]
pub(crate) fn show_panel_context_menu(app: AppHandle) -> Result<(), String> {
    let expanded = app
        .try_state::<AppState>()
        .and_then(|state| state.panel.lock().ok().map(|panel| panel.expanded))
        .unwrap_or(false);
    let window = if expanded {
        app.get_webview_window("panel")
            .or_else(|| app.get_webview_window("main"))
    } else {
        app.get_webview_window("main")
    };
    let Some(window) = window else {
        return Ok(());
    };
    let menu = build_panel_menu(&app).map_err(|error| error.to_string())?;
    window.popup_menu(&menu).map_err(|error| error.to_string())
}

pub(crate) fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let menu = build_panel_menu(app.handle())?;
    let icon = app
        .default_window_icon()
        .cloned()
        .unwrap_or_else(|| Image::new(&[], 0, 0));

    TrayIconBuilder::with_id("main-tray")
        .tooltip("Deadline Panel")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        // Menu events already use Builder::on_menu_event. A second global
        // handler here executes each action twice, including restart.
        .on_tray_icon_event(|tray, event| {
            if matches!(event, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }) {
                let app = tray.app_handle();
                report_panel_result(app, show_panel_collapsed(app, true, false));
            }
        })
        .build(app)?;

    Ok(())
}

pub(crate) fn refresh_tray_menu(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    if let Ok(menu) = build_panel_menu(app) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub(crate) fn build_panel_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let labels = native_menu_labels(app);
    let show = MenuItemBuilder::with_id("show_panel", labels.show_panel).build(app)?;
    let pause = MenuItemBuilder::with_id("pause_panel", labels.pause_panel).build(app)?;
    let hide_15 = MenuItemBuilder::with_id("hide_15", labels.hide_15).build(app)?;
    let hide_30 = MenuItemBuilder::with_id("hide_30", labels.hide_30).build(app)?;
    let hide_60 = MenuItemBuilder::with_id("hide_60", labels.hide_60).build(app)?;
    let reposition = MenuItemBuilder::with_id("reposition_panel", labels.reposition).build(app)?;
    let restart = MenuItemBuilder::with_id("restart", native_restart_label(app)).build(app)?;
    let quit = MenuItemBuilder::with_id("quit", labels.quit).build(app)?;
    MenuBuilder::new(app)
        .item(&show)
        .item(&pause)
        .item(&hide_15)
        .item(&hide_30)
        .item(&hide_60)
        .item(&reposition)
        .separator()
        .item(&restart)
        .item(&quit)
        .build()
}

pub(crate) fn handle_panel_menu_event(app: &AppHandle, id: &str) {
    match id {
        "show_panel" => {
            report_panel_result(app, show_panel_collapsed(app, true, false));
        }
        "hide_15" => {
            report_panel_result(app, hide_panel_for_duration(15, app));
        }
        "hide_30" => {
            report_panel_result(app, hide_panel_for_duration(30, app));
        }
        "hide_60" => {
            report_panel_result(app, hide_panel_for_duration(60, app));
        }
        "pause_panel" => {
            report_panel_result(app, hide_panel_temporarily(app.clone(), app.state::<AppState>()));
        }
        "reposition_panel" => {
            report_panel_result(app, reset_panel_position(app.clone()));
        }
        "restart" => restart_app(app.clone()),
        "quit" => app.exit(0),
        _ => {}
    }
}

pub(crate) fn native_menu_labels(app: &AppHandle) -> NativeMenuLabels {
    let language = resolved_native_language(app);

    match language.as_str() {
        "ja" => NativeMenuLabels {
            show_panel: "パネルを表示",
            pause_panel: "一時的に隠す",
            hide_15: "15分隠す",
            hide_30: "30分隠す",
            hide_60: "60分隠す",
            reposition: "右下に戻す",
            quit: "終了",
        },
        "en" => NativeMenuLabels {
            show_panel: "Show panel",
            pause_panel: "Hide temporarily",
            hide_15: "Hide 15 min",
            hide_30: "Hide 30 min",
            hide_60: "Hide 60 min",
            reposition: "Reset to lower-right",
            quit: "Quit",
        },
        _ => NativeMenuLabels {
            show_panel: "显示面板",
            pause_panel: "暂时隐藏",
            hide_15: "隐藏 15 分钟",
            hide_30: "隐藏 30 分钟",
            hide_60: "隐藏 60 分钟",
            reposition: "重新贴到右下角",
            quit: "退出",
        },
    }
}

pub(crate) fn native_restart_label(app: &AppHandle) -> &'static str {
    let language = resolved_native_language(app);

    match language.as_str() {
        "ja" => "再起動",
        "en" => "Restart",
        _ => "重启",
    }
}
