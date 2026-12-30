use eyepause_core::{
    ActivitySignals, BreakMode, Command, Engine, EngineEffect, Phase, Settings, StatsStore, Storage,
};
use std::{fs, io};

fn signals(wall: i64) -> ActivitySignals {
    ActivitySignals {
        now_wall_epoch_ms: wall,
        ..ActivitySignals::default()
    }
}

fn engine(mode: BreakMode, pre_break_enabled: bool) -> Engine {
    let settings = Settings {
        onboarding_completed: true,
        work_minutes: 1,
        short_break_seconds: 5,
        break_mode: mode,
        pre_break_enabled,
        pre_break_seconds: 5,
        idle_enabled: false,
        smart_reset_enabled: false,
        ..Settings::default()
    };
    Engine::new(settings, StatsStore::default(), 0, signals(0), None)
}

fn enter_prebreak(engine: &mut Engine) -> u64 {
    let effects = engine.handle(Command::Tick, 55_000, signals(55_000));
    assert!(effects.contains(&EngineEffect::ShowPreBreak));
    let snapshot = engine.snapshot(None);
    assert_eq!(snapshot.phase, Phase::PreBreak);
    snapshot.opportunity_id.unwrap()
}

#[test]
fn fullscreen_during_prebreak_defers_overlay_and_restarts_warning() {
    let mut engine = engine(BreakMode::OverlayLock, true);
    let id = enter_prebreak(&mut engine);
    let blocked = ActivitySignals {
        fullscreen: true,
        ..signals(60_000)
    };
    let effects = engine.handle(Command::Tick, 60_000, blocked);
    assert!(effects.contains(&EngineEffect::HideVisuals));
    assert!(!effects.contains(&EngineEffect::ShowOverlayLock));

    let effects = engine.handle(Command::Tick, 61_000, signals(61_000));
    assert!(effects.contains(&EngineEffect::ShowPreBreak));
    assert!(!effects.contains(&EngineEffect::ShowOverlayLock));
    assert_eq!(engine.snapshot(None).opportunity_id, Some(id));
    assert_eq!(engine.snapshot(None).remaining_ms, 5_000);
    let effects = engine.handle(Command::Tick, 66_000, signals(66_000));
    assert!(effects.contains(&EngineEffect::ShowOverlayLock));
}

#[test]
fn dnd_during_prebreak_defers_windows_lock() {
    let mut engine = engine(BreakMode::OsLock, true);
    enter_prebreak(&mut engine);
    let blocked = ActivitySignals {
        dnd: true,
        ..signals(60_000)
    };
    let effects = engine.handle(Command::Tick, 60_000, blocked);
    assert!(effects.contains(&EngineEffect::HideVisuals));
    assert!(!effects.contains(&EngineEffect::TriggerOsLock));
    assert_eq!(engine.snapshot(None).today.reminded, 0);
}

#[test]
fn due_while_fullscreen_requires_visible_warning_before_windows_lock() {
    let mut engine = engine(BreakMode::OsLock, true);
    let blocked = ActivitySignals {
        fullscreen: true,
        ..signals(60_000)
    };
    let effects = engine.handle(Command::Tick, 60_000, blocked);
    assert!(!effects.contains(&EngineEffect::TriggerOsLock));
    assert!(!effects.contains(&EngineEffect::ShowPreBreak));
    assert_eq!(engine.snapshot(None).phase, Phase::BreakPending);

    let effects = engine.handle(Command::Tick, 61_000, signals(61_000));
    assert!(effects.contains(&EngineEffect::ShowPreBreak));
    assert!(!effects.contains(&EngineEffect::TriggerOsLock));
    let effects = engine.handle(Command::Tick, 66_000, signals(66_000));
    assert!(effects.contains(&EngineEffect::TriggerOsLock));
}

#[test]
fn start_break_from_warning_requests_windows_lock_and_waits_for_confirmation() {
    let mut engine = engine(BreakMode::OsLock, true);
    let id = enter_prebreak(&mut engine);
    let effects = engine.handle(Command::StartBreak(id), 56_000, signals(56_000));
    assert!(effects.contains(&EngineEffect::TriggerOsLock));
    assert!(effects.contains(&EngineEffect::HideVisuals));
    assert_eq!(engine.snapshot(None).today.reminded, 0);
    assert_eq!(engine.snapshot(None).phase, Phase::Working);

    let locked = ActivitySignals {
        session_locked: true,
        ..signals(56_500)
    };
    engine.handle(Command::Tick, 56_500, locked);
    assert_eq!(engine.snapshot(None).today.reminded, 1);
    engine.handle(Command::Tick, 61_500, signals(61_500));
    assert_eq!(engine.snapshot(None).today.completed, 1);
    assert_eq!(engine.snapshot(None).remaining_ms, 60_000);
}

#[test]
fn a_clock_jump_cannot_complete_a_short_windows_lock() {
    let mut engine = engine(BreakMode::OsLock, true);
    engine.handle(Command::BreakNow, 0, signals(0));
    let locked = ActivitySignals {
        session_locked: true,
        ..signals(1_000)
    };
    engine.handle(Command::Tick, 1_000, locked);
    engine.handle(Command::Tick, 2_000, signals(3_602_000));
    let today = engine.snapshot(None).today;
    assert_eq!((today.completed, today.skipped), (0, 1));
}

#[test]
fn an_unconfirmed_lock_expires_before_a_later_manual_lock() {
    let mut engine = engine(BreakMode::OsLock, true);
    let id = enter_prebreak(&mut engine);
    engine.handle(Command::StartBreak(id), 55_000, signals(55_000));
    let effects = engine.handle(Command::Tick, 60_000, signals(60_000));
    assert!(effects.contains(&EngineEffect::OsLockNotConfirmed));

    let locked = ActivitySignals {
        session_locked: true,
        ..signals(65_000)
    };
    engine.handle(Command::Tick, 65_000, locked);
    engine.handle(Command::Tick, 75_000, signals(75_000));
    let today = engine.snapshot(None).today;
    assert_eq!((today.reminded, today.completed, today.skipped), (0, 0, 0));
}

