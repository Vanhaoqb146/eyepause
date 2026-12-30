use crate::{Clock, Phase, Snapshot, reminder};
use std::cell::{Cell, RefCell};
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        LibraryLoader::GetModuleHandleW, Performance::*, RemoteDesktop::*, Threading::*,
        WindowsProgramming::QueryUnbiasedInterruptTime,
    },
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const HOST_MESSAGE: u32 = WM_APP + 40;
const TRAY_MESSAGE: u32 = WM_APP + 41;
const TRAY_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;

#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Action {
    Open = 1,
    Close,
    Pause,
    Break,
    StartRest,
    Skip,
    Quit,
    Ready,
    Refresh,
    Closed,
}

impl Action {
    fn from_code(code: usize) -> Option<Self> {
        Some(match code {
            1 => Self::Open,
            2 => Self::Close,
            3 => Self::Pause,
            4 => Self::Break,
            5 => Self::StartRest,
            6 => Self::Skip,
            7 => Self::Quit,
            8 => Self::Ready,
            10 => Self::Closed,
            _ => return None,
        })
    }
}

pub struct Probe {
    pub directory: Option<PathBuf>,
    pub dashboard_open: Cell<bool>,
    pub dashboard_ready: Cell<bool>,
    clock: RefCell<Clock>,
    locked: Cell<bool>,
    sleeping: Cell<bool>,
    reminder: Cell<HWND>,
    instance: HINSTANCE,
    hwnd: HWND,
}

impl Probe {
    pub fn snapshot(&self) -> Snapshot {
        self.clock.borrow().snapshot()
    }

    pub fn profile(&self) -> PathBuf {
        self.directory
            .clone()
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!("eyepause-probe-{}", std::process::id()))
            })
            .join("webview")
    }

    pub fn record(&self, event: &str, data: impl std::fmt::Display) {
        let Some(folder) = &self.directory else {
            return;
        };
        let mut ticks = 0;
        let mut frequency = 0;
        unsafe {
            QueryPerformanceCounter(&mut ticks);
            QueryPerformanceFrequency(&mut frequency);
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(folder.join("events.csv"))
            .expect("open probe event stream");
        writeln!(
            file,
            "{:.7},{event},{data}",
            ticks as f64 / frequency as f64
        )
        .expect("record probe event");
    }

    pub fn post(&self, action: Action) {
        unsafe { PostMessageW(self.hwnd, HOST_MESSAGE, action as usize, 0) };
    }

    pub fn close_dashboard(&self) {
        if self.dashboard_open.replace(false) {
            self.dashboard_ready.set(false);
            self.record("ui_closed", 0);
        }
    }

    pub fn show_ready(&self) {
        if self.dashboard_open.get() && !self.dashboard_ready.replace(true) {
            self.record("ui_ready", 0);
        }
    }

    fn refresh(&self) {
        let snapshot = self.snapshot();
        let available = !self.locked.get() && !self.sleeping.get();
        let window = self.reminder.get();
        if available && snapshot.phase != Phase::Working {
            if window.is_null() {
                let foreground = unsafe { GetForegroundWindow() };
                let created = reminder::show(self.instance, self.hwnd);
                if !created.is_null() {
                    self.reminder.set(created);
                    let unchanged = foreground == unsafe { GetForegroundWindow() };
                    self.record("reminder_shown", u8::from(unchanged));
                } else {
                    self.record("reminder_error", 0);
                }
            }
            reminder::update(self.reminder.get(), snapshot);
        } else if !window.is_null() {
            unsafe { DestroyWindow(window) };
            self.reminder.set(null_mut());
            self.record("reminder_closed", snapshot.completed);
        }

        static INPUT_ERROR_RECORDED: std::sync::Once = std::sync::Once::new();
        let mut input = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if unsafe { GetLastInputInfo(&mut input) } == 0 {
            INPUT_ERROR_RECORDED.call_once(|| self.record("input_error", 0));
        }
    }
}

type Callback = dyn Fn(Action, &Rc<Probe>);

struct State {
    probe: Rc<Probe>,
    callback: Box<Callback>,
    taskbar_created: u32,
}

