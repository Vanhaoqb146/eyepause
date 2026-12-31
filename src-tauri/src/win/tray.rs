use super::wide;
use eyepause_core::{BreakMode, DisplayStatus, EngineSnapshot, Language};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::{
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
            NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
        },
        WindowsAndMessaging::{
            AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, DestroyIcon, DestroyMenu,
            GetCursorPos, HICON, LR_DEFAULTCOLOR, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
            SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
            PostMessageW, WM_NULL,
        },
    },
};

pub const TRAY_MESSAGE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 41;
const TRAY_ID: u32 = 1;

const ICO_DARK_TASKBAR: &[u8] = include_bytes!("../../icons/tray-dark.ico");
const ICO_LIGHT_TASKBAR: &[u8] = include_bytes!("../../icons/tray-light.ico");
const ICO_PAUSED: &[u8] = include_bytes!("../../icons/tray-paused.ico");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum TrayMenuAction {
    OpenDashboard = 1,
    OpenSettings = 2,
    BreakNow = 3,
    TogglePause = 4,
    Pause30 = 5,
    Pause60 = 6,
    ModeGentle = 7,
    ModeOverlay = 8,
    ModeOsLock = 9,
    Quit = 10,
    OpenReminders = 11,
}

impl TrayMenuAction {
    fn from_id(id: usize) -> Option<Self> {
        Some(match id {
            1 => Self::OpenDashboard,
            2 => Self::OpenSettings,
            3 => Self::BreakNow,
            4 => Self::TogglePause,
            5 => Self::Pause30,
            6 => Self::Pause60,
            7 => Self::ModeGentle,
            8 => Self::ModeOverlay,
            9 => Self::ModeOsLock,
            10 => Self::Quit,
            11 => Self::OpenReminders,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IconVariant {
    DarkTaskbar,
    LightTaskbar,
    Paused,
}

pub struct TrayIcon {
    hwnd: HWND,
    current_icon: HICON,
    current_variant: IconVariant,
    last_tooltip: String,
}

impl TrayIcon {
    pub fn create(hwnd: HWND, taskbar_is_light: bool) -> Self {
        let variant = if taskbar_is_light {
            IconVariant::LightTaskbar
        } else {
            IconVariant::DarkTaskbar
        };
        let icon = load_ico_frame(variant);
        let tray = Self {
            hwnd,
            current_icon: icon,
            current_variant: variant,
            last_tooltip: "EyePause".to_owned(),
        };
        tray.add();
        tray
    }

    pub fn re_add(&self) {
        self.add();
    }

    fn base_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ID,
            ..Default::default()
        }
    }

    fn add(&self) {
        let mut data = self.base_data();
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = TRAY_MESSAGE;
        data.hIcon = self.current_icon;
        copy_tip(&mut data.szTip, &self.last_tooltip);
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    pub fn update(&mut self, snap: &EngineSnapshot, taskbar_is_light: bool) {
        let is_paused = matches!(
            snap.display_status,
            DisplayStatus::Paused | DisplayStatus::QuietHours | DisplayStatus::FocusDeferred
        );
        let target_variant = if is_paused {
            IconVariant::Paused
        } else if taskbar_is_light {
            IconVariant::LightTaskbar
        } else {
            IconVariant::DarkTaskbar
        };

        let tooltip = build_tooltip(snap);
        let icon_changed = target_variant != self.current_variant;
        let tip_changed = tooltip != self.last_tooltip;
        if !icon_changed && !tip_changed {
            return;
        }

        if icon_changed {
            let new_icon = load_ico_frame(target_variant);
            if !new_icon.is_null() {
                let old = self.current_icon;
                self.current_icon = new_icon;
                self.current_variant = target_variant;
                if !old.is_null() {
                    unsafe { DestroyIcon(old) };
                }
            }
        }
        self.last_tooltip = tooltip;

        let mut data = self.base_data();
        data.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.hIcon = self.current_icon;
        copy_tip(&mut data.szTip, &self.last_tooltip);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }
}

pub fn show_menu(hwnd: HWND, snap: &EngineSnapshot) -> Option<TrayMenuAction> {
        let vi = snap.settings.language == Language::Vi;
        let paused = snap.display_status == DisplayStatus::Paused;
        let status_header = format!("{} · {}", status_label(snap), format_mm_ss(snap.remaining_ms));

        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(status_header).as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::OpenDashboard as usize,
                wide(if vi { "Mở EyePause" } else { "Open EyePause" }).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::OpenReminders as usize,
                wide(if vi { "Nhắc việc" } else { "Reminders" }).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::BreakNow as usize,
                wide(if vi { "Nghỉ mắt ngay (Ctrl+Alt+B)" } else { "Take break now (Ctrl+Alt+B)" }).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::TogglePause as usize,
                wide(match (vi, paused) {
                    (true, true) => "Tiếp tục",
                    (true, false) => "Tạm dừng",
                    (false, true) => "Resume",
                    (false, false) => "Pause",
                })
                .as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::Pause30 as usize,
                wide(if vi { "Tạm dừng 30 phút" } else { "Pause 30 minutes" }).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::Pause60 as usize,
                wide(if vi { "Tạm dừng 60 phút" } else { "Pause 60 minutes" }).as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());

            let cur_mode = snap.settings.break_mode;
            for (action, mode, label) in [
                (
                    TrayMenuAction::ModeGentle,
                    BreakMode::Gentle,
                    if vi {
                        "Chế độ: Popup nhẹ nhàng"
                    } else {
                        "Mode: Gentle popup"
                    },
                ),
                (
                    TrayMenuAction::ModeOverlay,
                    BreakMode::OverlayLock,
                    if vi {
                        "Chế độ: Khóa màn hình nghỉ mắt"
                    } else {
                        "Mode: Screen lock overlay"
                    },
                ),
                (
                    TrayMenuAction::ModeOsLock,
                    BreakMode::OsLock,
                    if vi {
                        "Chế độ: Khóa máy Windows"
                    } else {
                        "Mode: Lock Windows (Win+L)"
                    },
                ),
            ] {
                let flags = MF_STRING | if cur_mode == mode { MF_CHECKED } else { 0 };
                AppendMenuW(menu, flags, action as usize, wide(label).as_ptr());
            }

            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::OpenSettings as usize,
                wide(if vi { "Cài đặt" } else { "Settings" }).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                TrayMenuAction::Quit as usize,
                wide(if vi { "Thoát EyePause" } else { "Quit EyePause" }).as_ptr(),
            );

            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(hwnd, WM_NULL, 0, 0);
            TrayMenuAction::from_id(cmd as usize)
        }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let data = self.base_data();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &data);
            if !self.current_icon.is_null() {
                DestroyIcon(self.current_icon);
            }
        }
    }
}