#[test]
fn a_disconnection_does_not_confirm_the_lock_request() {
    let mut engine = engine(BreakMode::OsLock, true);
    engine.handle(Command::BreakNow, 0, signals(0));
    let disconnected = ActivitySignals {
        session_disconnected: true,
        ..signals(500)
    };
    let effects = engine.handle(Command::Tick, 500, disconnected);
    assert!(effects.contains(&EngineEffect::OsLockNotConfirmed));
    engine.handle(Command::Tick, 8_000, signals(8_000));
    assert_eq!(engine.snapshot(None).today.completed, 0);
}

#[test]
fn clearing_stats_during_break_preserves_the_timer_and_discards_the_old_result() {
    let mut engine = engine(BreakMode::Gentle, false);
    engine.handle(Command::Tick, 60_000, signals(60_000));
    let id = engine.snapshot(None).opportunity_id.unwrap();
    engine.handle(Command::StartBreak(id), 60_000, signals(60_000));
    engine.handle(Command::ClearStats, 60_000, signals(60_000));
    assert_eq!(engine.snapshot(None).phase, Phase::BreakActive);
    engine.handle(Command::Tick, 65_000, signals(65_000));
    let snapshot = engine.snapshot(None);
    assert_eq!(snapshot.phase, Phase::Working);
    assert_eq!(
        (
            snapshot.today.reminded,
            snapshot.today.completed,
            snapshot.today.completed_reminded
        ),
        (0, 0, 0)
    );

    engine.handle(Command::Tick, 125_000, signals(125_000));
    let id = engine.snapshot(None).opportunity_id.unwrap();
    engine.handle(Command::StartBreak(id), 125_000, signals(125_000));
    engine.handle(Command::Tick, 130_000, signals(130_000));
    assert_eq!(engine.snapshot(None).today.completion_rate, Some(100));
}

#[test]
fn clear_stats_also_excludes_a_waiting_windows_lock() {
    let mut engine = engine(BreakMode::OsLock, true);
    let id = enter_prebreak(&mut engine);
    engine.handle(Command::StartBreak(id), 56_000, signals(56_000));
    engine.handle(Command::ClearStats, 56_100, signals(56_100));
    let locked = ActivitySignals {
        session_locked: true,
        ..signals(56_500)
    };
    engine.handle(Command::Tick, 56_500, locked);
    engine.handle(Command::Tick, 61_500, signals(61_500));
    let today = engine.snapshot(None).today;
    assert_eq!((today.reminded, today.completed, today.skipped), (0, 0, 0));
}

#[test]
fn a_settings_command_does_not_drop_elapsed_work_time() {
    let mut engine = engine(BreakMode::Gentle, false);
    let settings = engine.settings().clone();
    engine.handle(Command::UpdateSettings(settings), 900, signals(900));
    engine.handle(Command::Tick, 1_000, signals(1_000));
    let snapshot = engine.snapshot(None);
    assert_eq!(
        (snapshot.remaining_ms, snapshot.today.work_ms),
        (59_000, 1_000)
    );
}

#[test]
fn pausing_at_the_deadline_takes_precedence_over_the_lock() {
    let mut engine = engine(BreakMode::OsLock, true);
    enter_prebreak(&mut engine);
    let effects = engine.handle(Command::TogglePause, 60_000, signals(60_000));
    assert!(!effects.contains(&EngineEffect::TriggerOsLock));
    let effects = engine.handle(Command::Resume, 61_000, signals(61_000));
    assert!(!effects.contains(&EngineEffect::TriggerOsLock));
    let effects = engine.handle(Command::Tick, 62_000, signals(62_000));
    assert!(effects.contains(&EngineEffect::ShowPreBreak));
    assert!(!effects.contains(&EngineEffect::TriggerOsLock));
}

#[test]
fn writes_refuse_newer_primary_and_backup_schemas() {
    let dir = std::env::temp_dir().join(format!("eyepause-schema-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let settings = dir.join("settings.json");
    let stats_backup = dir.join("stats.json.bak");
    let future_settings = br#"{"schema_version":2,"break_mode":"new_mode"}"#;
    let future_stats = br#"{"schema_version":2,"buckets":[{"future_key":13}]}"#;
    fs::write(&settings, future_settings).unwrap();
    fs::write(&stats_backup, future_stats).unwrap();
    let storage = Storage::new(dir.clone());
    assert!(storage.load_settings().read_only);
    assert!(storage.load_stats().read_only);
    assert_eq!(
        storage
            .save_settings(&Settings::default())
            .unwrap_err()
            .kind(),
        io::ErrorKind::Unsupported
    );
    assert_eq!(
        storage
            .save_stats(&StatsStore::default())
            .unwrap_err()
            .kind(),
        io::ErrorKind::Unsupported
    );
    assert_eq!(
        storage
            .clear_stats(&StatsStore::default())
            .unwrap_err()
            .kind(),
        io::ErrorKind::Unsupported
    );
    assert_eq!(fs::read(&settings).unwrap(), future_settings);
    assert_eq!(fs::read(&stats_backup).unwrap(), future_stats);
    assert!(!dir.join("settings.json.corrupt").exists());
    assert!(!dir.join("stats.json").exists());
    fs::remove_file(settings).unwrap();
    fs::remove_file(stats_backup).unwrap();
    fs::remove_dir(dir).unwrap();
}