pub struct Host {
    state: Box<State>,
    mutex: HANDLE,
    wts: bool,
}

impl Host {
    pub fn create(
        variant: &str,
        callback: impl Fn(Action, &Rc<Probe>) + 'static,
    ) -> io::Result<Option<Self>> {
        let mut args = std::env::args_os();
        args.next();
        let mut directory = None;
        while let Some(arg) = args.next() {
            if arg == "--bench" {
                directory = args.next().map(PathBuf::from);
            }
        }
        if let Some(path) = &directory {
            fs::create_dir_all(path)?;
        }
        let title = format!("EyePause.Probe.{variant}");
        let session_lock = wide(format!("Local\\{title}"));
        let name = wide(title);
        let class = wide("EyePauseProbeHost");
        unsafe {
            let mutex = CreateMutexW(null(), 0, session_lock.as_ptr());
            if mutex.is_null() {
                return Err(io::Error::last_os_error());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(mutex);
                let existing = FindWindowW(class.as_ptr(), name.as_ptr());
                if !existing.is_null() {
                    PostMessageW(existing, HOST_MESSAGE, Action::Open as usize, 0);
                }
                return Ok(None);
            }
            let instance = GetModuleHandleW(null());
            let hwnd = {
                let registration = WNDCLASSW {
                    lpfnWndProc: Some(dispatch),
                    hInstance: instance,
                    lpszClassName: class.as_ptr(),
                    ..Default::default()
                };
                if RegisterClassW(&registration) == 0 {
                    let error = io::Error::last_os_error();
                    CloseHandle(mutex);
                    return Err(error);
                }
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    name.as_ptr(),
                    WS_OVERLAPPED,
                    0,
                    0,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    instance,
                    null(),
                )
            };
            if hwnd.is_null() {
                let error = io::Error::last_os_error();
                CloseHandle(mutex);
                return Err(error);
            }
            let probe = Rc::new(Probe {
                directory,
                dashboard_open: Cell::new(false),
                dashboard_ready: Cell::new(false),
                clock: RefCell::new(Clock::new(awake_ms())),
                locked: Cell::new(false),
                sleeping: Cell::new(false),
                reminder: Cell::new(null_mut()),
                instance,
                hwnd,
            });
            let mut host = Self {
                state: Box::new(State {
                    probe,
                    callback: Box::new(callback),
                    taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
                }),
                mutex,
                wts: WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) != 0,
            };
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                (&mut *host.state as *mut State) as isize,
            );
            if !add_tray(hwnd) || SetTimer(hwnd, 1, 1000, None) == 0 {
                return Err(io::Error::last_os_error());
            }
            host.state.probe.record("tray_ready", u8::from(host.wts));
            Ok(Some(host))
        }
    }

    pub fn post(variant: &str, action: Action) {
        let class = wide("EyePauseProbeHost");
        let title = wide(format!("EyePause.Probe.{variant}"));
        unsafe {
            let host = FindWindowW(class.as_ptr(), title.as_ptr());
            if !host.is_null() {
                PostMessageW(host, HOST_MESSAGE, action as usize, 0);
            }
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let probe = &self.state.probe;
        unsafe {
            SetWindowLongPtrW(probe.hwnd, GWLP_USERDATA, 0);
            KillTimer(probe.hwnd, 1);
            if self.wts {
                WTSUnRegisterSessionNotification(probe.hwnd);
            }
            Shell_NotifyIconW(NIM_DELETE, &tray_data(probe.hwnd));
            if !probe.reminder.get().is_null() {
                DestroyWindow(probe.reminder.get());
            }
            DestroyWindow(probe.hwnd);
            CloseHandle(self.mutex);
        }
    }
}

