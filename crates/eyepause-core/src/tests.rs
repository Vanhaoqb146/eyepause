use crate::{
    ActivitySignals, BreakKind, BreakMode, Command, DisplayStatus, Engine, EngineEffect, Phase,
    Preset, ReminderSchedule, RemindersStore, Settings, StatsStore, Storage, TaskReminderInput,
};

fn base_signals(now_wall_ms: i64) -> ActivitySignals {
    ActivitySignals {
        idle_ms: 0,
        fullscreen: false,
        excluded_app: None,
        dnd: false,
        session_locked: false,
        session_disconnected: false,
        system_sleeping: false,
        local_date: "2026-12-29".to_owned(),
        local_minutes_of_day: 14 * 60,
        now_wall_epoch_ms: now_wall_ms,
    }
}

fn step(engine: &mut Engine, now_awake: &mut u64, delta_ms: u64, sig: ActivitySignals) -> Vec<EngineEffect> {
    *now_awake += delta_ms;
    engine.handle(Command::Tick, *now_awake, sig)
}

#[test]
fn gentle_full_cycle_with_prebreak_records_stats() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.short_break_seconds = 10;
    settings.pre_break_seconds = 5;
    settings.sound_on_end = true;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);

    // Work for 55s -> 5s left -> enters PreBreak keeping exact 60s total work cycle
    let fx = step(&mut engine, &mut now, 55_000, base_signals(55_000));
    assert!(fx.contains(&EngineEffect::ShowPreBreak));
    assert_eq!(engine.snapshot(None).phase, Phase::PreBreak);
    assert_eq!(engine.snapshot(None).remaining_ms, 5_000);

    // Final 5s of pre-break -> enters BreakPending and shows gentle reminder
    let fx = step(&mut engine, &mut now, 5_000, base_signals(60_000));
    assert!(fx.contains(&EngineEffect::ShowGentleReminder));
    let snap = engine.snapshot(None);
    assert_eq!(snap.phase, Phase::BreakPending);
    assert_eq!(snap.today.reminded, 1);
    assert_eq!(snap.today.work_ms, 60_000);
    let opp_id = snap.opportunity_id.unwrap();

    // Start break and complete 10s
    engine.handle(Command::StartBreak(opp_id), now, base_signals(60_000));
    let fx = step(&mut engine, &mut now, 10_000, base_signals(70_000));
    assert!(fx.contains(&EngineEffect::HideVisuals));
    assert!(fx.iter().any(|e| matches!(e, EngineEffect::PlaySound(_, _))));
    let snap = engine.snapshot(None);
    assert_eq!(snap.phase, Phase::Working);
    assert_eq!(snap.today.completed, 1);
    assert_eq!(snap.today.completed_reminded, 1);
    assert_eq!(snap.today.completion_rate, Some(100));
    assert_eq!(snap.streak_current, 1);
}

#[test]
fn overlay_lock_starts_immediately_after_prebreak() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.short_break_seconds = 15;
    settings.break_mode = BreakMode::OverlayLock;
    settings.pre_break_enabled = false; // Safety enforces pre-break warning anyway
    settings.pre_break_seconds = 5;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    let fx = step(&mut engine, &mut now, 55_000, base_signals(55_000));
    assert!(fx.contains(&EngineEffect::ShowPreBreak));
    assert_eq!(engine.snapshot(None).phase, Phase::PreBreak);

    let fx = step(&mut engine, &mut now, 5_000, base_signals(60_000));
    assert!(fx.contains(&EngineEffect::ShowOverlayLock));
    assert_eq!(engine.snapshot(None).phase, Phase::BreakActive);

    let fx = step(&mut engine, &mut now, 15_000, base_signals(75_000));
    assert!(fx.contains(&EngineEffect::HideVisuals));
    assert_eq!(engine.snapshot(None).today.completed, 1);
}

