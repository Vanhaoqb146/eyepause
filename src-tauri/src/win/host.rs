use super::{
    activity,
    audio::AudioPlayer,
    autostart,
    overlay::{OverlayEvent, OverlayManager},
    task_popup::{TaskPopupEvent, TaskPopupWindow},
    tray::{self, TRAY_MESSAGE, TrayIcon, TrayMenuAction},
    wide,
};
use eyepause_core::{
    BreakMode, Command, Engine, EngineEffect, EngineSnapshot, SoundPreset, Storage, ThemeMode,
};
use std::cell::{Cell, RefCell};
use std::io;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
            WTSUnRegisterSessionNotification,
        },
        Threading::CreateMutexW,
    },
    UI::{
        Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey},
        Shell::NIN_SELECT,
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, FindWindowW, GetWindowLongPtrW, GWLP_USERDATA, KillTimer,
            PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PostMessageW,
            RegisterClassW, RegisterWindowMessageW, SetTimer, SetWindowLongPtrW, WM_APP,
            WM_CONTEXTMENU, WM_HOTKEY, WM_LBUTTONDBLCLK, WM_POWERBROADCAST,
            WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_OVERLAPPED,
            WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT,
            WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
        },
    },
};

const HOST_CLASS: &str = "EyePauseHostClass";
const HOST_TITLE: &str = "EyePauseHostWindow";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\EyePause.SingleInstance.v1";

pub const HOST_MSG_OPEN: u32 = WM_APP + 50;

const TIMER_STEADY_ID: usize = 1;
const TIMER_ANIM_ID: usize = 2;

const HOTKEY_BREAK_NOW: i32 = 1001;
const HOTKEY_TOGGLE_PAUSE: i32 = 1002;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

#[derive(Clone, Debug)]
pub enum HostCallbackEvent {
    OpenDashboard(&'static str /* tab: "timer" | "reminders" | "settings" */),
    SnapshotChanged(Box<EngineSnapshot>),
    Quit,
}

pub struct HostCore {
    pub storage: Storage,
    pub engine: RefCell<Engine>,
    settings_read_only: bool,
    stats_read_only: bool,
    reminders_read_only: bool,
    overlay: RefCell<OverlayManager>,
    task_popup: RefCell<TaskPopupWindow>,
    audio: RefCell<AudioPlayer>,
    tray: RefCell<TrayIcon>,
    locked: RefCell<bool>,
    disconnected: Cell<bool>,
    sleeping: RefCell<bool>,
    wts_registered: bool,
    hotkeys_registered: RefCell<bool>,
    anim_timer_active: RefCell<bool>,
    menu_open: Cell<bool>,
    hwnd: HWND,
    preview_ticks_left: RefCell<u32>,
    callback: Box<dyn Fn(HostCallbackEvent)>,
}

impl HostCore {
    pub fn current_snapshot(&self) -> EngineSnapshot {
        self.engine.borrow().snapshot(None)
    }

    pub fn is_ui_dark(&self) -> bool {
        match self.engine.borrow().settings().theme {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => !activity::apps_use_light_theme(),
        }
    }

    pub fn run_command(&self, cmd: Command) -> EngineSnapshot {
        if (self.settings_read_only
            && matches!(&cmd, Command::UpdateSettings(_) | Command::CompleteOnboarding(_)))
            || (self.stats_read_only && matches!(&cmd, Command::ClearStats))
        {
            return self.current_snapshot();
        }
        let mut own = self.overlay.borrow().hwnds().to_vec();
        if let Some(th) = self.task_popup.borrow().hwnd() {
            own.push(th);
        }
        let signals = activity::sample_signals(
            *self.locked.borrow(),
            self.disconnected.get(),
            *self.sleeping.borrow(),
            &own,
        );
        let now_awake = activity::awake_ms();
        let effects = self.engine.borrow_mut().handle(cmd, now_awake, signals);
        self.apply_effects(effects);
        let snap = self.current_snapshot();
        if let Some(active) = &snap.active_task
            && self.task_popup.borrow().hwnd().is_some()
        {
            let margin = self.overlay.borrow().stacked_bottom_margin();
            self.task_popup
                .borrow_mut()
                .show_or_update(active, snap.settings.language, self.is_ui_dark(), margin);
        }
        if let Ok(mut tray) = self.tray.try_borrow_mut() {
            tray.update(&snap, activity::system_uses_light_theme());
        }
        self.sync_anim_timer();
        (self.callback)(HostCallbackEvent::SnapshotChanged(Box::new(snap.clone())));
        snap
    }

    pub fn test_sound(&self, preset: SoundPreset, volume: u8) {
        self.audio.borrow_mut().play(preset, volume);
    }

