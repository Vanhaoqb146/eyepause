#![windows_subsystem = "windows"]

mod win;

use eyepause_core::{
    BreakMode, Command, EngineSnapshot, Preset, Settings, SoundPreset, Storage, TaskReminderInput,
    ThemeMode,
};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, RunEvent, Size, Theme, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};
use win::host::{HostCallbackEvent, HostHandle};

const STANDARD_SIZE: (f64, f64) = (740.0, 568.0);
const COMPACT_SIZE: (f64, f64) = (388.0, 512.0);

thread_local! {
    static HOST: RefCell<Option<HostHandle>> = const { RefCell::new(None) };
    static PENDING_TAB: RefCell<Option<String>> = const { RefCell::new(None) };
    static LAST_COMPACT_MODE: Cell<Option<bool>> = const { Cell::new(None) };
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FrontendAction {
    BreakNow,
    TogglePause,
    PauseForMinutes { minutes: u32 },
    Resume,
    ResetCycle,
    SelectPreset { preset: Preset },
    SetBreakMode { mode: BreakMode },
    SetTheme { theme: ThemeMode },
    ToggleSound,
    ToggleCompact,
    StartBreak { id: u64 },
    Snooze { id: u64, minutes: Option<u32> },
    Skip { id: u64 },
    AddTaskReminder { input: TaskReminderInput },
    UpdateTaskReminder { id: u64, input: TaskReminderInput },
    ToggleTaskReminder { id: u64 },
    DeleteTaskReminder { id: u64 },
    ClearCompletedTaskReminders,
    CompleteTaskReminder { id: u64 },
    SnoozeTaskReminder { id: u64, minutes: u32 },
    DismissTaskReminder { id: u64 },
}

fn with_host<R>(f: impl FnOnce(&HostHandle) -> R) -> Result<R, String> {
    HOST.with(|slot| {
        let borrow = slot.borrow();
        let host = borrow
            .as_ref()
            .ok_or_else(|| "EyePause host unavailable".to_owned())?;
        Ok(f(host))
    })
}

fn sync_window_appearance(app: &AppHandle, snap: &EngineSnapshot) {
    let Some(window) = app.get_webview_window("dashboard") else {
        return;
    };
    let compact = snap.settings.compact_mode;
    let size_changed = LAST_COMPACT_MODE.with(|slot| slot.replace(Some(compact)) != Some(compact));
    if size_changed {
        let (w, h) = if compact { COMPACT_SIZE } else { STANDARD_SIZE };
        let _ = window.set_size(Size::Logical(LogicalSize::new(w, h)));
    }
    let target_theme = match snap.settings.theme {
        ThemeMode::Dark => Some(Theme::Dark),
        ThemeMode::Light => Some(Theme::Light),
        ThemeMode::System => None,
    };
    let _ = window.set_theme(target_theme);
}

#[tauri::command]
fn get_snapshot() -> Result<EngineSnapshot, String> {
    with_host(|h| h.core().current_snapshot())
}

#[tauri::command]
fn take_pending_tab() -> Option<String> {
    PENDING_TAB.with(|slot| slot.borrow_mut().take())
}

#[tauri::command]
fn dispatch_action(app: AppHandle, action: FrontendAction) -> Result<EngineSnapshot, String> {
    let snap = with_host(|host| {
        let core = host.core();
        match action {
            FrontendAction::BreakNow => core.run_command(Command::BreakNow),
            FrontendAction::TogglePause => core.run_command(Command::TogglePause),
            FrontendAction::PauseForMinutes { minutes } => {
                core.run_command(Command::PauseForMinutes(minutes))
            }
            FrontendAction::Resume => core.run_command(Command::Resume),
            FrontendAction::ResetCycle => core.run_command(Command::ResetCycle),
            FrontendAction::SelectPreset { preset } => {
                let mut next = core.engine.borrow().settings().clone();
                next.apply_preset(preset);
                let res = core.run_command(Command::UpdateSettings(next));
                if res.phase == eyepause_core::Phase::Working {
                    core.run_command(Command::ResetCycle)
                } else {
                    res
                }
            }
            FrontendAction::SetBreakMode { mode } => {
                let mut next = core.engine.borrow().settings().clone();
                next.break_mode = mode;
                core.run_command(Command::UpdateSettings(next))
            }
            FrontendAction::SetTheme { theme } => {
                let mut next = core.engine.borrow().settings().clone();
                next.theme = theme;
                core.run_command(Command::UpdateSettings(next))
            }
            FrontendAction::ToggleSound => {
                let mut next = core.engine.borrow().settings().clone();
                let currently_on = next.sound_on_start || next.sound_on_end;
                next.sound_on_end = !currently_on;
                if currently_on {
                    next.sound_on_start = false;
                }
                core.run_command(Command::UpdateSettings(next))
            }
            FrontendAction::ToggleCompact => {
                let mut next = core.engine.borrow().settings().clone();
                next.compact_mode = !next.compact_mode;
                core.run_command(Command::UpdateSettings(next))
            }
            FrontendAction::StartBreak { id } => core.run_command(Command::StartBreak(id)),
            FrontendAction::Snooze { id, minutes } => {
                core.run_command(Command::Snooze(id, minutes))
            }
            FrontendAction::Skip { id } => core.run_command(Command::Skip(id)),
            FrontendAction::AddTaskReminder { input } => {
                core.run_command(Command::AddTaskReminder(input))
            }
            FrontendAction::UpdateTaskReminder { id, input } => {
                core.run_command(Command::UpdateTaskReminder(id, input))
            }
            FrontendAction::ToggleTaskReminder { id } => {
                core.run_command(Command::ToggleTaskReminder(id))
            }
            FrontendAction::DeleteTaskReminder { id } => {
                core.run_command(Command::DeleteTaskReminder(id))
            }
            FrontendAction::ClearCompletedTaskReminders => {
                core.run_command(Command::ClearCompletedTaskReminders)
            }
            FrontendAction::CompleteTaskReminder { id } => {
                core.run_command(Command::CompleteTaskReminder(id))
            }
            FrontendAction::SnoozeTaskReminder { id, minutes } => {
                core.run_command(Command::SnoozeTaskReminder(id, minutes))
            }
            FrontendAction::DismissTaskReminder { id } => {
                core.run_command(Command::DismissTaskReminder(id))
            }
        }
    })?;
    sync_window_appearance(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<EngineSnapshot, String> {
    let snap = with_host(|h| h.core().run_command(Command::UpdateSettings(settings)))?;
    sync_window_appearance(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn complete_onboarding(app: AppHandle, settings: Settings) -> Result<EngineSnapshot, String> {
    let snap = with_host(|h| h.core().run_command(Command::CompleteOnboarding(settings)))?;
    sync_window_appearance(&app, &snap);
    Ok(snap)
}

#[tauri::command]
fn clear_stats() -> Result<EngineSnapshot, String> {
    with_host(|h| h.core().run_command(Command::ClearStats))
}

#[tauri::command]
fn test_sound(preset: SoundPreset, volume: u8) -> Result<(), String> {
    with_host(|h| h.core().test_sound(preset, volume))
}

#[tauri::command]
fn preview_overlay() -> Result<(), String> {
    with_host(|h| h.core().preview_overlay())
}

#[tauri::command]
fn list_running_apps() -> Vec<String> {
    win::activity::list_running_apps()
}

#[tauri::command]
async fn pick_exe_file() -> Option<String> {
    tauri::async_runtime::spawn_blocking(win::activity::pick_exe_basename)
        .await
        .ok()
        .flatten()
}

#[tauri::command]
fn open_website() {
    win::activity::open_author_website();
}

fn open_dashboard(app: &AppHandle, target_tab: Option<&str>) {
    if let Some(tab) = target_tab {
        PENDING_TAB.with(|slot| *slot.borrow_mut() = Some(tab.to_owned()));
    }
    if let Some(window) = app.get_webview_window("dashboard") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if let Some(tab) = target_tab {
            let _ = window.emit("eyepause-navigate", tab);
        }
        return;
    }

    let snap = with_host(|h| h.core().current_snapshot()).ok();
    let compact = snap.as_ref().is_some_and(|s| s.settings.compact_mode);
    LAST_COMPACT_MODE.with(|slot| slot.set(Some(compact)));
    let (w, h) = if compact { COMPACT_SIZE } else { STANDARD_SIZE };
    let theme = snap.as_ref().and_then(|s| match s.settings.theme {
        ThemeMode::Dark => Some(Theme::Dark),
        ThemeMode::Light => Some(Theme::Light),
        ThemeMode::System => None,
    });
    let data_dir = Storage::default_dir().join("webview");

    let mut builder =
        WebviewWindowBuilder::new(app, "dashboard", WebviewUrl::App("index.html".into()))
            .title("EyePause")
            .inner_size(w, h)
            .center()
            .resizable(false)
            .maximizable(false)
            .focused(true)
            .data_directory(data_dir);
    if let Some(t) = theme {
        builder = builder.theme(Some(t));
    }

    if let Ok(window) = builder.build() {
        window.on_window_event(|event| {
            if matches!(event, WindowEvent::Destroyed) {
                // WebView2 processes tear down automatically after window destruction
            }
        });
    }
}

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--restore-autostart")
    {
        if win::autostart::restore_after_install().is_err() {
            std::process::exit(1);
        }
        return;
    }

    let background = std::env::args_os().any(|arg| arg == "--background");
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            take_pending_tab,
            dispatch_action,
            save_settings,
            complete_onboarding,
            clear_stats,
            test_sound,
            preview_overlay,
            list_running_apps,
            pick_exe_file,
            open_website,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let host = HostHandle::try_create(move |event| match event {
                HostCallbackEvent::OpenDashboard(tab) => {
                    open_dashboard(&handle, Some(tab));
                }
                HostCallbackEvent::SnapshotChanged(snap) => {
                    if let Some(window) = handle.get_webview_window("dashboard") {
                        let _ = window.emit("eyepause-snapshot", snap.as_ref());
                    }
                }
                HostCallbackEvent::Quit => {
                    handle.exit(0);
                }
            })?;

            let Some(host) = host else {
                // Another EyePause instance is already running and has been asked to focus.
                app.handle().exit(0);
                return Ok(());
            };
            HOST.with(|slot| slot.replace(Some(host)));

            if !background {
                open_dashboard(app.handle(), None);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Failed to build EyePause application");

    app.run(|_app, event| match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => {
            // Keep EyePause alive in the system tray when closing the dashboard window.
            api.prevent_exit();
        }
        RunEvent::Exit => {
            HOST.with(|slot| slot.borrow_mut().take());
        }
        _ => {}
    });
}