#[test]
fn prebreak_dismiss_cancels_break_and_restarts_work() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.break_mode = BreakMode::OverlayLock;
    settings.pre_break_seconds = 10;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    let fx = step(&mut engine, &mut now, 50_000, base_signals(50_000));
    assert!(fx.contains(&EngineEffect::ShowPreBreak));
    let id = engine.snapshot(None).opportunity_id.unwrap();

    // User clicks × on pre-break pill
    let fx = engine.handle(Command::Skip(id), now, base_signals(51_000));
    assert!(fx.contains(&EngineEffect::HideVisuals));
    let snap = engine.snapshot(None);
    assert_eq!(snap.phase, Phase::Working);
    assert_eq!(snap.remaining_ms, 60_000);
    assert_eq!(snap.today.skipped, 1);
}

#[test]
fn os_lock_triggers_and_records_completion_on_unlock() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.short_break_seconds = 20;
    settings.break_mode = BreakMode::OsLock;
    settings.pre_break_seconds = 5;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    step(&mut engine, &mut now, 55_000, base_signals(55_000));
    let fx = step(&mut engine, &mut now, 5_000, base_signals(60_000));
    assert!(fx.contains(&EngineEffect::TriggerOsLock));

    // Windows reports locked at 60.5s, unlocked after 25.5s
    let mut locked = base_signals(60_500);
    locked.session_locked = true;
    engine.handle(Command::Tick, now + 500, locked);
    now += 500;

    let unlocked = base_signals(86_000);
    engine.handle(Command::Tick, now + 25_500, unlocked);
    let snap = engine.snapshot(None);
    assert_eq!(snap.today.reminded, 1);
    assert_eq!(snap.today.completed, 1);
    assert_eq!(snap.today.skipped, 0);
}

#[test]
fn os_lock_early_unlock_records_skip() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.short_break_seconds = 20;
    settings.break_mode = BreakMode::OsLock;
    settings.pre_break_seconds = 5;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    step(&mut engine, &mut now, 55_000, base_signals(55_000));
    step(&mut engine, &mut now, 5_000, base_signals(60_000));

    let mut locked = base_signals(60_100);
    locked.session_locked = true;
    engine.handle(Command::Tick, now + 100, locked);
    now += 100;

    // Unlocked after only 3 seconds
    engine.handle(Command::Tick, now + 3_000, base_signals(63_100));
    let snap = engine.snapshot(None);
    assert_eq!(snap.today.reminded, 1);
    assert_eq!(snap.today.completed, 0);
    assert_eq!(snap.today.skipped, 1);
}

#[test]
fn long_break_rotation_and_optional_os_lock() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.short_break_seconds = 5;
    settings.long_break_enabled = true;
    settings.long_break_every_cycles = 2;
    settings.long_break_minutes = 3;
    settings.long_break_os_lock = true;
    settings.pre_break_enabled = false;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);

    // Complete 2 short breaks
    for _ in 0..2 {
        let t1 = (now + 60_000) as i64;
        step(&mut engine, &mut now, 60_000, base_signals(t1));
        let id = engine.snapshot(None).opportunity_id.unwrap();
        engine.handle(Command::StartBreak(id), now, base_signals(now as i64));
        let t2 = (now + 5_000) as i64;
        step(&mut engine, &mut now, 5_000, base_signals(t2));
    }

    let snap = engine.snapshot(None);
    assert_eq!(snap.break_kind, BreakKind::Long);
    assert_eq!(snap.effective_break_mode, BreakMode::OsLock);
}

#[test]
fn snooze_and_skip_are_idempotent_by_opportunity_id() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.pre_break_enabled = false;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    step(&mut engine, &mut now, 60_000, base_signals(60_000));
    let id = engine.snapshot(None).opportunity_id.unwrap();

    // Wrong ID is ignored
    engine.handle(Command::Skip(id + 99), now, base_signals(60_000));
    assert_eq!(engine.snapshot(None).phase, Phase::BreakPending);

    // Valid snooze transitions to Snoozed
    engine.handle(Command::Snooze(id, Some(5)), now, base_signals(60_000));
    assert_eq!(engine.snapshot(None).phase, Phase::Snoozed);
    assert_eq!(engine.snapshot(None).today.snoozed, 1);

    // Duplicate snooze on Snoozed phase is ignored
    engine.handle(Command::Snooze(id, Some(5)), now, base_signals(61_000));
    assert_eq!(engine.snapshot(None).today.snoozed, 1);

    // Skip cancels opportunity
    engine.handle(Command::Skip(id), now, base_signals(62_000));
    assert_eq!(engine.snapshot(None).phase, Phase::Working);
    assert_eq!(engine.snapshot(None).today.skipped, 1);

    // Repeated skip is no-op
    engine.handle(Command::Skip(id), now, base_signals(63_000));
    assert_eq!(engine.snapshot(None).today.skipped, 1);
}