    pub fn preview_overlay(&self) {
        let snap = self.current_snapshot();
        let dark = self.is_ui_dark();
        *self.preview_ticks_left.borrow_mut() = 180; // ~6 seconds at 33ms
        match snap.settings.break_mode {
            BreakMode::Gentle => {
                let mut preview_snap = snap.clone();
                preview_snap.remaining_ms = 20_000;
                preview_snap.total_ms = 20_000;
                preview_snap.fraction = 1.0;
                self.overlay.borrow_mut().show_gentle(&preview_snap, dark, true);
            }
            BreakMode::OverlayLock => {
                let mut preview_snap = snap.clone();
                preview_snap.remaining_ms = 8_000;
                preview_snap.total_ms = 8_000;
                preview_snap.fraction = 1.0;
                self.overlay
                    .borrow_mut()
                    .show_overlay_lock(&preview_snap, dark, true);
            }
            BreakMode::OsLock => {
                let mut preview_snap = snap.clone();
                let pre_s = snap.settings.pre_break_seconds.max(5);
                preview_snap.remaining_ms = u64::from(pre_s) * 1000;
                preview_snap.total_ms = preview_snap.remaining_ms;
                preview_snap.fraction = 1.0;
                preview_snap.effective_break_mode = BreakMode::OsLock;
                self.overlay
                    .borrow_mut()
                    .show_pre_break(&preview_snap, dark, true);
            }
        }
        self.sync_anim_timer();
    }

    fn apply_effects(&self, effects: Vec<EngineEffect>) {
        let snap = self.current_snapshot();
        let dark = self.is_ui_dark();
        for effect in effects {
            match effect {
                EngineEffect::ShowPreBreak => {
                    *self.preview_ticks_left.borrow_mut() = 0;
                    self.overlay.borrow_mut().show_pre_break(&snap, dark, false);
                    let margin = self.overlay.borrow().stacked_bottom_margin();
                    self.task_popup.borrow_mut().reposition(margin);
                }
                EngineEffect::ShowGentleReminder => {
                    *self.preview_ticks_left.borrow_mut() = 0;
                    self.overlay.borrow_mut().show_gentle(&snap, dark, false);
                    let margin = self.overlay.borrow().stacked_bottom_margin();
                    self.task_popup.borrow_mut().reposition(margin);
                }
                EngineEffect::ShowOverlayLock => {
                    *self.preview_ticks_left.borrow_mut() = 0;
                    self.overlay
                        .borrow_mut()
                        .show_overlay_lock(&snap, dark, false);
                }
                EngineEffect::HideVisuals => {
                    if !self.overlay.borrow().is_preview() {
                        self.overlay.borrow_mut().hide_all();
                        let margin = self.overlay.borrow().stacked_bottom_margin();
                        self.task_popup.borrow_mut().reposition(margin);
                    }
                }
                EngineEffect::ShowTaskReminder => {
                    if let Some(active) = &snap.active_task {
                        let margin = self.overlay.borrow().stacked_bottom_margin();
                        self.task_popup.borrow_mut().show_or_update(
                            active,
                            snap.settings.language,
                            dark,
                            margin,
                        );
                    }
                }
                EngineEffect::HideTaskReminder => {
                    self.task_popup.borrow_mut().hide();
                }
                EngineEffect::TriggerOsLock => {
                    self.overlay.borrow_mut().hide_all();
                    if !self.wts_registered || !activity::lock_workstation() {
                        let mut engine = self.engine.borrow_mut();
                        if engine.cancel_unconfirmed_os_lock() {
                            engine.set_storage_error(Some(
                                "EyePause không thể khóa hoặc theo dõi trạng thái khóa Windows."
                                    .to_owned(),
                            ));
                        }
                    }
                }
                EngineEffect::OsLockNotConfirmed => {
                    self.engine.borrow_mut().set_storage_error(Some(
                        "Windows chưa xác nhận khóa máy. Lượt nghỉ này không được tính."
                            .to_owned(),
                    ));
                }
                EngineEffect::PlaySound(preset, volume) => {
                    self.audio.borrow_mut().play(preset, volume);
                }
                EngineEffect::SyncAutostart(enabled) => {
                    if let Err(err) = autostart::sync_autostart(enabled) {
                        self.engine
                            .borrow_mut()
                            .set_storage_error(Some(format!("Autostart: {err}")));
                    }
                }
                EngineEffect::SyncHotkeys(enabled) => {
                    self.sync_hotkeys(enabled);
                }
                EngineEffect::SaveSettings => {
                    if self.settings_read_only {
                        continue;
                    }
                    let s = self.engine.borrow().settings().clone();
                    if let Err(err) = self.storage.save_settings(&s) {
                        self.engine
                            .borrow_mut()
                            .set_storage_error(Some(format!("Lưu cài đặt lỗi: {err}")));
                    }
                }
                EngineEffect::SaveStats(_immediate) => {
                    if self.stats_read_only {
                        self.engine.borrow_mut().mark_stats_flushed();
                        continue;
                    }
                    let stats = self.engine.borrow().stats().clone();
                    match self.storage.save_stats(&stats) {
                        Ok(()) => self.engine.borrow_mut().mark_stats_flushed(),
                        Err(err) => self
                            .engine
                            .borrow_mut()
                            .set_storage_error(Some(format!("Lưu thống kê lỗi: {err}"))),
                    }
                }
                EngineEffect::SaveReminders => {
                    if self.reminders_read_only {
                        continue;
                    }
                    let reminders = self.engine.borrow().reminders().clone();
                    if let Err(err) = self.storage.save_reminders(&reminders) {
                        self.engine
                            .borrow_mut()
                            .set_storage_error(Some(format!("Lưu nhắc việc lỗi: {err}")));
                    }
                }
                EngineEffect::WipeStatsStorage => {
                    if self.stats_read_only {
                        continue;
                    }
                    let empty = self.engine.borrow().stats().clone();
                    if let Err(err) = self.storage.clear_stats(&empty) {
                        self.engine
                            .borrow_mut()
                            .set_storage_error(Some(format!("Xóa thống kê lỗi: {err}")));
                    }
                }
            }
        }
    }