unsafe extern "system" fn dispatch(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State };
    if state.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    }
    let state = unsafe { &*state };
    let probe = &state.probe;
    if msg == state.taskbar_created {
        add_tray(hwnd);
        return 0;
    }
    match msg {
        TRAY_MESSAGE => match (l as u32) & 0xffff {
            WM_LBUTTONDBLCLK | NIN_KEYSELECT => probe.post(Action::Open),
            WM_CONTEXTMENU | WM_RBUTTONUP => show_menu(probe),
            _ => {}
        },
        WM_TIMER => {
            probe.clock.borrow_mut().update(awake_ms());
            probe.refresh();
            (state.callback)(Action::Refresh, probe);
        }
        HOST_MESSAGE => {
            let Some(action) = Action::from_code(w) else {
                return 0;
            };
            probe.clock.borrow_mut().update(awake_ms());
            match action {
                Action::Pause => probe.clock.borrow_mut().toggle_pause(),
                Action::Break => probe.clock.borrow_mut().request_break(),
                Action::StartRest => probe.clock.borrow_mut().start_break(),
                Action::Skip => probe.clock.borrow_mut().skip_break(),
                Action::Ready => probe.show_ready(),
                Action::Closed => probe.close_dashboard(),
                _ => {}
            }
            probe.refresh();
            (state.callback)(action, probe);
        }
        WM_WTSSESSION_CHANGE | WM_POWERBROADCAST => {
            match (msg, w as u32) {
                (
                    WM_WTSSESSION_CHANGE,
                    WTS_SESSION_LOCK | WTS_REMOTE_DISCONNECT | WTS_CONSOLE_DISCONNECT,
                ) => probe.locked.set(true),
                (
                    WM_WTSSESSION_CHANGE,
                    WTS_SESSION_UNLOCK | WTS_REMOTE_CONNECT | WTS_CONSOLE_CONNECT,
                ) => probe.locked.set(false),
                (WM_POWERBROADCAST, PBT_APMSUSPEND) => probe.sleeping.set(true),
                (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => {
                    probe.sleeping.set(false)
                }
                _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
            }
            probe
                .clock
                .borrow_mut()
                .suspend(probe.locked.get() || probe.sleeping.get(), awake_ms());
            probe.refresh();
            probe.record(
                "system_state",
                u8::from(probe.locked.get()) + 2 * u8::from(probe.sleeping.get()),
            );
            return 1;
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    0
}

fn awake_ms() -> u64 {
    let mut ticks = 0;
    unsafe { QueryUnbiasedInterruptTime(&mut ticks) };
    ticks / 10_000
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    }
}

fn add_tray(hwnd: HWND) -> bool {
    let mut data = tray_data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    data.uCallbackMessage = TRAY_MESSAGE;
    unsafe { data.hIcon = LoadIconW(null_mut(), IDI_INFORMATION) };
    let tip = wide("EyePause · nguyên mẫu");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &data) == 0 {
            return false;
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
    true
}

fn show_menu(probe: &Probe) {
    let snapshot = probe.snapshot();
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let label = wide(format!("{} · {}", snapshot.status(), snapshot.time()));
        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, label.as_ptr());
        for (action, label) in [
            (Action::Open, "Mở EyePause"),
            (Action::Break, "Nghỉ mắt ngay"),
            (Action::Pause, snapshot.pause_text()),
            (Action::Quit, "Thoát"),
        ] {
            AppendMenuW(menu, MF_STRING, action as usize, wide(label).as_ptr());
        }
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(probe.hwnd);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            0,
            probe.hwnd,
            null(),
        );
        DestroyMenu(menu);
        if let Some(action) = Action::from_code(selected as usize) {
            probe.post(action);
        }
        PostMessageW(probe.hwnd, WM_NULL, 0, 0);
    }
}

pub fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}

/// # Safety
/// The device context must remain valid and be usable on the current thread.
pub unsafe fn draw_text(
    dc: HDC,
    label: &str,
    area: &mut RECT,
    size: i32,
    color: COLORREF,
    format: u32,
) {
    unsafe {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        DrawTextW(dc, wide(label).as_ptr(), -1, area, format);
        SelectObject(dc, old);
        DeleteObject(font);
    }
}

pub fn error_message(scope: &str, error: &dyn std::fmt::Display) {
    let message = format!("{scope}: {error}");
    eprintln!("{message}");
    if let Some(path) = std::env::args_os()
        .skip_while(|arg| arg != "--bench")
        .nth(1)
    {
        let _ = fs::write(Path::new(&path).join("error.txt"), message);
    }
}
