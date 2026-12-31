use super::canvas::{Rgba, Surface, apply_immersive_dark_mode, apply_rounded_corners};
use super::wide;
use eyepause_core::{BreakKind, BreakMode, EngineSnapshot, Language, OverlayLockLevel, Phase};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::core::BOOL;
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, EndPaint, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, InvalidateRect,
        MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, PAINTSTRUCT,
        DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_CONTROL, VK_ESCAPE, VK_MENU, VK_SHIFT,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetForegroundWindow,
            GetWindowLongPtrW, GWLP_USERDATA, IDC_ARROW, LoadCursorW, LWA_ALPHA, RegisterClassW,
            SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SetForegroundWindow, SetLayeredWindowAttributes,
            SetWindowLongPtrW, ShowWindow, WM_CLOSE, WM_ERASEBKGND, WM_KEYDOWN, WM_KEYUP,
            WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
        },
    },
};

const CLASS_PREBREAK: &str = "EyePausePreBreakClass";
const CLASS_GENTLE: &str = "EyePauseGentleClass";
const CLASS_OVERLAY: &str = "EyePauseOverlayClass";

const HOLD_EXIT_MS: u64 = 2_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayEvent {
    StartBreak,
    Snooze,
    Skip,
    EmergencyExit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BtnId {
    None,
    Primary,
    Secondary,
    Tertiary,
    HoldExit,
}

#[derive(Clone, Copy)]
struct RectF {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl RectF {
    fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Clone)]
struct RenderData {
    dark: bool,
    language: Language,
    phase: Phase,
    break_kind: BreakKind,
    effective_mode: BreakMode,
    lock_level: OverlayLockLevel,
    remaining_ms: u64,
    fraction: f32,
    anim_time_s: f32,
    hold_progress: f32,
    hovered: BtnId,
    pressed: BtnId,
    is_preview: bool,
}

thread_local! {
    static ACTIVE_RENDER: RefCell<Option<RenderData>> = const { RefCell::new(None) };
    static PENDING_EVENTS: RefCell<Vec<OverlayEvent>> = const { RefCell::new(Vec::new()) };
    static MOUSE_HOLDING: RefCell<bool> = const { RefCell::new(false) };
    static ESC_KEY_DOWN: RefCell<bool> = const { RefCell::new(false) };
    static CLASSES_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveKind {
    None,
    PreBreak,
    Gentle,
    OverlayLock,
}

pub struct OverlayManager {
    instance: HINSTANCE,
    kind: ActiveKind,
    hwnds: Vec<HWND>,
    anim_time_s: f32,
    hold_elapsed_ms: u64,
    is_preview: bool,
}

impl OverlayManager {
    pub fn new(instance: HINSTANCE) -> Self {
        register_classes(instance);
        Self {
            instance,
            kind: ActiveKind::None,
            hwnds: Vec::new(),
            anim_time_s: 0.0,
            hold_elapsed_ms: 0,
            is_preview: false,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.kind != ActiveKind::None && !self.hwnds.is_empty()
    }

    pub fn hwnds(&self) -> &[HWND] {
        &self.hwnds
    }

    pub fn stacked_bottom_margin(&self) -> i32 {
        match self.kind {
            ActiveKind::PreBreak => 18 + 82 + 12,
            ActiveKind::Gentle => 18 + 224 + 12,
            ActiveKind::None | ActiveKind::OverlayLock => 18,
        }
    }

    pub fn show_pre_break(&mut self, snap: &EngineSnapshot, dark: bool, is_preview: bool) {
        self.hide_all();
        self.is_preview = is_preview;
        self.kind = ActiveKind::PreBreak;
        let rect = work_area_bottom_right(420, 82, 18);
        let hwnd = create_popup(self.instance, CLASS_PREBREAK, rect, false, dark);
        if !hwnd.is_null() {
            self.hwnds.push(hwnd);
            self.sync_render_data(snap, dark, true);
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
    }

    pub fn show_gentle(&mut self, snap: &EngineSnapshot, dark: bool, is_preview: bool) {
        self.hide_all();
        self.is_preview = is_preview;
        self.kind = ActiveKind::Gentle;
        let rect = work_area_bottom_right(392, 224, 18);
        let hwnd = create_popup(self.instance, CLASS_GENTLE, rect, false, dark);
        if !hwnd.is_null() {
            self.hwnds.push(hwnd);
            self.sync_render_data(snap, dark, true);
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
    }

    pub fn show_overlay_lock(&mut self, snap: &EngineSnapshot, dark: bool, is_preview: bool) {
        self.hide_all();
        self.is_preview = is_preview;
        self.kind = ActiveKind::OverlayLock;
        self.hold_elapsed_ms = 0;

        let monitors = enum_monitors();
        let fg_mon = unsafe {
            let fg = GetForegroundWindow();
            MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY)
        };
        let mut primary_hwnd: HWND = null_mut();
        for (idx, (mon_handle, mon_rect)) in monitors.into_iter().enumerate() {
            let is_primary = mon_handle == fg_mon || (primary_hwnd.is_null() && idx == 0);
            let hwnd = create_popup(self.instance, CLASS_OVERLAY, mon_rect, true, true);
            if !hwnd.is_null() {
                unsafe {
                    SetLayeredWindowAttributes(hwnd, 0, 244, LWA_ALPHA);
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, isize::from(is_primary));
                }
                if is_primary {
                    primary_hwnd = hwnd;
                }
                self.hwnds.push(hwnd);
            }
        }
        self.sync_render_data(snap, dark, true);
        for &hwnd in &self.hwnds {
            unsafe { ShowWindow(hwnd, SW_SHOWNORMAL) };
        }
        if !primary_hwnd.is_null() {
            unsafe { SetForegroundWindow(primary_hwnd) };
        }
    }

    pub fn hide_all(&mut self) {
        for hwnd in self.hwnds.drain(..) {
            unsafe { DestroyWindow(hwnd) };
        }
        self.kind = ActiveKind::None;
        self.hold_elapsed_ms = 0;
        self.is_preview = false;
        MOUSE_HOLDING.with(|m| *m.borrow_mut() = false);
        ESC_KEY_DOWN.with(|e| *e.borrow_mut() = false);
        ACTIVE_RENDER.with(|r| *r.borrow_mut() = None);
    }

    pub fn tick_animation(
        &mut self,
        snap: &EngineSnapshot,
        dark: bool,
        dt_ms: u64,
    ) -> Vec<OverlayEvent> {
        let mut events = PENDING_EVENTS.with(|q| q.borrow_mut().drain(..).collect::<Vec<_>>());
        if !self.is_visible() {
            return events;
        }
        self.anim_time_s += dt_ms as f32 / 1000.0;

        if self.kind == ActiveKind::OverlayLock {
            // Always honor emergency escape Ctrl+Alt+Shift+E even in Strict mode
            if is_emergency_chord_down() {
                events.push(OverlayEvent::EmergencyExit);
                return events;
            }
            let allow_hold =
                snap.settings.overlay_lock_level == OverlayLockLevel::Soft || self.is_preview;
            let holding = allow_hold
                && (MOUSE_HOLDING.with(|m| *m.borrow())
                    || ESC_KEY_DOWN.with(|e| *e.borrow())
                    || unsafe { (GetAsyncKeyState(VK_ESCAPE as i32) as u16 & 0x8000) != 0 });
            if holding {
                self.hold_elapsed_ms = self.hold_elapsed_ms.saturating_add(dt_ms);
                if self.hold_elapsed_ms >= HOLD_EXIT_MS {
                    events.push(OverlayEvent::Skip);
                    return events;
                }
            } else {
                self.hold_elapsed_ms = self.hold_elapsed_ms.saturating_sub(dt_ms * 3);
            }
        }

        self.sync_render_data(snap, dark, false);
        for &hwnd in &self.hwnds {
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        events
    }

    pub fn drain_events(&self) -> Vec<OverlayEvent> {
        PENDING_EVENTS.with(|q| q.borrow_mut().drain(..).collect())
    }

    pub fn is_preview(&self) -> bool {
        self.is_preview
    }

    fn sync_render_data(&self, snap: &EngineSnapshot, dark: bool, reset_hover: bool) {
        let hold_progress = (self.hold_elapsed_ms as f32 / HOLD_EXIT_MS as f32).clamp(0.0, 1.0);
        ACTIVE_RENDER.with(|slot| {
            let (hovered, pressed) = if reset_hover {
                (BtnId::None, BtnId::None)
            } else {
                slot.borrow()
                    .as_ref()
                    .map(|r| (r.hovered, r.pressed))
                    .unwrap_or((BtnId::None, BtnId::None))
            };
            *slot.borrow_mut() = Some(RenderData {
                dark,
                language: snap.settings.language,
                phase: snap.phase,
                break_kind: snap.break_kind,
                effective_mode: snap.effective_break_mode,
                lock_level: snap.settings.overlay_lock_level,
                remaining_ms: snap.remaining_ms,
                fraction: snap.fraction,
                anim_time_s: self.anim_time_s,
                hold_progress,
                hovered,
                pressed,
                is_preview: self.is_preview,
            });
        });
    }
}

impl Drop for OverlayManager {
    fn drop(&mut self) {
        self.hide_all();
    }
}

fn is_emergency_chord_down() -> bool {
    unsafe {
        let ctrl = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
        let alt = (GetAsyncKeyState(VK_MENU as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT as i32) as u16 & 0x8000) != 0;
        let e = (GetAsyncKeyState('E' as i32) as u16 & 0x8000) != 0;
        ctrl && alt && shift && e
    }
}

fn register_classes(instance: HINSTANCE) {
    CLASSES_REGISTERED.with(|done| {
        if *done.borrow() {
            return;
        }
        *done.borrow_mut() = true;
        let cursor = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
        for (name, proc_fn) in [
            (CLASS_PREBREAK, prebreak_proc as _),
            (CLASS_GENTLE, gentle_proc as _),
            (CLASS_OVERLAY, overlay_proc as _),
        ] {
            let class_w = wide(name);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc_fn),
                hInstance: instance,
                hCursor: cursor,
                lpszClassName: class_w.as_ptr(),
                ..Default::default()
            };
            unsafe { RegisterClassW(&wc) };
        }
    });
}

pub(super) fn create_popup(
    instance: HINSTANCE,
    class_name: &str,
    rect: RECT,
    layered_focusable: bool,
    dark: bool,
) -> HWND {
    let ex_style = if layered_focusable {
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED
    } else {
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE
    };
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    let class_w = wide(class_name);
    let title_w = wide("EyePause");
    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_w.as_ptr(),
            title_w.as_ptr(),
            WS_POPUP,
            rect.left,
            rect.top,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if !hwnd.is_null() {
        apply_immersive_dark_mode(hwnd, dark);
        if !layered_focusable {
            apply_rounded_corners(hwnd);
        }
    }
    hwnd
}

fn work_area_bottom_right(dip_w: i32, dip_h: i32, dip_margin: i32) -> RECT {
    work_area_bottom_right_offset(dip_w, dip_h, dip_margin, dip_margin)
}

pub(super) fn work_area_bottom_right_offset(
    dip_w: i32,
    dip_h: i32,
    dip_margin_right: i32,
    dip_margin_bottom: i32,
) -> RECT {
    let fg = unsafe { GetForegroundWindow() };
    let mon = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(mon, &mut info) };
    let dpi = get_monitor_dpi_scale(fg);
    let w = ((dip_w as f32) * dpi).round() as i32;
    let h = ((dip_h as f32) * dpi).round() as i32;
    let mr = ((dip_margin_right as f32) * dpi).round() as i32;
    let mb = ((dip_margin_bottom as f32) * dpi).round() as i32;
    RECT {
        left: info.rcWork.right - w - mr,
        top: info.rcWork.bottom - h - mb,
        right: info.rcWork.right - mr,
        bottom: info.rcWork.bottom - mb,
    }
}

pub(super) fn get_monitor_dpi_scale(hwnd: HWND) -> f32 {
    let dpi = if hwnd.is_null() {
        96
    } else {
        unsafe { GetDpiForWindow(hwnd) }
    };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

fn enum_monitors() -> Vec<(HMONITOR, RECT)> {
    unsafe extern "system" fn cb(
        hmon: HMONITOR,
        _hdc: HDC,
        rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = unsafe { &mut *(data as *mut Vec<(HMONITOR, RECT)>) };
        list.push((hmon, unsafe { *rect }));
        1
    }
    let mut monitors: Vec<(HMONITOR, RECT)> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(cb),
            &mut monitors as *mut _ as LPARAM,
        );
    }
    monitors
}