#[test]
fn smart_idle_reset_restarts_work_cycle_after_long_away() {
    let mut settings = Settings::default();
    settings.work_minutes = 20;
    settings.idle_enabled = true;
    settings.idle_minutes = 2;
    settings.smart_reset_enabled = true;
    settings.smart_reset_minutes = 5;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    step(&mut engine, &mut now, 15 * 60_000, base_signals(15 * 60_000));
    assert_eq!(engine.snapshot(None).remaining_ms, 5 * 60_000);

    // Go idle at 15m (idle_ms = 2m)
    let mut idle_sig = base_signals(17 * 60_000);
    idle_sig.idle_ms = 2 * 60_000;
    engine.handle(Command::Tick, now + 120_000, idle_sig);
    now += 120_000;
    assert_eq!(engine.snapshot(None).display_status, DisplayStatus::Idle);

    // Return at 22m (away 7 minutes >= 5 min threshold)
    let back_sig = base_signals(22 * 60_000);
    engine.handle(Command::Tick, now + 5 * 60_000, back_sig);
    assert_eq!(engine.snapshot(None).remaining_ms, 20 * 60_000);
}

#[test]
fn focus_deferral_and_manual_break_override() {
    let mut settings = Settings::default();
    settings.work_minutes = 1;
    settings.excluded_apps = vec!["zoom.exe".to_owned()];
    settings.pause_on_fullscreen = true;
    settings.respect_dnd = true;
    settings.pre_break_enabled = false;

    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    let mut meeting = base_signals(60_000);
    meeting.excluded_app = Some("zoom.exe".to_owned());

    let fx = step(&mut engine, &mut now, 60_000, meeting.clone());
    assert!(!fx.contains(&EngineEffect::ShowGentleReminder));
    assert_eq!(
        engine.snapshot(Some(&meeting)).display_status,
        DisplayStatus::FocusDeferred
    );

    // Manual break overrides deferral
    let fx = engine.handle(Command::BreakNow, now, meeting);
    assert!(fx.contains(&EngineEffect::ShowGentleReminder));
}

#[test]
fn active_hours_supports_normal_and_overnight_windows() {
    let mut settings = Settings::default();
    settings.active_hours_enabled = true;
    settings.active_start_minutes = 8 * 60;
    settings.active_end_minutes = 22 * 60;
    assert!(settings.is_within_active_hours(8 * 60));
    assert!(settings.is_within_active_hours(21 * 60 + 59));
    assert!(!settings.is_within_active_hours(22 * 60));
    assert!(!settings.is_within_active_hours(7 * 60 + 59));

    settings.active_start_minutes = 22 * 60;
    settings.active_end_minutes = 6 * 60;
    assert!(settings.is_within_active_hours(23 * 60));
    assert!(settings.is_within_active_hours(2 * 60));
    assert!(!settings.is_within_active_hours(12 * 60));
}

#[test]
fn timed_pause_expires_cleanly() {
    let mut settings = Settings::default();
    settings.work_minutes = 20;
    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);

    engine.handle(Command::PauseForMinutes(30), now, base_signals(0));
    assert_eq!(engine.snapshot(None).display_status, DisplayStatus::Paused);

    step(&mut engine, &mut now, 29 * 60_000, base_signals(29 * 60_000));
    assert_eq!(engine.snapshot(None).display_status, DisplayStatus::Paused);

    step(&mut engine, &mut now, 60_000, base_signals(30 * 60_000));
    assert_eq!(engine.snapshot(None).display_status, DisplayStatus::Working);
    assert_eq!(engine.snapshot(None).remaining_ms, 20 * 60_000);
}

