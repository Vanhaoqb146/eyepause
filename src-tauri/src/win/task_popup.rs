use super::canvas::{Rgba, Surface};
use super::overlay::{create_popup, get_monitor_dpi_scale, work_area_bottom_right_offset};
use super::wide;
use eyepause_core::{ActiveTaskPopup, Language};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, EndPaint,
        InvalidateRect, PAINTSTRUCT,
    },
    UI::WindowsAndMessaging::{
        DefWindowProcW, DestroyWindow, GetClientRect, IDC_ARROW, LoadCursorW, RegisterClassW,
        SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, ShowWindow, WM_CLOSE,
        WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW,
    },
};

const CLASS_TASK_REMINDER: &str = "EyePauseTaskReminderClass";
const CARD_W_DIP: i32 = 392;
const CARD_H_DIP: i32 = 174;
const RIGHT_MARGIN_DIP: i32 = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskPopupEvent {
    Complete(u64),
    Snooze(u64, u32),
    Dismiss(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BtnId {
    None,
    Complete,
    Snooze,
    Dismiss,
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
struct TaskRenderData {
    task: ActiveTaskPopup,
    language: Language,
    dark: bool,
    hovered: BtnId,
}

thread_local! {
    static ACTIVE_TASK: RefCell<Option<TaskRenderData>> = const { RefCell::new(None) };
    static TASK_EVENTS: RefCell<Vec<TaskPopupEvent>> = const { RefCell::new(Vec::new()) };
    static CLASS_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
}

pub struct TaskPopupWindow {
    instance: HINSTANCE,
    hwnd: HWND,
    last_bottom_margin_dip: i32,
    last_task_key: Option<(u64, i64, u32, bool, Language)>,
}

impl TaskPopupWindow {
    pub fn new(instance: HINSTANCE) -> Self {
        register_class(instance);
        Self {
            instance,
            hwnd: null_mut(),
            last_bottom_margin_dip: 18,
            last_task_key: None,
        }
    }

    pub fn hwnd(&self) -> Option<HWND> {
        if self.hwnd.is_null() {
            None
        } else {
            Some(self.hwnd)
        }
    }

    pub fn show_or_update(
        &mut self,
        task: &ActiveTaskPopup,
        language: Language,
        dark: bool,
        bottom_margin_dip: i32,
    ) {
        let key = (
            task.id,
            task.due_epoch_ms,
            task.late_minutes,
            dark,
            language,
        );
        if self.hwnd.is_null() {
            let rect = work_area_bottom_right_offset(
                CARD_W_DIP,
                CARD_H_DIP,
                RIGHT_MARGIN_DIP,
                bottom_margin_dip,
            );
            let hwnd = create_popup(self.instance, CLASS_TASK_REMINDER, rect, false, dark);
            if hwnd.is_null() {
                return;
            }
            self.hwnd = hwnd;
            self.last_bottom_margin_dip = bottom_margin_dip;
            self.sync_data(task, language, dark, true);
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            self.last_task_key = Some(key);
            return;
        }

        if self.last_bottom_margin_dip != bottom_margin_dip {
            self.reposition(bottom_margin_dip);
        }
        if self.last_task_key.as_ref() != Some(&key) {
            let reset_hover = self
                .last_task_key
                .as_ref()
                .is_none_or(|prev| prev.0 != task.id);
            self.sync_data(task, language, dark, reset_hover);
            unsafe { InvalidateRect(self.hwnd, null(), 0) };
            self.last_task_key = Some(key);
        }
    }

    pub fn reposition(&mut self, bottom_margin_dip: i32) {
        self.last_bottom_margin_dip = bottom_margin_dip;
        if self.hwnd.is_null() {
            return;
        }
        let rect = work_area_bottom_right_offset(
            CARD_W_DIP,
            CARD_H_DIP,
            RIGHT_MARGIN_DIP,
            bottom_margin_dip,
        );
        unsafe {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }

    pub fn hide(&mut self) {
        if !self.hwnd.is_null() {
            unsafe { DestroyWindow(self.hwnd) };
            self.hwnd = null_mut();
        }
        self.last_task_key = None;
        ACTIVE_TASK.with(|slot| *slot.borrow_mut() = None);
    }

    pub fn drain_events(&self) -> Vec<TaskPopupEvent> {
        TASK_EVENTS.with(|q| q.borrow_mut().drain(..).collect())
    }

    fn sync_data(&self, task: &ActiveTaskPopup, language: Language, dark: bool, reset_hover: bool) {
        ACTIVE_TASK.with(|slot| {
            let hovered = if reset_hover {
                BtnId::None
            } else {
                slot.borrow().as_ref().map(|r| r.hovered).unwrap_or(BtnId::None)
            };
            *slot.borrow_mut() = Some(TaskRenderData {
                task: task.clone(),
                language,
                dark,
                hovered,
            });
        });
    }
}

impl Drop for TaskPopupWindow {
    fn drop(&mut self) {
        self.hide();
    }
}

fn register_class(instance: HINSTANCE) {
    CLASS_REGISTERED.with(|done| {
        if *done.borrow() {
            return;
        }
        *done.borrow_mut() = true;
        let cursor = unsafe { LoadCursorW(null_mut(), IDC_ARROW) };
        let class_w = wide(CLASS_TASK_REMINDER);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(task_popup_proc),
            hInstance: instance,
            hCursor: cursor,
            lpszClassName: class_w.as_ptr(),
            ..Default::default()
        };
        unsafe { RegisterClassW(&wc) };
    });
}

fn task_buttons(w: f32, h: f32, s: f32) -> (RectF, RectF, RectF) {
    let by = h - 48.0 * s;
    let bh = 32.0 * s;
    let pad = 18.0 * s;
    let gap = 8.0 * s;
    let b1 = RectF {
        x: pad,
        y: by,
        w: 124.0 * s,
        h: bh,
    };
    let b2 = RectF {
        x: b1.x + b1.w + gap,
        y: by,
        w: 112.0 * s,
        h: bh,
    };
    let b3 = RectF {
        x: b2.x + b2.w + gap,
        y: by,
        w: (w - pad) - (b2.x + b2.w + gap),
        h: bh,
    };
    (b1, b2, b3)
}

fn mouse_xy(lparam: LPARAM) -> (f32, f32) {
    let x = (lparam as u32 & 0xffff) as i16 as f32;
    let y = ((lparam as u32 >> 16) & 0xffff) as i16 as f32;
    (x, y)
}

unsafe extern "system" fn task_popup_proc(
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
            let (b1, b2, b3) = task_buttons(rc.right as f32, rc.bottom as f32, s);
            let hit = if b1.contains(mx, my) {
                BtnId::Complete
            } else if b2.contains(mx, my) {
                BtnId::Snooze
            } else if b3.contains(mx, my) {
                BtnId::Dismiss
            } else {
                BtnId::None
            };
            ACTIVE_TASK.with(|slot| {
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
            let (b1, b2, b3) = task_buttons(rc.right as f32, rc.bottom as f32, s);
            let task_id = ACTIVE_TASK.with(|slot| slot.borrow().as_ref().map(|r| r.task.id));
            if let Some(id) = task_id {
                if b1.contains(mx, my) {
                    TASK_EVENTS.with(|q| q.borrow_mut().push(TaskPopupEvent::Complete(id)));
                } else if b2.contains(mx, my) {
                    TASK_EVENTS.with(|q| q.borrow_mut().push(TaskPopupEvent::Snooze(id, 5)));
                } else if b3.contains(mx, my) {
                    TASK_EVENTS.with(|q| q.borrow_mut().push(TaskPopupEvent::Dismiss(id)));
                }
            }
            0
        }
        WM_PAINT => {
            paint_task_popup(hwnd);
            0
        }
        WM_CLOSE => 0,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn format_due_time(due_epoch_ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(due_epoch_ms)
        .map(|dt| dt.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_owned())
}

fn paint_task_popup(hwnd: HWND) {
    let data = ACTIVE_TASK.with(|s| s.borrow().clone());
    let Some(r) = data else { return };
    let mut ps = PAINTSTRUCT::default();
    let dc = unsafe { BeginPaint(hwnd, &mut ps) };
    let mut rc = RECT::default();
    unsafe { GetClientRect(hwnd, &mut rc) };
    let (w, h) = (rc.right, rc.bottom);
    let s = get_monitor_dpi_scale(hwnd);

    if let Some(mut surf) = Surface::new(dc, w, h) {
        let bg = if r.dark {
            Rgba::hex(0x1D2523)
        } else {
            Rgba::hex(0xFFFCF7)
        };
        let border = if r.dark {
            Rgba::hex(0x473D2B)
        } else {
            Rgba::hex(0xE2D3B8)
        };
        let ink = if r.dark {
            Rgba::hex(0xF3F2EC)
        } else {
            Rgba::hex(0x1E2421)
        };
        let muted = if r.dark {
            Rgba::hex(0xA6AEA8)
        } else {
            Rgba::hex(0x5E6761)
        };
        let warn = if r.dark {
            Rgba::hex(0xE7B26B)
        } else {
            Rgba::hex(0xA86314)
        };
        let warn_soft = if r.dark {
            Rgba::hex(0x362C1E)
        } else {
            Rgba::hex(0xF9EEDB)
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
            Rgba::hex(0x2B3733)
        } else {
            Rgba::hex(0xEDE8DE)
        };

        surf.clear(bg);
        surf.stroke_rounded_rect(0.5, 0.5, w as f32 - 1.0, h as f32 - 1.0, 12.0 * s, 1.3 * s, border);

        // Top badge + due/late label
        let badge_w = 92.0 * s;
        let badge_h = 22.0 * s;
        surf.fill_rounded_rect(18.0 * s, 15.0 * s, badge_w, badge_h, badge_h * 0.5, warn_soft);
        let badge = match r.language {
            Language::Vi => "NHẮC VIỆC",
            Language::En => "REMINDER",
        };
        surf.draw_text(
            (18.0 * s) as i32,
            (15.0 * s) as i32,
            (18.0 * s + badge_w) as i32,
            (15.0 * s + badge_h) as i32,
            badge,
            (10.5 * s) as i32,
            700,
            warn,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let due_hm = format_due_time(r.task.due_epoch_ms);
        let meta = match (r.language, r.task.late_minutes) {
            (Language::Vi, 0) => format!("Đúng giờ · {due_hm}"),
            (Language::Vi, m) => format!("Quá giờ {m} phút · {due_hm}"),
            (Language::En, 0) => format!("Due now · {due_hm}"),
            (Language::En, m) => format!("{m}m overdue · {due_hm}"),
        };
        surf.draw_text(
            (118.0 * s) as i32,
            (15.0 * s) as i32,
            (w as f32 - 18.0 * s) as i32,
            (15.0 * s + badge_h) as i32,
            &meta,
            (11.5 * s) as i32,
            500,
            if r.task.late_minutes > 0 { warn } else { muted },
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Task title (bold, wrapped up to 2-3 lines)
        surf.draw_text(
            (18.0 * s) as i32,
            (48.0 * s) as i32,
            (w as f32 - 18.0 * s) as i32,
            (114.0 * s) as i32,
            &r.task.title,
            (18.0 * s) as i32,
            650,
            ink,
            DT_LEFT | DT_WORDBREAK,
        );

        // Action buttons
        let (b1, b2, b3) = task_buttons(w as f32, h as f32, s);
        let b1_bg = if r.hovered == BtnId::Complete {
            accent.with_alpha(230)
        } else {
            accent
        };
        surf.fill_rounded_rect(b1.x, b1.y, b1.w, b1.h, b1.h * 0.5, b1_bg);
        surf.draw_text(
            b1.x as i32,
            b1.y as i32,
            (b1.x + b1.w) as i32,
            (b1.y + b1.h) as i32,
            if r.language == Language::Vi { "Đã xong" } else { "Done" },
            (12.5 * s) as i32,
            650,
            accent_text,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let b2_bg = if r.hovered == BtnId::Snooze { track } else { bg };
        surf.fill_rounded_rect(b2.x, b2.y, b2.w, b2.h, b2.h * 0.5, b2_bg);
        surf.stroke_rounded_rect(b2.x, b2.y, b2.w, b2.h, b2.h * 0.5, 1.0 * s, border);
        surf.draw_text(
            b2.x as i32,
            b2.y as i32,
            (b2.x + b2.w) as i32,
            (b2.y + b2.h) as i32,
            if r.language == Language::Vi { "Hoãn 5p" } else { "Snooze 5m" },
            (12.0 * s) as i32,
            600,
            ink,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let b3_bg = if r.hovered == BtnId::Dismiss { track } else { bg };
        surf.fill_rounded_rect(b3.x, b3.y, b3.w, b3.h, b3.h * 0.5, b3_bg);
        surf.draw_text(
            b3.x as i32,
            b3.y as i32,
            (b3.x + b3.w) as i32,
            (b3.y + b3.h) as i32,
            if r.language == Language::Vi { "Bỏ qua" } else { "Dismiss" },
            (12.0 * s) as i32,
            500,
            muted,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        surf.present(dc);
    }
    unsafe { EndPaint(hwnd, &ps) };
}