fn format_mm_ss(ms: u64) -> String {
    let secs = ms.div_ceil(1000);
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn tip_for_time(anim_s: f32, lang: Language, is_long: bool) -> &'static str {
    let idx = ((anim_s / 6.0) as usize) % 3;
    match (lang, is_long, idx) {
        (Language::Vi, false, 0) => "Nhìn một điểm xa khoảng 6 mét và thả lỏng vai",
        (Language::Vi, false, 1) => "Chớp mắt chậm 5 lần để làm ẩm giác mạc",
        (Language::Vi, false, _) => "Hít sâu 4 giây, thở ra nhẹ nhàng 4 giây",
        (Language::Vi, true, 0) => "Đứng dậy vươn vai, đi lại nhẹ vài bước và uống nước",
        (Language::Vi, true, 1) => "Xoay nhẹ cổ và thả lỏng hai bàn tay khỏi bàn phím",
        (Language::Vi, true, _) => "Nhìn ra xa ngoài cửa sổ để mắt điều tiết tự nhiên",
        (Language::En, false, 0) => "Look at an object about 6 meters away and relax your shoulders",
        (Language::En, false, 1) => "Blink slowly 5 times to refresh your eyes",
        (Language::En, false, _) => "Breathe in gently for 4 seconds, exhale for 4 seconds",
        (Language::En, true, 0) => "Stand up, stretch your back, and grab a glass of water",
        (Language::En, true, 1) => "Roll your shoulders and rest your hands away from the desk",
        (Language::En, true, _) => "Let your gaze rest softly on the far distance",
    }
}

