//! Windows 专用的窗口探测工具：进程名、窗口类名、Shell 浮层和遮挡判断。

#[cfg(windows)]
use windows::Win32::Foundation::{HWND, POINT, RECT};
#[cfg(windows)]
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDPREV, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

#[cfg(windows)]
pub(crate) fn foreground_window_is_owned_by_explorer(hwnd: HWND) -> bool {
    window_process_name(hwnd).is_some_and(|name| name.eq_ignore_ascii_case("explorer.exe"))
}

#[cfg(windows)]
pub(crate) fn window_process_name(hwnd: HWND) -> Option<String> {
    let mut process_id = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    }
    if process_id == 0 {
        return None;
    }

    let Ok(process) =
        (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id) })
    else {
        return None;
    };

    let mut buffer = [0u16; 260];
    let mut size = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    let _ = unsafe { windows::Win32::Foundation::CloseHandle(process) };

    if result.is_err() || size == 0 {
        return None;
    }

    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    path.rsplit(['\\', '/']).next().map(ToOwned::to_owned)
}

#[cfg(windows)]
pub(crate) fn is_windows_shell_window(hwnd: HWND) -> bool {
    let Some(class_name) = window_class_name(hwnd) else {
        return false;
    };
    matches!(
        class_name.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Button"
    )
}

#[cfg(windows)]
pub(crate) fn window_class_name(hwnd: HWND) -> Option<String> {
    let mut buffer = [0u16; 256];
    let length = unsafe { GetClassNameW(hwnd, &mut buffer) };
    if length <= 0 {
        return None;
    }

    Some(String::from_utf16_lossy(&buffer[..length as usize]))
}

#[cfg(windows)]
pub(crate) fn window_belongs_to_current_process(hwnd: HWND) -> bool {
    let mut process_id = 0u32;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut process_id));
    }
    process_id != 0 && process_id == std::process::id()
}

#[cfg(windows)]
pub(crate) fn cursor_is_occluded_above_panel(panel_hwnd: HWND, cursor: POINT) -> bool {
    let mut hwnd = panel_hwnd;

    for _ in 0..128 {
        let Ok(previous) = (unsafe { GetWindow(hwnd, GW_HWNDPREV) }) else {
            return false;
        };
        hwnd = previous;

        if hwnd.0.is_null() || window_belongs_to_current_process(hwnd) {
            continue;
        }
        if should_ignore_window_occluder(hwnd) {
            continue;
        }
        if unsafe { !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() } {
            continue;
        }

        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            continue;
        }
        if point_in_rect(cursor, rect) {
            return true;
        }
    }

    false
}

#[cfg(windows)]
pub(crate) fn should_ignore_window_occluder(hwnd: HWND) -> bool {
    is_windows_shell_window(hwnd)
        || window_is_desktop_assistant(hwnd)
        || (foreground_window_is_owned_by_explorer(hwnd) && !is_shell_overlay_window(hwnd))
}

#[cfg(windows)]
pub(crate) fn foreground_shell_overlay_covers_cursor(cursor: POINT) -> bool {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() || window_belongs_to_current_process(hwnd) {
        return false;
    }
    if unsafe { !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() } {
        return false;
    }

    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() || !point_in_rect(cursor, rect) {
        return false;
    }

    is_shell_overlay_window(hwnd)
}

#[cfg(windows)]
pub(crate) fn is_shell_overlay_window(hwnd: HWND) -> bool {
    if is_windows_shell_window(hwnd) {
        return false;
    }

    let class_name = window_class_name(hwnd)
        .map(|name| name.to_ascii_lowercase())
        .unwrap_or_default();
    let process_name = window_process_name(hwnd)
        .map(|name| name.to_ascii_lowercase())
        .unwrap_or_default();

    matches!(
        process_name.as_str(),
        "shellexperiencehost.exe"
            | "startmenuexperiencehost.exe"
            | "searchhost.exe"
            | "textinputhost.exe"
    ) || (process_name == "explorer.exe"
        && (class_name.contains("notify")
            || class_name.contains("overflow")
            || class_name.contains("tray")
            || class_name.contains("xaml")
            || class_name.contains("corewindow")
            || class_name.contains("composition")
            || class_name.contains("flyout")
            || class_name.contains("popup")
            || class_name.contains("notification")
            || class_name.contains("clock")))
}

#[cfg(windows)]
pub(crate) fn window_is_desktop_assistant(hwnd: HWND) -> bool {
    window_process_name(hwnd).is_some_and(|name| {
        matches!(
            name.to_ascii_lowercase().as_str(),
            "360desktoplite.exe"
                | "360desktoplite64.exe"
                | "360desktopservice.exe"
                | "360desktopservice64.exe"
        )
    })
}

#[cfg(windows)]
pub(crate) fn point_in_rect(point: POINT, rect: RECT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}