    fn sync_hotkeys(&self, enabled: bool) {
        let mut reg = self.hotkeys_registered.borrow_mut();
        if *reg && !enabled {
            unsafe {
                UnregisterHotKey(self.hwnd, HOTKEY_BREAK_NOW);
                UnregisterHotKey(self.hwnd, HOTKEY_TOGGLE_PAUSE);
            }
            *reg = false;
        } else if !*reg && enabled {
            unsafe {
                RegisterHotKey(
                    self.hwnd,
                    HOTKEY_BREAK_NOW,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    b'B' as u32,
                );
                RegisterHotKey(
                    self.hwnd,
                    HOTKEY_TOGGLE_PAUSE,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    b'P' as u32,
                );
            }
            *reg = true;
        }
    }

    fn sync_anim_timer(&self) {
        let need_anim = self.overlay.borrow().is_visible();
        let mut active = self.anim_timer_active.borrow_mut();
        if need_anim && !*active {
            unsafe { SetTimer(self.hwnd, TIMER_ANIM_ID, 33, None) };
            *active = true;
        } else if !need_anim && *active {
            unsafe { KillTimer(self.hwnd, TIMER_ANIM_ID) };
            *active = false;
        }
    }

    fn flush_before_exit(&self) {
        if !self.stats_read_only {
            let stats = self.engine.borrow().stats().clone();
            let _ = self.storage.save_stats(&stats);
        }
        if !self.reminders_read_only {
            let reminders = self.engine.borrow().reminders().clone();
            let _ = self.storage.save_reminders(&reminders);
        }
    }

    fn handle_task_popup_events(&self, events: Vec<TaskPopupEvent>) {
        for ev in events {
            match ev {
                TaskPopupEvent::Complete(id) => {
                    self.run_command(Command::CompleteTaskReminder(id));
                }
                TaskPopupEvent::Snooze(id, mins) => {
                    self.run_command(Command::SnoozeTaskReminder(id, mins));
                }
                TaskPopupEvent::Dismiss(id) => {
                    self.run_command(Command::DismissTaskReminder(id));
                }
            }
        }
    }

    fn handle_overlay_events(&self, events: Vec<OverlayEvent>) {
        if events.is_empty() {
            return;
        }
        let is_preview = self.overlay.borrow().is_preview();
        if is_preview {
            self.overlay.borrow_mut().hide_all();
            self.sync_anim_timer();
            return;
        }
        let opp_id = self.current_snapshot().opportunity_id;
        for ev in events {
            match ev {
                OverlayEvent::StartBreak => {
                    if let Some(id) = opp_id {
                        self.run_command(Command::StartBreak(id));
                    }
                }
                OverlayEvent::Snooze => {
                    if let Some(id) = opp_id {
                        self.run_command(Command::Snooze(id, None));
                    }
                }
                OverlayEvent::Skip => {
                    if let Some(id) = opp_id {
                        self.run_command(Command::Skip(id));
                    }
                }
                OverlayEvent::EmergencyExit => {
                    if let Some(id) = opp_id {
                        self.run_command(Command::Skip(id));
                    } else {
                        self.overlay.borrow_mut().hide_all();
                        self.sync_anim_timer();
                    }
                }
            }
        }
    }
}

struct HostState {
    core: Rc<HostCore>,
    taskbar_created: u32,
}

pub struct HostHandle {
    state: Box<HostState>,
    mutex: windows_sys::Win32::Foundation::HANDLE,
    wts_registered: bool,
}

impl HostHandle {
    pub fn core(&self) -> &Rc<HostCore> {
        &self.state.core
    }