fn prebreak_buttons(w: f32, h: f32, s: f32) -> (RectF, RectF, RectF) {
    let bh = 30.0 * s;
    let by = (h - bh) * 0.5 - 2.0 * s;
    let close_sz = 28.0 * s;
    let now_w = 84.0 * s;
    let snooze_w = 46.0 * s;
    let gap = 7.0 * s;
    let right_pad = 12.0 * s;
    let close_r = RectF {
        x: w - right_pad - close_sz,
        y: (h - close_sz) * 0.5 - 2.0 * s,
        w: close_sz,
        h: close_sz,
    };
    let now_r = RectF {
        x: close_r.x - gap - now_w,
        y: by,
        w: now_w,
        h: bh,
    };
    let snz_r = RectF {
        x: now_r.x - gap - snooze_w,
        y: by,
        w: snooze_w,
        h: bh,
    };
    (snz_r, now_r, close_r)
}

fn gentle_buttons(w: f32, h: f32, s: f32, active: bool) -> (RectF, RectF, RectF) {
    let by = h - 50.0 * s;
    let bh = 34.0 * s;
    let pad = 20.0 * s;
    if active {
        let end_r = RectF {
            x: pad,
            y: by,
            w: w - pad * 2.0,
            h: bh,
        };
        let empty = RectF {
            x: -10.0,
            y: -10.0,
            w: 0.0,
            h: 0.0,
        };
        (end_r, empty, empty)
    } else {
        let b1 = RectF {
            x: pad,
            y: by,
            w: 132.0 * s,
            h: bh,
        };
        let b2 = RectF {
            x: b1.x + b1.w + 8.0 * s,
            y: by,
            w: 112.0 * s,
            h: bh,
        };
        let b3 = RectF {
            x: b2.x + b2.w + 8.0 * s,
            y: by,
            w: (w - pad) - (b2.x + b2.w + 8.0 * s),
            h: bh,
        };
        (b1, b2, b3)
    }
}

