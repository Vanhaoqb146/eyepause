use crate::{Action, Phase, Snapshot, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
};

const LABEL_ID: i32 = 100;
const START_ID: i32 = 101;
const SKIP_ID: i32 = 102;
const HOST_MESSAGE: u32 = WM_APP + 40;

pub fn show(instance: HINSTANCE, host: HWND) -> HWND {
    let class = wide("EyePauseProbeReminder");
    unsafe {
        let registration = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            ..Default::default()
        };
        RegisterClassW(&registration);
        let foreground = GetForegroundWindow();
        let monitor = MonitorFromWindow(foreground, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info);
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            class.as_ptr(),
            wide("EyePause · Nghỉ mắt").as_ptr(),
            WS_CAPTION | WS_SYSMENU,
            info.rcWork.right - 368,
            info.rcWork.bottom - 201,
            352,
            185,
            host,
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return window;
        }
        SetWindowLongPtrW(window, GWLP_USERDATA, host as isize);
        add_control(
            window,
            instance,
            "STATIC",
            "Nhìn một điểm cách khoảng 6 mét",
            LABEL_ID,
            14,
            17,
            310,
            40,
        );
        add_control(
            window,
            instance,
            "BUTTON",
            "Bắt đầu nghỉ",
            START_ID,
            14,
            83,
            139,
            36,
        );
        add_control(
            window, instance, "BUTTON", "Bỏ qua", SKIP_ID, 164, 83, 137, 36,
        );
        ShowWindow(window, SW_SHOWNOACTIVATE);
        window
    }
}

pub fn update(window: HWND, snapshot: Snapshot) {
    if window.is_null() {
        return;
    }
    let label = wide(format!("{}   Nhìn xa khoảng 6 mét", snapshot.time()));
    unsafe {
        SetDlgItemTextW(window, LABEL_ID, label.as_ptr());
        EnableWindow(
            GetDlgItem(window, START_ID),
            i32::from(snapshot.phase != Phase::Resting),
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn add_control(
    parent: HWND,
    instance: HINSTANCE,
    class: &str,
    name: &str,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) {
    unsafe {
        let child = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(name).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            x,
            y,
            width,
            height,
            parent,
            id as _,
            instance,
            null(),
        );
        SendMessageW(
            child,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let action = match (msg, wparam as i32 & 0xffff) {
        (WM_COMMAND, START_ID) => Some(Action::StartRest),
        (WM_COMMAND, SKIP_ID) | (WM_CLOSE, _) => Some(Action::Skip),
        _ => None,
    };
    if let Some(action) = action {
        let host = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as HWND;
        unsafe { PostMessageW(host, HOST_MESSAGE, action as usize, 0) };
        return 0;
    }
    unsafe { DefWindowProcW(window, msg, wparam, lparam) }
}
