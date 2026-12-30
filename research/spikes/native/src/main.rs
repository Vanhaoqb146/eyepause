#![windows_subsystem = "windows"]
#![cfg(target_os = "windows")]

use probe_common::{Action, Host, Probe, draw_text, error_message, wide};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};

const VARIANT: &str = "win32";
const TITLE: &str = "EyePause · Win32";
const WIDTH: i32 = 640;
const HEIGHT: i32 = 400;
const INK: u32 = rgb(23, 42, 34);
const GREEN: u32 = rgb(33, 98, 77);
const PAPER: u32 = rgb(244, 247, 242);
const TRACK: u32 = rgb(209, 226, 214);

fn main() {
    if let Err(error) = run() {
        error_message("Win32", &error);
        std::process::exit(1);
    }
}

fn run() -> std::io::Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let dashboard = Rc::new(Cell::new(null_mut()));
    let target = dashboard.clone();
    let Some(_host) = Host::create(VARIANT, move |action, probe| {
        let window = target.get();
        match action {
            Action::Open if !probe.dashboard_open.get() => {
                let created = create(probe);
                target.set(created);
            }
            Action::Close | Action::Quit => {
                if !window.is_null() && probe.dashboard_open.get() {
                    unsafe { DestroyWindow(window) };
                }
                target.set(null_mut());
                if matches!(action, Action::Quit) {
                    unsafe { PostQuitMessage(0) };
                }
            }
            _ if !window.is_null() && probe.dashboard_open.get() => unsafe {
                let label = wide(probe.snapshot().pause_text());
                let button = GetDlgItem(window, Action::Pause as i32);
                let mut current = [0u16; 32];
                GetWindowTextW(button, current.as_mut_ptr(), current.len() as i32);
                if current[..label.len()] != label {
                    SetWindowTextW(button, label.as_ptr());
                }
                InvalidateRect(window, null(), 0);
            },
            _ => {}
        }
    })?
    else {
        return Ok(());
    };
    loop {
        let mut message = MSG::default();
        match unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } {
            -1 => return Err(std::io::Error::last_os_error()),
            0 => return Ok(()),
            _ => unsafe {
                let ui = dashboard.get();
                if ui.is_null() || IsWindow(ui) == 0 || IsDialogMessageW(ui, &message) == 0 {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            },
        }
    }
}

fn create(probe: &Rc<Probe>) -> HWND {
    let class = wide("EyePauseProbeNativeDashboard");
    let title = wide(TITLE);
    unsafe {
        let instance = GetModuleHandleW(null());
        let registration = WNDCLASSW {
            lpfnWndProc: Some(dashboard_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&registration);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let dpi = GetDpiForSystem();
        let mut rect = RECT {
            right: scale(WIDTH, dpi),
            bottom: scale(HEIGHT, dpi),
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut rect, style, 0, WS_EX_CONTROLPARENT, dpi);
        let window = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            title.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            probe.record("ui_error", "CreateWindowExW");
            return window;
        }
        let owner = Rc::into_raw(probe.clone());
        SetWindowLongPtrW(window, GWLP_USERDATA, owner as isize);
        let dpi = GetDpiForWindow(window);
        for (action, label, x) in [
            (Action::Break, "Nghỉ ngay", 289),
            (Action::Pause, "Tạm dừng", 416),
        ] {
            let button = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                scale(x, dpi),
                scale(203, dpi),
                scale(116, dpi),
                scale(38, dpi),
                window,
                action as usize as _,
                instance,
                null(),
            );
            SendMessageW(
                button,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                1,
            );
        }
        probe.dashboard_open.set(true);
        ShowWindow(
            window,
            if probe.directory.is_some() {
                SW_SHOWNOACTIVATE
            } else {
                SW_SHOW
            },
        );
        UpdateWindow(window);
        window
    }
}