    pub fn try_create(
        callback: impl Fn(HostCallbackEvent) + 'static,
    ) -> io::Result<Option<Self>> {
        let mutex_name = wide(SINGLE_INSTANCE_MUTEX);
        let class_name = wide(HOST_CLASS);
        let title_name = wide(HOST_TITLE);

        unsafe {
            let mutex = CreateMutexW(null(), 0, mutex_name.as_ptr());
            if mutex.is_null() {
                return Err(io::Error::last_os_error());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(mutex);
                let existing = FindWindowW(class_name.as_ptr(), title_name.as_ptr());
                if !existing.is_null() {
                    PostMessageW(existing, HOST_MSG_OPEN, 0, 0);
                }
                return Ok(None);
            }

            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(host_wnd_proc),
                hInstance: instance,
                lpszClassName: class_name.as_ptr(),
                ..Default::default()
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title_name.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                let err = io::Error::last_os_error();
                CloseHandle(mutex);
                return Err(err);
            }

            let storage = Storage::new(Storage::default_dir());
            let loaded_settings = storage.load_settings();
            let loaded_stats = storage.load_stats();
            let loaded_reminders = storage.load_reminders();
            let settings_read_only = loaded_settings.read_only;
            let stats_read_only = loaded_stats.read_only;
            let reminders_read_only = loaded_reminders.read_only;
            let warning = loaded_settings
                .warning
                .or(loaded_stats.warning)
                .or(loaded_reminders.warning);

            let signals = activity::sample_signals(false, false, false, &[]);
            let engine = Engine::new(
                loaded_settings.value,
                loaded_stats.value,
                activity::awake_ms(),
                signals,
                warning,
            )
            .with_reminders(loaded_reminders.value, reminders_read_only);
            let hotkeys_on = engine.settings().global_hotkeys_enabled;

            let tray = TrayIcon::create(hwnd, activity::system_uses_light_theme());
            let overlay = OverlayManager::new(instance);
            let task_popup = TaskPopupWindow::new(instance);
            let wts_registered = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) != 0;

            let core = Rc::new(HostCore {
                storage,
                engine: RefCell::new(engine),
                settings_read_only,
                stats_read_only,
                reminders_read_only,
                overlay: RefCell::new(overlay),
                task_popup: RefCell::new(task_popup),
                audio: RefCell::new(AudioPlayer::default()),
                tray: RefCell::new(tray),
                locked: RefCell::new(false),
                disconnected: Cell::new(false),
                sleeping: RefCell::new(false),
                wts_registered,
                hotkeys_registered: RefCell::new(false),
                anim_timer_active: RefCell::new(false),
                menu_open: Cell::new(false),
                hwnd,
                preview_ticks_left: RefCell::new(0),
                callback: Box::new(callback),
            });

            core.sync_hotkeys(hotkeys_on);
            core.tray
                .borrow_mut()
                .update(&core.current_snapshot(), activity::system_uses_light_theme());

            let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            let mut state = Box::new(HostState {
                core,
                taskbar_created,
            });
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                (&mut *state as *mut HostState) as isize,
            );
            SetTimer(hwnd, TIMER_STEADY_ID, 1000, None);

            Ok(Some(Self {
                state,
                mutex,
                wts_registered,
            }))
        }
    }
}

