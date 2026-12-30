#![windows_subsystem = "windows"]

use probe_common::{Action, Host, Probe, error_message};
use slint::{CloseRequestResponse, ComponentHandle, Timer};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

slint::include_modules!();

const VARIANT: &str = "slint";

fn main() {
    if let Err(error) = run() {
        error_message("Slint", &*error);
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let focus_on_open = !std::env::args_os().any(|arg| arg == "--bench");
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(move |attributes| attributes.with_active(focus_on_open))
        .select()?;
    let dashboard = RefCell::new(None::<Dashboard>);
    let Some(_host) = Host::create(VARIANT, move |action, probe| match action {
        Action::Open if dashboard.borrow().is_none() => match open(probe) {
            Ok(window) => {
                dashboard.replace(Some(window));
            }
            Err(error) => {
                error_message("Slint dashboard", &error);
                probe.record("ui_error", "slint_dashboard");
            }
        },
        Action::Close | Action::Quit => {
            let window = dashboard.take();
            if let Some(window) = window {
                if let Err(error) = window.hide() {
                    error_message("Slint hide", &error);
                    dashboard.replace(Some(window));
                    return;
                }
                drop(window);
                probe.close_dashboard();
            }
            if matches!(action, Action::Quit) {
                let _ = slint::quit_event_loop();
            }
        }
        _ => {
            if let Some(window) = &*dashboard.borrow() {
                sync(window, probe);
            }
        }
    })?
    else {
        return Ok(());
    };
    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn open(probe: &Rc<Probe>) -> Result<Dashboard, slint::PlatformError> {
    let dashboard = Dashboard::new()?;
    dashboard.on_break_clicked(|| Host::post(VARIANT, Action::Break));
    dashboard.on_pause_clicked(|| Host::post(VARIANT, Action::Pause));
    dashboard.window().on_close_requested(|| {
        Host::post(VARIANT, Action::Close);
        CloseRequestResponse::KeepWindowShown
    });
    sync(&dashboard, probe);
    dashboard.show()?;
    probe.dashboard_open.set(true);
    let weak = dashboard.as_weak();
    let target = Rc::clone(probe);
    Timer::single_shot(Duration::from_millis(50), move || {
        if weak.upgrade().is_some() {
            target.show_ready();
        }
    });
    Ok(dashboard)
}

fn sync(window: &Dashboard, probe: &Probe) {
    let snapshot = probe.snapshot();
    window.set_time(snapshot.time().into());
    window.set_status(snapshot.status().into());
    window.set_pause_caption(snapshot.pause_text().into());
    let fraction = snapshot.fraction;
    let arc = if fraction >= 0.999 {
        "M 94.5 4 A 90.5 90.5 0 1 1 94.5 185 A 90.5 90.5 0 1 1 94.5 4".into()
    } else {
        let angle = fraction * std::f32::consts::TAU;
        let x = 94.5 + 90.5 * angle.sin();
        let y = 94.5 - 90.5 * angle.cos();
        format!(
            "M 94.5 4 A 90.5 90.5 0 {} 1 {x} {y}",
            u8::from(fraction > 0.5)
        )
    };
    window.set_progress_path(arc.into());
    window.set_completed(format!("Hôm nay  ·  {} lượt nghỉ hoàn thành", snapshot.completed).into());
}
