use chrono::{Local, Timelike};
use eyepause_core::ActivitySignals;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::core::BOOL;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, MAX_PATH, RECT},
    Graphics::{
        Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
        Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow},
    },
    System::{
        Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        Shutdown::LockWorkStation,
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        WindowsProgramming::QueryUnbiasedInterruptTime,
    },
    UI::{
        Controls::Dialogs::{
            GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        Shell::{
            QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
            SHQueryUserNotificationState, ShellExecuteW,
        },
        WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
            IsWindowVisible, SW_SHOWNORMAL,
        },
    },
};

use super::wide;

pub fn awake_ms() -> u64 {
    let mut ticks = 0u64;
    unsafe { QueryUnbiasedInterruptTime(&mut ticks) };
    ticks / 10_000
}

pub fn idle_ms() -> u64 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let ok = unsafe { GetLastInputInfo(&mut info) };
    if ok == 0 {
        return 0;
    }
    let now_tick = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() };
    u64::from(now_tick.wrapping_sub(info.dwTime))
}

pub fn sample_signals(
    session_locked: bool,
    session_disconnected: bool,
    system_sleeping: bool,
    own_hwnds: &[HWND],
) -> ActivitySignals {
    let now = Local::now();
    let local_date = now.format("%Y-%m-%d").to_string();
    let local_minutes_of_day = (now.hour() * 60 + now.minute()) as u16;
    let now_wall_epoch_ms = now.timestamp_millis();

    let fg = unsafe { GetForegroundWindow() };
    let is_own = !fg.is_null() && own_hwnds.contains(&fg);
    let fullscreen = if is_own || fg.is_null() {
        false
    } else {
        is_window_fullscreen(fg)
    };
    let excluded_app = if is_own || fg.is_null() {
        None
    } else {
        foreground_process_name(fg)
    };

    ActivitySignals {
        idle_ms: idle_ms(),
        fullscreen,
        excluded_app,
        dnd: is_windows_dnd(),
        session_locked,
        session_disconnected,
        system_sleeping,
        local_date,
        local_minutes_of_day,
        now_wall_epoch_ms,
    }
}

pub fn is_window_fullscreen(hwnd: HWND) -> bool {
    if hwnd.is_null() || unsafe { IsWindowVisible(hwnd) } == 0 {
        return false;
    }
    // Skip desktop & shell windows
    let mut class_buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32) };
    if len > 0 {
        let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
        if matches!(
            class_name.as_str(),
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "EyePauseHostClass"
                | "EyePausePreBreakClass"
                | "EyePauseGentleClass"
                | "EyePauseOverlayClass"
        ) {
            return false;
        }
    }

    let mut frame = RECT::default();
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut frame as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
    };
    if hr != 0 {
        return false;
    }

    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return false;
    }
    let m = info.rcMonitor;
    let tol = 2;
    (frame.left - m.left).abs() <= tol
        && (frame.top - m.top).abs() <= tol
        && (frame.right - m.right).abs() <= tol
        && (frame.bottom - m.bottom).abs() <= tol
}

/// Returns only the lowercase `.exe` basename of the foreground window's process.
/// Never reads window title or contents (privacy guarantee).
pub fn foreground_process_name(hwnd: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    if pid == 0 {
        return None;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let mut buf = vec![0u16; MAX_PATH as usize * 2];
    let mut size = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    unsafe { CloseHandle(handle) };
    if ok == 0 || size == 0 {
        return None;
    }
    let full = String::from_utf16_lossy(&buf[..size as usize]);
    Path::new(&full)
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
}

pub fn is_windows_dnd() -> bool {
    let mut state = 0i32;
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    if hr != 0 {
        return false;
    }
    matches!(
        state,
        QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_QUIET_TIME
    )
}

pub fn apps_use_light_theme() -> bool {
    read_personalize_dword("AppsUseLightTheme").unwrap_or(1) != 0
}

pub fn system_uses_light_theme() -> bool {
    read_personalize_dword("SystemUsesLightTheme").unwrap_or(0) != 0
}

fn read_personalize_dword(value_name: &str) -> Option<u32> {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let name = wide(value_name);
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut value as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    if status == 0 { Some(value) } else { None }
}

pub fn lock_workstation() -> bool {
    unsafe { LockWorkStation() != 0 }
}

/// Lists deduplicated, sorted lowercase `.exe` basenames for visible top-level windows,
/// filtering out Windows shell noise and EyePause itself. Never reads window titles.
pub fn list_running_apps() -> Vec<String> {
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(hwnd) } != 0
            && let Some(name) = foreground_process_name(hwnd)
        {
            if !matches!(
                name.as_str(),
                "explorer.exe"
                    | "searchhost.exe"
                    | "applicationframehost.exe"
                    | "shellexperiencehost.exe"
                    | "textinputhost.exe"
                    | "startmenuexperiencehost.exe"
                    | "systemsettings.exe"
                    | "lockapp.exe"
                    | "eyepause.exe"
            ) {
                let list = unsafe { &mut *(lparam as *mut Vec<String>) };
                if !list.contains(&name) {
                    list.push(name);
                }
            }
        }
        1
    }

    let mut apps: Vec<String> = Vec::new();
    unsafe {
        EnumWindows(Some(cb), &mut apps as *mut _ as LPARAM);
    }
    apps.sort();
    apps
}

/// Opens a native Windows file dialog restricted to `.exe` files and returns ONLY the lowercase basename.
pub fn pick_exe_basename() -> Option<String> {
    let mut file_buf = vec![0u16; MAX_PATH as usize * 2];
    let filter: Vec<u16> = "Ứng dụng (*.exe)\0*.exe\0\0".encode_utf16().collect();
    let title = wide("Chọn ứng dụng loại trừ");

    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: file_buf.as_mut_ptr(),
        nMaxFile: file_buf.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };

    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if ok == 0 {
        return None;
    }
    let len = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
    let path_str = String::from_utf16_lossy(&file_buf[..len]);
    Path::new(&path_str)
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
}

/// Opens the hardcoded author website in the user's default browser.
pub fn open_author_website() {
    let op = wide("open");
    let url = wide("https://lepcodeai.com");
    unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}