impl Drop for HostHandle {
    fn drop(&mut self) {
        let core = &self.state.core;
        core.flush_before_exit();
        core.sync_hotkeys(false);
        core.overlay.borrow_mut().hide_all();
        core.task_popup.borrow_mut().hide();
        unsafe {
            SetWindowLongPtrW(core.hwnd, GWLP_USERDATA, 0);
            KillTimer(core.hwnd, TIMER_STEADY_ID);
            KillTimer(core.hwnd, TIMER_ANIM_ID);
            if self.wts_registered {
                WTSUnRegisterSessionNotification(core.hwnd);
            }
            DestroyWindow(core.hwnd);
            CloseHandle(self.mutex);
        }
    }
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const HostState };
    if ptr.is_null() {
        return unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &*ptr };
    let core = &state.core;

    if msg == state.taskbar_created {
        core.tray.borrow().re_add();
        return 0;
    }

    match msg {
        HOST_MSG_OPEN => {
            (core.callback)(HostCallbackEvent::OpenDashboard(if wparam != 0 {
                "settings"
            } else {
                "timer"
            }));
            0
        }
        TRAY_MESSAGE => {
            match (lparam as u32) & 0xffff {
                WM_LBUTTONDBLCLK | NIN_KEYSELECT => {
                    (core.callback)(HostCallbackEvent::OpenDashboard("timer"));
                }
                WM_CONTEXTMENU => {
                    if core.menu_open.replace(true) {
                        return 0;
                    }
                    let snap = core.current_snapshot();
                    let action = tray::show_menu(core.hwnd, &snap);
                    core.menu_open.set(false);
                    if let Some(action) = action {
                        match action {
                            TrayMenuAction::OpenDashboard => {
                                (core.callback)(HostCallbackEvent::OpenDashboard("timer"));
                            }
                            TrayMenuAction::OpenReminders => {
                                (core.callback)(HostCallbackEvent::OpenDashboard("reminders"));
                            }
                            TrayMenuAction::OpenSettings => {
                                (core.callback)(HostCallbackEvent::OpenDashboard("settings"));
                            }
                            TrayMenuAction::BreakNow => {
                                core.run_command(Command::BreakNow);
                            }
                            TrayMenuAction::TogglePause => {
                                core.run_command(Command::TogglePause);
                            }
                            TrayMenuAction::Pause30 => {
                                core.run_command(Command::PauseForMinutes(30));
                            }
                            TrayMenuAction::Pause60 => {
                                core.run_command(Command::PauseForMinutes(60));
                            }
                            TrayMenuAction::ModeGentle => {
                                let mut s = core.engine.borrow().settings().clone();
                                s.break_mode = BreakMode::Gentle;
                                core.run_command(Command::UpdateSettings(s));
                            }
                            TrayMenuAction::ModeOverlay => {
                                let mut s = core.engine.borrow().settings().clone();
                                s.break_mode = BreakMode::OverlayLock;
                                core.run_command(Command::UpdateSettings(s));
                            }
                            TrayMenuAction::ModeOsLock => {
                                let mut s = core.engine.borrow().settings().clone();
                                s.break_mode = BreakMode::OsLock;
                                core.run_command(Command::UpdateSettings(s));
                            }
                            TrayMenuAction::Quit => {
                                (core.callback)(HostCallbackEvent::Quit);
                            }
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_BREAK_NOW => {
                    core.run_command(Command::BreakNow);
                }
                HOTKEY_TOGGLE_PAUSE => {
                    core.run_command(Command::TogglePause);
                }
                _ => {}
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_STEADY_ID {
                let events = core.overlay.borrow().drain_events();
                core.handle_overlay_events(events);
                let task_events = core.task_popup.borrow().drain_events();
                core.handle_task_popup_events(task_events);
                core.run_command(Command::Tick);
            } else if wparam == TIMER_ANIM_ID {
                let mut is_preview_done = false;
                if core.overlay.borrow().is_preview() {
                    let mut left = core.preview_ticks_left.borrow_mut();
                    *left = left.saturating_sub(1);
                    if *left == 0 {
                        is_preview_done = true;
                    }
                }
                if is_preview_done {
                    core.overlay.borrow_mut().hide_all();
                    core.sync_anim_timer();
                } else {
                    let snap = core.current_snapshot();
                    let dark = core.is_ui_dark();
                    let events = core.overlay.borrow_mut().tick_animation(&snap, dark, 33);
                    core.handle_overlay_events(events);
                }
            }
            0
        }
        WM_WTSSESSION_CHANGE => {
            match wparam as u32 {
                WTS_SESSION_LOCK => *core.locked.borrow_mut() = true,
                WTS_SESSION_UNLOCK => *core.locked.borrow_mut() = false,
                WTS_REMOTE_DISCONNECT | WTS_CONSOLE_DISCONNECT => core.disconnected.set(true),
                WTS_REMOTE_CONNECT | WTS_CONSOLE_CONNECT => core.disconnected.set(false),
                _ => return 0,
            }
            core.run_command(Command::Tick);
            0
        }
        WM_POWERBROADCAST => {
            match wparam as u32 {
                PBT_APMSUSPEND => {
                    *core.sleeping.borrow_mut() = true;
                    core.run_command(Command::Tick);
                }
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => {
                    *core.sleeping.borrow_mut() = false;
                    core.run_command(Command::Tick);
                }
                _ => {}
            }
            1
        }
        _ => unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
