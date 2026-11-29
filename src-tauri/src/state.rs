//! 全局应用状态（SQLite 连接、面板状态、修订号）和数据变更广播。

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use rusqlite::Connection;
use tauri::{AppHandle, Emitter};

use crate::panel_state::PanelState;

pub(crate) struct AppState {
    pub(crate) revision: AtomicU64,
    pub(crate) db: Mutex<Connection>,
    pub(crate) db_path: PathBuf,
    pub(crate) panel: Mutex<PanelState>,
    pub(crate) fullscreen_auto_hide: AtomicBool,
}

pub(crate) fn broadcast_revision(app: &AppHandle, state: &AppState) {
    let revision = state.revision.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = app.emit("deadline-state-changed", revision);
}
