//! 折叠条 / 展开面板 / 设置窗口的原生窗口行为。

pub(crate) mod layout;
pub(crate) mod fullscreen;
pub(crate) mod pointer;
pub(crate) mod drag;
pub(crate) mod settings_window;
pub(crate) mod commands;

#[cfg(windows)]
pub(crate) mod win32;
