//! Deadline Panel 的 Tauri 入口：声明模块，在 run() 里组装插件、初始化状态并注册命令。

mod notifications;
mod panel_state;
#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod material;
mod state;
mod db;
mod commands;
mod system;
mod tray;
mod window;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64};

use rusqlite::Connection;
use tauri::Manager;

use crate::db::{configure_database, database_path, get_app_setting_value, initialize_database};
use crate::panel_state::PanelState;
use crate::state::AppState;
use crate::system::start_long_runtime_watchdog;
use crate::tray::{handle_panel_menu_event, setup_tray};
use crate::window::fullscreen::{fullscreen_auto_hide_enabled, start_fullscreen_watcher};
use crate::window::layout::{position_main_window, show_panel_collapsed};
#[cfg(debug_assertions)]
use crate::window::settings_window::open_settings_window;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();
    builder = builder.plugin(tauri_plugin_dialog::init());

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = show_panel_collapsed(app, true, false);
        }));
        builder = builder.plugin(tauri_plugin_process::init());
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }

    builder
        .on_window_event(|window, event| {
            if window.label() == "settings" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .on_menu_event(|app, event| {
            handle_panel_menu_event(app, event.id().as_ref());
        })
        .setup(|app| {
            let db_path = database_path(app.handle())?;
            let db = Connection::open(&db_path).map_err(|error| error.to_string())?;
            configure_database(&db).map_err(|error| error.to_string())?;
            initialize_database(&db).map_err(|error| error.to_string())?;
            position_main_window(app, &db)?;
            let fullscreen_auto_hide = get_app_setting_value(&db, "appearance_preferences")?
                .map(|value| fullscreen_auto_hide_enabled(&value)).unwrap_or(true);
            app.manage(AppState {
                revision: AtomicU64::new(0),
                db: Mutex::new(db),
                db_path,
                panel: Mutex::new(PanelState::default()),
                fullscreen_auto_hide: AtomicBool::new(fullscreen_auto_hide),
            });
            #[cfg(desktop)]
            app.handle().plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                None,
            ))?;
            setup_tray(app)?;
            show_panel_collapsed(app.handle(), false, false).map_err(|error| error.to_string())?;
            start_long_runtime_watchdog(app.handle().clone());
            start_fullscreen_watcher(app.handle().clone());
            #[cfg(debug_assertions)]
            if std::env::var_os("DEADLINE_PANEL_ACCEPTANCE_OPEN_SETTINGS").is_some()
                && std::env::var_os("DEADLINE_PANEL_ACCEPTANCE_DATA_DIR").is_some()
            {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = open_settings_window(handle, "设置与工具".into()).await {
                        eprintln!("Acceptance settings creation failed: {error}");
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_material_diagnostics,
            commands::settings::set_window_material,
            window::settings_window::settings_window_action,
            commands::tasks::load_snapshot,
            commands::settings::get_app_settings,
            commands::settings::set_app_settings,
            commands::tasks::export_tasks_json,
            commands::tasks::read_import_json,
            commands::tasks::pending_deletes,
            commands::tasks::acknowledge_delete,
            commands::tasks::state_revision,
            commands::tasks::list_tasks,
            commands::tasks::patch_task,
            commands::tasks::save_task,
            commands::tasks::save_tasks,
            commands::tasks::delete_task,
            commands::tasks::replace_tasks,
            commands::settings::get_app_setting,
            commands::settings::set_app_setting,
            commands::settings::set_appearance_preferences,
            commands::tasks::schedule_notifications,
            commands::system::system_language,
            window::settings_window::open_settings_window,
            window::commands::show_panel,
            window::commands::get_panel_visibility,
            commands::system::restart_app,
            commands::settings::data_file_path,
            commands::settings::open_data_dir,
            commands::settings::backup_database,
            window::commands::panel_expand_direction,
            window::commands::set_panel_expanded,
            window::commands::hide_panel_temporarily,
            window::commands::hide_panel_for_minutes,
            window::commands::set_panel_auto_hidden,
            window::fullscreen::is_foreground_window_fullscreen,
            window::pointer::cursor_in_panel_trigger,
            window::pointer::panel_pointer_state,
            window::commands::set_panel_accepts_input,
            window::commands::move_panel_window,
            window::commands::remember_panel_position,
            window::commands::reset_panel_position,
            tray::show_panel_context_menu,
            window::drag::start_panel_drag,
            window::drag::finish_panel_drag,
            commands::system::quit_app,
            commands::system::get_autostart_enabled,
            commands::system::set_autostart_enabled
        ])
        .run(tauri::generate_context!())
        .expect("error while running Deadline Panel");
}