fn overlay_hold_button(w: f32, h: f32, s: f32) -> RectF {
    let bw = (324.0 * s).min(w - 48.0 * s);
    let bh = 44.0 * s;
    RectF {
        x: (w - bw) * 0.5,
        y: h * 0.5 + 216.0 * s,
        w: bw,
        h: bh,
    }
}

fn mouse_xy(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam as u32 & 0xffff) as i16 as f32;
    let y = ((lparam as u32 >> 16) & 0xffff) as i16 as f32;
    (x, y)
}

unsafe extern "system" fn prebreak_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let (mx, my) = mouse_xy(lparam);
            let mut rc = RECT::default();
            unsafe { GetClientRect(hwnd, &mut rc) };
            let s = get_monitor_dpi_scale(hwnd);
            let (snz, now, close) = prebreak_buttons(rc.right as f32, rc.bottom as f32, s);
            let hit = if now.contains(mx, my) {
                BtnId::Primary
            } else if snz.contains(mx, my) {
                BtnId::Secondary
            } else if close.contains(mx, my) {
                BtnId::Tertiary
            } else {
                BtnId::None
            };
            ACTIVE_RENDER.with(|slot| {
                if let Some(r) = slot.borrow_mut().as_mut()
                    && r.hovered != hit
                {
                    r.hovered = hit;
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let (mx, my) = mouse_xy(lparam);
            let mut rc = RECT::default();
            unsafe { GetClientRect(hwnd, &mut rc) };
            let s = get_monitor_dpi_scale(hwnd);
            let (snz, now, close) = prebreak_buttons(rc.right as f32, rc.bottom as f32, s);
            if now.contains(mx, my) {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(OverlayEvent::StartBreak));
            } else if snz.contains(mx, my) {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(OverlayEvent::Snooze));
            } else if close.contains(mx, my) {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(OverlayEvent::Skip));
            }
            0
        }
        WM_PAINT => {
            paint_prebreak(hwnd);
            0
        }
        WM_CLOSE => 0,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn gentle_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEMOVE => {
            let (mx, my) = mouse_xy(lparam);
            let mut rc = RECT::default();
            unsafe { GetClientRect(hwnd, &mut rc) };
            let s = get_monitor_dpi_scale(hwnd);
            ACTIVE_RENDER.with(|slot| {
                if let Some(r) = slot.borrow_mut().as_mut() {
                    let active = r.phase == Phase::BreakActive;
                    let (b1, b2, b3) = gentle_buttons(rc.right as f32, rc.bottom as f32, s, active);
                    let hit = if b1.contains(mx, my) {
                        BtnId::Primary
                    } else if b2.contains(mx, my) {
                        BtnId::Secondary
                    } else if b3.contains(mx, my) {
                        BtnId::Tertiary
                    } else {
                        BtnId::None
                    };
                    if r.hovered != hit {
                        r.hovered = hit;
                        unsafe { InvalidateRect(hwnd, null(), 0) };
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let (mx, my) = mouse_xy(lparam);
            let mut rc = RECT::default();
            unsafe { GetClientRect(hwnd, &mut rc) };
            let s = get_monitor_dpi_scale(hwnd);
            let active = ACTIVE_RENDER
                .with(|slot| slot.borrow().as_ref().is_some_and(|r| r.phase == Phase::BreakActive));
            let (b1, b2, b3) = gentle_buttons(rc.right as f32, rc.bottom as f32, s, active);
            if b1.contains(mx, my) {
                let ev = if active {
                    OverlayEvent::Skip
                } else {
                    OverlayEvent::StartBreak
                };
                PENDING_EVENTS.with(|q| q.borrow_mut().push(ev));
            } else if b2.contains(mx, my) {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(OverlayEvent::Snooze));
            } else if b3.contains(mx, my) {
                PENDING_EVENTS.with(|q| q.borrow_mut().push(OverlayEvent::Skip));
            }
            0
        }
        WM_PAINT => {
            paint_gentle(hwnd);
            0
        }
        WM_CLOSE => 0,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_KEYDOWN => {
            if wparam as u16 == VK_ESCAPE {
                ESC_KEY_DOWN.with(|e| *e.borrow_mut() = true);
            }
            0
        }
        WM_KEYUP => {
            if wparam as u16 == VK_ESCAPE {
                ESC_KEY_DOWN.with(|e| *e.borrow_mut() = false);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let is_primary = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 };
            if is_primary {
                let (mx, my) = mouse_xy(lparam);
                let mut rc = RECT::default();
                unsafe { GetClientRect(hwnd, &mut rc) };
                let s = get_monitor_dpi_scale(hwnd);
                let btn = overlay_hold_button(rc.right as f32, rc.bottom as f32, s);
                if btn.contains(mx, my) {
                    MOUSE_HOLDING.with(|m| *m.borrow_mut() = true);
                }
            }
            0
        }
        WM_LBUTTONUP => {
            MOUSE_HOLDING.with(|m| *m.borrow_mut() = false);
            0
        }
        WM_MOUSEMOVE => {
            let is_primary = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 };
            if is_primary {
                let (mx, my) = mouse_xy(lparam);
                let mut rc = RECT::default();
                unsafe { GetClientRect(hwnd, &mut rc) };
                let s = get_monitor_dpi_scale(hwnd);
                let btn = overlay_hold_button(rc.right as f32, rc.bottom as f32, s);
                let hit = if btn.contains(mx, my) {
                    BtnId::HoldExit
                } else {
                    BtnId::None
                };
                ACTIVE_RENDER.with(|slot| {
                    if let Some(r) = slot.borrow_mut().as_mut()
                        && r.hovered != hit
                    {
                        r.hovered = hit;
                    }
                });
            }
            0
        }
        WM_PAINT => {
            paint_overlay(hwnd);
            0
        }
        WM_CLOSE => 0,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint_prebreak(hwnd: HWND) {
    let data = ACTIVE_RENDER.with(|s| s.borrow().clone());
    let Some(r) = data else { return };
    let mut ps = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(hwnd, &mut ps) };
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (w, h) = (rc.right, rc.bottom);
    let s = get_monitor_dpi_scale(hwnd);

    if let Some(mut surf) = Surface::new(dc, w, h) {
        let bg = if r.dark {
            Rgba::hex(0x1C2824)
        } else {
            Rgba::hex(0xFFFFFF)
        };
        let border = if r.dark {
            Rgba::hex(0x364E44)
        } else {
            Rgba::hex(0xCBD9D0)
        };
        let ink = if r.dark {
            Rgba::hex(0xEDF6F0)
        } else {
            Rgba::hex(0x172A22)
        };
        let muted = if r.dark {
            Rgba::hex(0x9DB8AA)
        } else {
            Rgba::hex(0x4E655B)
        };
        let accent = if r.dark {
            Rgba::hex(0x88DCB4)
        } else {
            Rgba::hex(0x21624D)
        };
        let accent_text = if r.dark {
            Rgba::hex(0x12201B)
        } else {
            Rgba::hex(0xFFFFFF)
        };
        let track = if r.dark {
            Rgba::hex(0x2A3B34)
        } else {
            Rgba::hex(0xE1EBE4)
        };

        surf.clear(bg);
        surf.stroke_rounded_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, 10.0 * s, 1.2 * s, border);
        surf.draw_eyepause_glyph(28.0 * s, h as f32 * 0.5 - 2.0 * s, 26.0 * s, accent);

        let secs = r.remaining_ms.div_ceil(1000);
        let is_lock = matches!(r.effective_mode, BreakMode::OverlayLock | BreakMode::OsLock);
        let title = match (r.language, is_lock) {
            (Language::Vi, true) => format!("Khóa nghỉ mắt sau {secs}s"),
            (Language::Vi, false) => format!("Nghỉ mắt sau {secs}s"),
            (Language::En, true) => format!("Break lock in {secs}s"),
            (Language::En, false) => format!("Eye break in {secs}s"),
        };
        let sub = match r.language {
            Language::Vi => "Bấm × để tắt · Tự chạy khi hết giờ",
            Language::En => "Click × to dismiss · Auto-starts at 0s",
        };
        surf.draw_text(
            (50.0 * s) as i32,
            (16.0 * s) as i32,
            (w as f32 - 196.0 * s) as i32,
            (40.0 * s) as i32,
            &title,
            (14.5 * s) as i32,
            650,
            ink,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        surf.draw_text(
            (50.0 * s) as i32,
            (38.0 * s) as i32,
            (w as f32 - 196.0 * s) as i32,
            (58.0 * s) as i32,
            sub,
            (11.0 * s) as i32,
            400,
            muted,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let (snz, now, close) = prebreak_buttons(w as f32, h as f32, s);
        let snz_bg = if r.hovered == BtnId::Secondary { track } else { bg };
        surf.fill_rounded_rect(snz.x, snz.y, snz.w, snz.h, snz.h * 0.5, snz_bg);
        surf.stroke_rounded_rect(snz.x, snz.y, snz.w, snz.h, snz.h * 0.5, 1.0 * s, border);
        surf.draw_text(
            snz.x as i32,
            snz.y as i32,
            (snz.x + snz.w) as i32,
            (snz.y + snz.h) as i32,
            "+5p",
            (12.0 * s) as i32,
            600,
            ink,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let now_bg = if r.hovered == BtnId::Primary {
            accent.with_alpha(230)
        } else {
            accent
        };
        surf.fill_rounded_rect(now.x, now.y, now.w, now.h, now.h * 0.5, now_bg);
        let now_label = match r.language {
            Language::Vi => "Nghỉ ngay",
            Language::En => "Rest now",
        };
        surf.draw_text(
            now.x as i32,
            now.y as i32,
            (now.x + now.w) as i32,
            (now.y + now.h) as i32,
            now_label,
            (12.0 * s) as i32,
            650,
            accent_text,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Quick dismiss circular × button
        let close_bg = if r.hovered == BtnId::Tertiary { track } else { bg };
        surf.fill_circle(
            close.x + close.w * 0.5,
            close.y + close.h * 0.5,
            close.w * 0.5,
            close_bg,
        );
        surf.stroke_rounded_rect(close.x, close.y, close.w, close.h, close.w * 0.5, 1.0 * s, border);
        surf.draw_text(
            close.x as i32,
            close.y as i32 - (1.0 * s) as i32,
            (close.x + close.w) as i32,
            (close.y + close.h) as i32,
            "×",
            (17.0 * s) as i32,
            500,
            if r.hovered == BtnId::Tertiary { ink } else { muted },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Smooth bottom progress bar
        let bar_h = 4.0 * s;
        surf.fill_rounded_rect(0.0, h as f32 - bar_h, w as f32, bar_h, 0.0, track);
        surf.fill_rounded_rect(
            0.0,
            h as f32 - bar_h,
            w as f32 * r.fraction.clamp(0.0, 1.0),
            bar_h,
            bar_h * 0.5,
            accent,
        );

        surf.present(dc);
    }
    unsafe { EndPaint(hwnd, &ps) };
}

fn paint_gentle(hwnd: HWND) {
    let data = ACTIVE_RENDER.with(|s| s.borrow().clone());
    let Some(r) = data else { return };
    let mut ps = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(hwnd, &mut ps) };
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (w, h) = (rc.right, rc.bottom);
    let s = get_monitor_dpi_scale(hwnd);

    if let Some(mut surf) = Surface::new(dc, w, h) {
        let bg = if r.dark {
            Rgba::hex(0x18231F)
        } else {
            Rgba::hex(0xF6F9F5)
        };
        let border = if r.dark {
            Rgba::hex(0x354C42)
        } else {
            Rgba::hex(0xC9D8CE)
        };
        let ink = if r.dark {
            Rgba::hex(0xEDF6F0)
        } else {
            Rgba::hex(0x172A22)
        };
        let muted = if r.dark {
            Rgba::hex(0x9DB8AA)
        } else {
            Rgba::hex(0x4E655B)
        };
        let accent = if r.dark {
            Rgba::hex(0x88DCB4)
        } else {
            Rgba::hex(0x21624D)
        };
        let accent_text = if r.dark {
            Rgba::hex(0x12201B)
        } else {
            Rgba::hex(0xFFFFFF)
        };
        let track = if r.dark {
            Rgba::hex(0x2C3F37)
        } else {
            Rgba::hex(0xDCE8DF)
        };
        let active = r.phase == Phase::BreakActive;

        surf.clear(bg);
        surf.stroke_rounded_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, 12.0 * s, 1.3 * s, border);

        // Top subtle badge
        let badge = match (r.language, r.break_kind, active) {
            (Language::Vi, BreakKind::Long, false) => "ĐẾN GIỜ NGHỈ DÀI",
            (Language::Vi, BreakKind::Long, true) => "ĐANG NGHỈ DÀI",
            (Language::Vi, BreakKind::Short, false) => "QUY TẮC 20-20-20",
            (Language::Vi, BreakKind::Short, true) => "ĐANG THƯ GIÃN MẮT",
            (Language::En, BreakKind::Long, false) => "LONG BREAK DUE",
            (Language::En, BreakKind::Long, true) => "LONG BREAK ACTIVE",
            (Language::En, BreakKind::Short, false) => "20-20-20 RULE",
            (Language::En, BreakKind::Short, true) => "RESTING YOUR EYES",
        };
        surf.draw_eyepause_glyph(30.0 * s, 26.0 * s, 18.0 * s, accent);
        surf.draw_text(
            (46.0 * s) as i32,
            (16.0 * s) as i32,
            (w as f32 - 20.0 * s) as i32,
            (36.0 * s) as i32,
            badge,
            (11.0 * s) as i32,
            700,
            accent,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Left anti-aliased countdown ring
        let cx = 74.0 * s;
        let cy = 104.0 * s;
        let rr = 44.0 * s;
        surf.draw_ring_arc(cx, cy, rr, 6.5 * s, -90.0, 360.0, track);
        surf.draw_ring_arc(cx, cy, rr, 6.5 * s, -90.0, 360.0 * r.fraction.max(0.02), accent);
        let time_str = format_mm_ss(r.remaining_ms);
        surf.draw_text(
            (cx - 42.0 * s) as i32,
            (cy - 18.0 * s) as i32,
            (cx + 42.0 * s) as i32,
            (cy + 18.0 * s) as i32,
            &time_str,
            (22.0 * s) as i32,
            700,
            ink,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Right copy
        let title = match (r.language, active) {
            (Language::Vi, false) => "Đến giờ nghỉ mắt rồi",
            (Language::Vi, true) => "Hãy nhìn ra xa nhé",
            (Language::En, false) => "Time for an eye break",
            (Language::En, true) => "Softly gaze far away",
        };
        let tip = tip_for_time(r.anim_time_s, r.language, r.break_kind == BreakKind::Long);
        surf.draw_text(
            (138.0 * s) as i32,
            (66.0 * s) as i32,
            (w as f32 - 20.0 * s) as i32,
            (96.0 * s) as i32,
            title,
            (19.0 * s) as i32,
            700,
            ink,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        surf.draw_text(
            (138.0 * s) as i32,
            (98.0 * s) as i32,
            (w as f32 - 20.0 * s) as i32,
            (148.0 * s) as i32,
            tip,
            (13.0 * s) as i32,
            400,
            muted,
            DT_LEFT | DT_WORDBREAK,
        );

        // Buttons
        let (b1, b2, b3) = gentle_buttons(w as f32, h as f32, s, active);
        let b1_bg = if r.hovered == BtnId::Primary {
            accent.with_alpha(230)
        } else {
            accent
        };
        surf.fill_rounded_rect(b1.x, b1.y, b1.w, b1.h, b1.h * 0.5, b1_bg);
        let l1 = match (r.language, active) {
            (Language::Vi, false) => "Bắt đầu nghỉ",
            (Language::Vi, true) => "Kết thúc sớm",
            (Language::En, false) => "Start break",
            (Language::En, true) => "End early",
        };
        surf.draw_text(
            b1.x as i32,
            b1.y as i32,
            (b1.x + b1.w) as i32,
            (b1.y + b1.h) as i32,
            l1,
            (13.0 * s) as i32,
            650,
            accent_text,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        if !active {
            let b2_bg = if r.hovered == BtnId::Secondary { track } else { bg };
            surf.fill_rounded_rect(b2.x, b2.y, b2.w, b2.h, b2.h * 0.5, b2_bg);
            surf.stroke_rounded_rect(b2.x, b2.y, b2.w, b2.h, b2.h * 0.5, 1.0 * s, border);
            let l2 = match r.language {
                Language::Vi => "Để sau 5p",
                Language::En => "Snooze 5m",
            };
            surf.draw_text(
                b2.x as i32,
                b2.y as i32,
                (b2.x + b2.w) as i32,
                (b2.y + b2.h) as i32,
                l2,
                (12.5 * s) as i32,
                600,
                ink,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            let b3_bg = if r.hovered == BtnId::Tertiary {
                track
            } else {
                bg
            };
            surf.fill_rounded_rect(b3.x, b3.y, b3.w, b3.h, b3.h * 0.5, b3_bg);
            let l3 = match r.language {
                Language::Vi => "Bỏ qua",
                Language::En => "Skip",
            };
            surf.draw_text(
                b3.x as i32,
                b3.y as i32,
                (b3.x + b3.w) as i32,
                (b3.y + b3.h) as i32,
                l3,
                (12.5 * s) as i32,
                500,
                muted,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        surf.present(dc);
    }
    unsafe { EndPaint(hwnd, &ps) };
}

fn paint_overlay(hwnd: HWND) {
    let data = ACTIVE_RENDER.with(|s| s.borrow().clone());
    let Some(r) = data else { return };
    let is_primary = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 };
    let mut ps = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(hwnd, &mut ps) };
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (w, h) = (rc.right, rc.bottom);
    let s = get_monitor_dpi_scale(hwnd);

    if let Some(mut surf) = Surface::new(dc, w, h) {
        let backdrop = Rgba::hex(0x0D1613);
        let ink = Rgba::hex(0xEDF7F1);
        let muted = Rgba::hex(0x9CB8AA);
        let accent = Rgba::hex(0x88E2B6);
        let track = Rgba::hex(0x22362E);
        let pill_bg = Rgba::hex(0x162620);
        let pill_border = Rgba::hex(0x355346);

        surf.clear(backdrop);

        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let time_str = format_mm_ss(r.remaining_ms);

        if is_primary {
            // Soft breathing halo around ring
            let breath = (r.anim_time_s * 1.4).sin() * 0.5 + 0.5;
            let halo_r = (142.0 + breath * 22.0) * s;
            let halo_a = (16.0 + breath * 20.0) as u8;
            surf.fill_circle(cx, cy - 10.0 * s, halo_r, accent.with_alpha(halo_a));

            // Badge
            let badge = match (r.language, r.break_kind, r.is_preview) {
                (Language::Vi, _, true) => "XEM THỬ KHÓA MÀN HÌNH NGHỈ MẮT",
                (Language::Vi, BreakKind::Long, false) => "NGHỈ DÀI · ĐỨNG DẬY VẬN ĐỘNG",
                (Language::Vi, BreakKind::Short, false) => "NGHỈ MẮT · QUY TẮC 20-20-20",
                (Language::En, _, true) => "PREVIEW · FULLSCREEN BREAK LOCK",
                (Language::En, BreakKind::Long, false) => "LONG BREAK · STRETCH & HYDRATE",
                (Language::En, BreakKind::Short, false) => "EYE BREAK · 20-20-20 RULE",
            };
            surf.draw_eyepause_glyph(cx, cy - 196.0 * s, 28.0 * s, accent);
            surf.draw_text(
                0,
                (cy - 172.0 * s) as i32,
                w,
                (cy - 144.0 * s) as i32,
                badge,
                (13.0 * s) as i32,
                700,
                accent,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Large anti-aliased countdown ring
            let ring_r = 114.0 * s;
            let ring_y = cy - 10.0 * s;
            surf.draw_ring_arc(cx, ring_y, ring_r, 10.0 * s, -90.0, 360.0, track);
            surf.draw_ring_arc(
                cx,
                ring_y,
                ring_r,
                10.0 * s,
                -90.0,
                360.0 * r.fraction.max(0.015),
                accent,
            );
            surf.draw_text(
                (cx - 105.0 * s) as i32,
                (ring_y - 44.0 * s) as i32,
                (cx + 105.0 * s) as i32,
                (ring_y + 44.0 * s) as i32,
                &time_str,
                (56.0 * s) as i32,
                700,
                ink,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Eye-care micro tip
            let tip = tip_for_time(r.anim_time_s, r.language, r.break_kind == BreakKind::Long);
            surf.draw_text(
                (40.0 * s) as i32,
                (cy + 136.0 * s) as i32,
                (w as f32 - 40.0 * s) as i32,
                (cy + 190.0 * s) as i32,
                tip,
                (20.0 * s) as i32,
                500,
                ink,
                DT_CENTER | DT_WORDBREAK,
            );

            // Hold-to-exit pill (Soft mode or preview) OR Strict notice
            let allow_hold = r.lock_level == OverlayLockLevel::Soft || r.is_preview;
            if allow_hold {
                let btn = overlay_hold_button(w as f32, h as f32, s);
                surf.fill_rounded_rect(btn.x, btn.y, btn.w, btn.h, btn.h * 0.5, pill_bg);
                if r.hold_progress > 0.01 {
                    surf.fill_rounded_rect(
                        btn.x,
                        btn.y,
                        btn.w * r.hold_progress.clamp(0.0, 1.0),
                        btn.h,
                        btn.h * 0.5,
                        accent.with_alpha(90),
                    );
                }
                surf.stroke_rounded_rect(
                    btn.x,
                    btn.y,
                    btn.w,
                    btn.h,
                    btn.h * 0.5,
                    1.2 * s,
                    if r.hovered == BtnId::HoldExit || r.hold_progress > 0.01 {
                        accent
                    } else {
                        pill_border
                    },
                );
                let hold_text = match r.language {
                    Language::Vi => "Giữ Esc hoặc giữ nút 2,5 giây để thoát",
                    Language::En => "Hold Esc or press & hold 2.5s to exit",
                };
                surf.draw_text(
                    btn.x as i32,
                    btn.y as i32,
                    (btn.x + btn.w) as i32,
                    (btn.y + btn.h) as i32,
                    hold_text,
                    (13.5 * s) as i32,
                    500,
                    if r.hold_progress > 0.01 { ink } else { muted },
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            } else {
                let strict_msg = match r.language {
                    Language::Vi => "Chế độ khóa nghiêm ngặt · Sẽ tự mở khi hết giờ",
                    Language::En => "Strict lock active · Unlocks automatically when finished",
                };
                surf.draw_text(
                    0,
                    (cy + 216.0 * s) as i32,
                    w,
                    (cy + 252.0 * s) as i32,
                    strict_msg,
                    (13.5 * s) as i32,
                    500,
                    muted,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
        } else {
            // Secondary monitor: calm dimmed reminder
            surf.draw_eyepause_glyph(cx, cy - 60.0 * s, 32.0 * s, accent.with_alpha(190));
            surf.draw_text(
                0,
                (cy - 18.0 * s) as i32,
                w,
                (cy + 40.0 * s) as i32,
                &time_str,
                (44.0 * s) as i32,
                600,
                ink.with_alpha(200),
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let sub = match r.language {
                Language::Vi => "EyePause · Đang nghỉ mắt",
                Language::En => "EyePause · Eye break in progress",
            };
            surf.draw_text(
                0,
                (cy + 48.0 * s) as i32,
                w,
                (cy + 78.0 * s) as i32,
                sub,
                (14.0 * s) as i32,
                500,
                muted,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        surf.present(dc);
    }
    unsafe { EndPaint(hwnd, &ps) };
}
