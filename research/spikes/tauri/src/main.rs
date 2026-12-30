#![windows_subsystem = "windows"]

use probe_common::{Action, Host, Probe, error_message};
use std::cell::RefCell;
use std::rc::Rc;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const VARIANT: &str = "tauri";

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
}

#[tauri::command]
fn probe_action(action: &str) {
    let action = match action {
        "pause" => Action::Pause,
        "break" => Action::Break,
        "ready" => Action::Ready,
        _ => return,
    };
    Host::post(VARIANT, action);
}

fn main() {
    if let Err(error) = run() {
        error_message("Tauri", &error);
        std::process::exit(1);
    }
}

fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![probe_action])
        .setup(|app| {
            let app_handle = app.handle().clone();
            let host = Host::create(VARIANT, move |action, probe| {
                react(action, probe, &app_handle)
            })?;
            if host.is_none() {
                app.handle().exit(0);
            }
            HOST.with(|slot| slot.replace(host));
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.run(|_app, event| match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        RunEvent::Exit => {
            HOST.with(|slot| slot.borrow_mut().take());
        }
        _ => {}
    });
    Ok(())
}

fn react(action: Action, probe: &Rc<Probe>, app: &AppHandle) {
    let dashboard = app.get_webview_window("dashboard");
    match action {
        Action::Open if dashboard.is_none() => {
            if let Err(error) = open(probe, app) {
                error_message("Tauri dashboard", &error);
                probe.record("ui_error", "tauri_dashboard");
            }
        }
        Action::Close => {
            if let Some(window) = dashboard {
                let _ = window.destroy();
            }
        }
        Action::Quit => app.exit(0),
        _ => {
            if let Some(window) = dashboard {
                let state = probe.snapshot();
                let _ = window.emit(
                    "probe-snapshot",
                    (
                        state.time(),
                        state.status(),
                        state.pause_text(),
                        state.fraction,
                        state.completed,
                    ),
                );
            }
        }
    }
}

fn open(probe: &Rc<Probe>, app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, "dashboard", WebviewUrl::App("index.html".into()))
        .title("EyePause · Tauri")
        .inner_size(640.0, 400.0)
        .resizable(false)
        .focused(probe.directory.is_none())
        .data_directory(probe.profile())
        .build()?;
    probe.dashboard_open.set(true);
    window.on_window_event(|event| {
        if matches!(event, WindowEvent::Destroyed) {
            Host::post(VARIANT, Action::Closed);
        }
    });
    Ok(())
}