unsafe extern "system" fn dashboard_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let owner = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) as *const Probe };
    if owner.is_null() {
        return unsafe { DefWindowProcW(window, msg, wparam, lparam) };
    }
    let probe = unsafe { &*owner };
    match msg {
        WM_COMMAND => match wparam & 0xffff {
            id if id == Action::Break as usize => probe.post(Action::Break),
            id if id == Action::Pause as usize => probe.post(Action::Pause),
            _ => {}
        },
        WM_PAINT => {
            paint(window, probe);
            probe.show_ready();
        }
        WM_NCDESTROY => unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            probe.close_dashboard();
            drop(Rc::from_raw(owner));
            return DefWindowProcW(window, msg, wparam, lparam);
        },
        _ => return unsafe { DefWindowProcW(window, msg, wparam, lparam) },
    }
    0
}

fn paint(window: HWND, probe: &Probe) {
    let snapshot = probe.snapshot();
    unsafe {
        let mut paint = PAINTSTRUCT::default();
        let dc = BeginPaint(window, &mut paint);
        let dpi = GetDpiForWindow(window);
        let mut bounds = RECT::default();
        GetClientRect(window, &mut bounds);
        let brush = CreateSolidBrush(PAPER);
        FillRect(dc, &bounds, brush);
        DeleteObject(brush);

        let mut ring = area(50, 86, 239, 275, dpi);
        let pen = CreatePen(PS_SOLID, scale(8, dpi), TRACK);
        let previous_pen = SelectObject(dc, pen);
        let previous_brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
        Ellipse(dc, ring.left, ring.top, ring.right, ring.bottom);
        let progress = CreatePen(PS_SOLID, scale(8, dpi), GREEN);
        SelectObject(dc, progress);
        if snapshot.fraction >= 0.999 {
            Ellipse(dc, ring.left, ring.top, ring.right, ring.bottom);
        } else if snapshot.fraction > 0.0 {
            let angle = snapshot.fraction * std::f32::consts::TAU;
            let x = (ring.left + ring.right) / 2;
            let y = (ring.top + ring.bottom) / 2;
            let radius = (ring.right - ring.left) as f32 / 2.0;
            Arc(
                dc,
                ring.left,
                ring.top,
                ring.right,
                ring.bottom,
                x + (radius * angle.sin()) as i32,
                y - (radius * angle.cos()) as i32,
                x,
                ring.top,
            );
        }
        SelectObject(dc, previous_pen);
        SelectObject(dc, previous_brush);
        DeleteObject(progress);
        DeleteObject(pen);

        draw_text(
            dc,
            &snapshot.time(),
            &mut ring,
            scale(48, dpi),
            INK,
            DT_VCENTER | DT_CENTER | DT_SINGLELINE,
        );
        draw_text(
            dc,
            "EyePause",
            &mut area(24, 20, 180, 52, dpi),
            scale(21, dpi),
            INK,
            DT_SINGLELINE,
        );
        draw_text(
            dc,
            snapshot.status(),
            &mut area(290, 117, 596, 144, dpi),
            scale(15, dpi),
            GREEN,
            DT_SINGLELINE,
        );
        draw_text(
            dc,
            "Lần nghỉ tiếp theo",
            &mut area(290, 151, 608, 188, dpi),
            scale(25, dpi),
            INK,
            DT_SINGLELINE,
        );
        let footer = format!("Hôm nay  ·  {} lượt nghỉ hoàn thành", snapshot.completed);
        let footer_brush = CreateSolidBrush(rgb(224, 235, 226));
        FillRect(dc, &area(0, 347, WIDTH, HEIGHT, dpi), footer_brush);
        DeleteObject(footer_brush);
        draw_text(
            dc,
            &footer,
            &mut area(24, 362, 615, 390, dpi),
            scale(14, dpi),
            INK,
            DT_SINGLELINE,
        );
        EndPaint(window, &paint);
    }
}

fn area(left: i32, top: i32, right: i32, bottom: i32, dpi: u32) -> RECT {
    RECT {
        left: scale(left, dpi),
        top: scale(top, dpi),
        right: scale(right, dpi),
        bottom: scale(bottom, dpi),
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    value * dpi as i32 / 96
}

const fn rgb(red: u32, green: u32, blue: u32) -> u32 {
    red | (green << 8) | (blue << 16)
}