fn copy_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    let encoded = wide(text);
    let n = encoded.len().min(buf.len() - 1);
    buf[..n].copy_from_slice(&encoded[..n]);
}

fn status_label(snap: &EngineSnapshot) -> &'static str {
    let vi = snap.settings.language == Language::Vi;
    match (vi, snap.display_status) {
        (true, DisplayStatus::Working) => "Đang làm việc",
        (true, DisplayStatus::Paused) => "Đang tạm dừng",
        (true, DisplayStatus::Idle) => "Đang rời máy",
        (true, DisplayStatus::Suspended) => "Tạm ngưng phiên",
        (true, DisplayStatus::FocusDeferred) => "Đang tập trung",
        (true, DisplayStatus::QuietHours) => "Ngoài giờ nhắc",
        (true, DisplayStatus::PreBreak) => "Sắp nghỉ mắt",
        (true, DisplayStatus::BreakPending) => "Đến giờ nghỉ mắt",
        (true, DisplayStatus::BreakActive) => "Đang nghỉ mắt",
        (true, DisplayStatus::Snoozed) => "Đang hoãn nghỉ",
        (false, DisplayStatus::Working) => "Working",
        (false, DisplayStatus::Paused) => "Paused",
        (false, DisplayStatus::Idle) => "Idle",
        (false, DisplayStatus::Suspended) => "Suspended",
        (false, DisplayStatus::FocusDeferred) => "Focus mode",
        (false, DisplayStatus::QuietHours) => "Outside active hours",
        (false, DisplayStatus::PreBreak) => "Break soon",
        (false, DisplayStatus::BreakPending) => "Break due",
        (false, DisplayStatus::BreakActive) => "On break",
        (false, DisplayStatus::Snoozed) => "Snoozed",
    }
}

fn format_mm_ss(ms: u64) -> String {
    let secs = ms.div_ceil(1000);
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn build_tooltip(snap: &EngineSnapshot) -> String {
    let mins = snap.remaining_ms.div_ceil(60_000);
    let vi = snap.settings.language == Language::Vi;
    match snap.display_status {
        DisplayStatus::Working => {
            if vi {
                format!("EyePause · Còn {mins} phút đến giờ nghỉ")
            } else {
                format!("EyePause · {mins}m until eye break")
            }
        }
        _ => format!("EyePause · {}", status_label(snap)),
    }
}

/// Loads the first matching PNG/BMP frame embedded in our multi-size ICO byte array.
fn load_ico_frame(variant: IconVariant) -> HICON {
    let bytes = match variant {
        IconVariant::DarkTaskbar => ICO_DARK_TASKBAR,
        IconVariant::LightTaskbar => ICO_LIGHT_TASKBAR,
        IconVariant::Paused => ICO_PAUSED,
    };
    if bytes.len() < 22 {
        return std::ptr::null_mut();
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    let mut best_off = 0usize;
    let mut best_len = 0usize;
    for i in 0..count {
        let base = 6 + i * 16;
        if base + 16 > bytes.len() {
            break;
        }
        let w = if bytes[base] == 0 { 256 } else { bytes[base] as u32 };
        let len = u32::from_le_bytes([
            bytes[base + 8],
            bytes[base + 9],
            bytes[base + 10],
            bytes[base + 11],
        ]) as usize;
        let off = u32::from_le_bytes([
            bytes[base + 12],
            bytes[base + 13],
            bytes[base + 14],
            bytes[base + 15],
        ]) as usize;
        if off + len <= bytes.len() && (w == 32 || best_len == 0) {
            best_off = off;
            best_len = len;
            if w == 32 {
                break;
            }
        }
    }
    if best_len == 0 {
        return std::ptr::null_mut();
    }
    unsafe {
        CreateIconFromResourceEx(
            bytes[best_off..].as_ptr(),
            best_len as u32,
            1, // icon
            0x0003_0000,
            0,
            0,
            LR_DEFAULTCOLOR,
        )
    }
}