#[test]
fn presets_and_sanitization_work() {
    let mut s = Settings::default();
    s.apply_preset(Preset::Pomodoro255);
    assert_eq!(s.work_minutes, 25);
    assert_eq!(s.short_break_seconds, 300);

    s.work_minutes = 999;
    s.excluded_apps = vec!["Zoom".to_owned(), "zoom.exe".to_owned(), "  ".to_owned()];
    let clean = s.sanitized();
    assert_eq!(clean.work_minutes, 180);
    assert_eq!(clean.excluded_apps, vec!["zoom.exe".to_owned()]);
}

#[test]
fn streaks_and_weekly_summary_monday_to_sunday() {
    let mut store = StatsStore::default();
    store.record_completed("2026-12-27", false);
    store.record_completed("2026-12-28", true);
    store.record_reminded("2026-12-28");
    store.record_completed("2026-12-29", true);
    store.record_reminded("2026-12-29");
    store.record_reminded("2026-12-29"); // 2/3 reminded completed

    let streaks = store.streaks("2026-12-29");
    assert_eq!(streaks.current, 3);
    assert_eq!(streaks.best, 3);

    // 2026-12-29 is Tuesday -> Monday is 2026-12-28
    let week = store.weekly_summary("2026-12-29");
    assert_eq!(week.days.len(), 7);
    assert_eq!(week.days[0].date, "2026-12-28");
    assert_eq!(week.completed_reminded, 2);
    assert_eq!(week.reminded, 3);
    assert_eq!(week.completion_rate, Some(67));
}

#[test]
fn storage_atomic_roundtrip_corrupt_backup_and_clear() {
    let dir = std::env::temp_dir().join(format!(
        "eyepause-storage-test-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let storage = Storage::new(dir.clone());

    let mut stats = StatsStore::default();
    stats.record_completed("2026-12-29", true);
    stats.record_reminded("2026-12-29");
    storage.save_stats(&stats).unwrap();
    // Save a second time to populate .bak
    stats.record_completed("2026-12-29", true);
    storage.save_stats(&stats).unwrap();

    // Corrupt primary file
    std::fs::write(dir.join("stats.json"), b"{not valid json").unwrap();
    let recovered = storage.load_stats();
    assert!(recovered.warning.is_some());
    assert_eq!(recovered.value.today_summary("2026-12-29").completed, 1);
    assert!(dir.join("stats.json.corrupt").exists());

    // Clear removes backup so wiped stats cannot resurrect
    let mut empty = StatsStore::default();
    empty.clear();
    storage.clear_stats(&empty).unwrap();
    assert!(!dir.join("stats.json.bak").exists());
    let reloaded = storage.load_stats();
    assert_eq!(reloaded.value.today_summary("2026-12-29").completed, 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn updating_work_duration_updates_current_working_cycle() {
    let settings = Settings::default();
    let mut now = 0;
    let mut engine = Engine::new(settings, StatsStore::default(), now, base_signals(0), None);
    step(&mut engine, &mut now, 5 * 60_000, base_signals(5 * 60_000));
    assert_eq!(engine.snapshot(None).remaining_ms, 15 * 60_000);

    let mut updated = engine.settings().clone();
    updated.work_minutes = 45;
    updated.short_break_seconds = 300;
    engine.handle(Command::UpdateSettings(updated), now, base_signals(5 * 60_000));

    let snap = engine.snapshot(None);
    assert_eq!(snap.remaining_ms, 45 * 60_000);
    assert_eq!(snap.total_ms, 45 * 60_000);
    assert_eq!(snap.settings.short_break_seconds, 300);
}

#[test]
fn task_reminder_countdown_triggers_snoozes_completes_and_persists() {
    let dir = std::env::temp_dir().join(format!(
        "eyepause-reminders-test-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let storage = Storage::new(dir.clone());

    let mut now_awake = 0u64;
    let wall0 = 1_798_527_600_000i64; // whole minute boundary
    let mut engine = Engine::new(Settings::default(), StatsStore::default(), now_awake, base_signals(wall0), None);

    let fx = engine.handle(
        Command::AddTaskReminder(TaskReminderInput {
            title: "  Uống   nước ".to_owned(),
            schedule: ReminderSchedule::Countdown { delay_minutes: 10 },
            sound_enabled: true,
        }),
        now_awake,
        base_signals(wall0),
    );
    assert!(fx.contains(&EngineEffect::SaveReminders));
    assert_eq!(engine.reminders().items.len(), 1);
    assert_eq!(engine.reminders().items[0].title, "Uống nước");
    let id = engine.reminders().items[0].id;

    // 9m59s: not due yet
    let fx = step(&mut engine, &mut now_awake, 9 * 60_000 + 59_000, base_signals(wall0 + 9 * 60_000 + 59_000));
    assert!(!fx.contains(&EngineEffect::ShowTaskReminder));
    assert!(engine.snapshot(None).active_task.is_none());

    // 10m00s: due and plays sound once
    let fx = step(&mut engine, &mut now_awake, 1_000, base_signals(wall0 + 10 * 60_000));
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));
    assert!(fx.iter().any(|e| matches!(e, EngineEffect::PlaySound(_, _))));
    assert_eq!(engine.snapshot(None).active_task.as_ref().unwrap().id, id);

    // Snooze 5 minutes
    let fx = engine.handle(Command::SnoozeTaskReminder(id, 5), now_awake, base_signals(wall0 + 10 * 60_000));
    assert!(fx.contains(&EngineEffect::HideTaskReminder));
    assert!(engine.snapshot(None).active_task.is_none());

    // 5m later: re-triggers
    let fx = step(&mut engine, &mut now_awake, 5 * 60_000, base_signals(wall0 + 15 * 60_000));
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));

    // Complete -> persisted
    let fx = engine.handle(Command::CompleteTaskReminder(id), now_awake, base_signals(wall0 + 15 * 60_000));
    assert!(fx.contains(&EngineEffect::HideTaskReminder));
    assert!(fx.contains(&EngineEffect::SaveReminders));
    assert!(engine.reminders().items[0].completed);
    assert!(!engine.reminders().items[0].enabled);

    storage.save_reminders(engine.reminders()).unwrap();
    let loaded = storage.load_reminders();
    assert_eq!(loaded.value.items.len(), 1);
    assert!(loaded.value.items[0].completed);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn task_reminder_daily_and_workdays_handle_sleep_grace_and_next_slot() {
    // 2027-01-01 is Friday
    let wall0 = 1_798_786_800_000i64;
    let mut sig = ActivitySignals {
        local_date: "2027-01-01".to_owned(),
        local_minutes_of_day: 14 * 60, // 14:00
        now_wall_epoch_ms: wall0,
        ..Default::default()
    };
    let mut now_awake = 0u64;
    let mut engine = Engine::new(Settings::default(), StatsStore::default(), now_awake, sig.clone(), None);

    // Workdays reminder at 14:30
    engine.handle(
        Command::AddTaskReminder(TaskReminderInput {
            title: "Gửi báo cáo".to_owned(),
            schedule: ReminderSchedule::Workdays { minutes_of_day: 14 * 60 + 30 },
            sound_enabled: false,
        }),
        now_awake,
        sig.clone(),
    );
    let id = engine.reminders().items[0].id;

    // Sleep across 14:30 -> wake up at 14:50 (20 min late, within 2h grace)
    sig.local_minutes_of_day = 14 * 60 + 50;
    sig.now_wall_epoch_ms = wall0 + 50 * 60_000;
    let fx = step(&mut engine, &mut now_awake, 1_000, sig.clone());
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));
    assert_eq!(engine.snapshot(None).active_task.as_ref().unwrap().late_minutes, 20);

    // Completing on Friday advances Workdays schedule to Monday 2027-01-04 (+3 days)
    engine.handle(Command::CompleteTaskReminder(id), now_awake, sig.clone());
    let next_due = engine.reminders().items[0].next_due_epoch_ms.unwrap();
    let expected_monday = wall0 + (3 * 1440 + 30) * 60_000;
    assert_eq!(next_due, expected_monday);

    // If PC stayed off well past Monday 14:30 + 2h (e.g., Monday 18:00), poll_due skips stale slot to Tuesday
    sig.local_date = "2027-01-04".to_owned();
    sig.local_minutes_of_day = 18 * 60;
    sig.now_wall_epoch_ms = wall0 + (3 * 1440 + 4 * 60) * 60_000;
    let fx = step(&mut engine, &mut now_awake, 1_000, sig.clone());
    assert!(!fx.contains(&EngineEffect::ShowTaskReminder));
    assert!(fx.contains(&EngineEffect::SaveReminders));
    let tuesday_due = engine.reminders().items[0].next_due_epoch_ms.unwrap();
    assert_eq!(tuesday_due, wall0 + (4 * 1440 + 30) * 60_000);
}

#[test]
fn task_reminder_ignores_eye_pause_and_defers_around_break_active_and_dnd() {
    let mut settings = Settings::default();
    settings.break_mode = BreakMode::OverlayLock;
    settings.respect_dnd = true;
    let wall0 = 1_798_527_600_000i64;
    let mut now_awake = 0u64;
    let mut store = RemindersStore::default();
    store.add(
        TaskReminderInput {
            title: "Họp daily".to_owned(),
            schedule: ReminderSchedule::Countdown { delay_minutes: 5 },
            sound_enabled: true,
        },
        "2026-12-29",
        14 * 60,
        wall0,
    );

    let mut engine = Engine::new(settings, StatsStore::default(), now_awake, base_signals(wall0), None)
        .with_reminders(store, false);

    // Pause eye-care reminders: task reminders STILL trigger!
    engine.handle(Command::TogglePause, now_awake, base_signals(wall0));
    let fx = step(&mut engine, &mut now_awake, 5 * 60_000, base_signals(wall0 + 5 * 60_000));
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));

    // DND activates -> task popup hides cleanly
    let mut dnd_sig = base_signals(wall0 + 5 * 60_000 + 5_000);
    dnd_sig.dnd = true;
    let fx = step(&mut engine, &mut now_awake, 5_000, dnd_sig);
    assert!(fx.contains(&EngineEffect::HideTaskReminder));

    // DND clears -> task popup re-surfaces WITHOUT replaying duplicate sound for the same occurrence
    let fx = step(&mut engine, &mut now_awake, 5_000, base_signals(wall0 + 5 * 60_000 + 10_000));
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));
    assert!(!fx.iter().any(|e| matches!(e, EngineEffect::PlaySound(_, _))));

    // Manual OverlayLock break starts -> task popup hides, then re-surfaces when break finishes
    let fx = engine.handle(Command::BreakNow, now_awake, base_signals(wall0 + 5 * 60_000 + 10_000));
    assert!(fx.contains(&EngineEffect::ShowOverlayLock));
    assert!(fx.contains(&EngineEffect::HideTaskReminder));

    let fx = step(&mut engine, &mut now_awake, 20_000, base_signals(wall0 + 5 * 60_000 + 30_000));
    assert!(fx.contains(&EngineEffect::HideVisuals));
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));
}

#[test]
fn task_reminder_interval_reschedules_on_complete_and_dismiss() {
    let wall0 = 1_798_527_600_000i64;
    let mut now_awake = 0u64;
    let mut engine = Engine::new(Settings::default(), StatsStore::default(), now_awake, base_signals(wall0), None);
    engine.handle(
        Command::AddTaskReminder(TaskReminderInput {
            title: "Uống nước".to_owned(),
            schedule: ReminderSchedule::Interval { every_minutes: 30 },
            sound_enabled: false,
        }),
        now_awake,
        base_signals(wall0),
    );
    let id = engine.reminders().items[0].id;

    let fx = step(&mut engine, &mut now_awake, 30 * 60_000, base_signals(wall0 + 30 * 60_000));
    assert!(fx.contains(&EngineEffect::ShowTaskReminder));

    engine.handle(Command::DismissTaskReminder(id), now_awake, base_signals(wall0 + 30 * 60_000));
    assert_eq!(
        engine.reminders().items[0].next_due_epoch_ms,
        Some(wall0 + 60 * 60_000)
    );
}
