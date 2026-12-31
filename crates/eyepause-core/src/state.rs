use crate::reminders::{ActiveTaskPopup, RemindersStore, TaskReminder, TaskReminderInput};
use crate::settings::{BreakMode, Settings, SoundPreset};
use crate::stats::{DaySummary, StatsStore, WeeklySummary};
use serde::{Deserialize, Serialize};

const OS_LOCK_CONFIRM_TIMEOUT_MS: u64 = 5_000;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Working,
    PreBreak,
    BreakPending,
    BreakActive,
    Snoozed,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BreakKind {
    Short,
    Long,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DisplayStatus {
    Working,
    Paused,
    Idle,
    Suspended,
    FocusDeferred,
    QuietHours,
    PreBreak,
    BreakPending,
    BreakActive,
    Snoozed,
}

#[derive(Clone, Debug)]
pub struct ActivitySignals {
    pub idle_ms: u64,
    pub fullscreen: bool,
    pub excluded_app: Option<String>,
    pub dnd: bool,
    pub session_locked: bool,
    pub session_disconnected: bool,
    pub system_sleeping: bool,
    pub local_date: String,
    pub local_minutes_of_day: u16,
    pub now_wall_epoch_ms: i64,
}

impl Default for ActivitySignals {
    fn default() -> Self {
        Self {
            idle_ms: 0,
            fullscreen: false,
            excluded_app: None,
            dnd: false,
            session_locked: false,
            session_disconnected: false,
            system_sleeping: false,
            local_date: "2026-01-01".to_owned(),
            local_minutes_of_day: 12 * 60,
            now_wall_epoch_ms: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Command {
    Tick,
    BreakNow,
    StartBreak(u64),
    Snooze(u64, Option<u32>),
    Skip(u64),
    TogglePause,
    PauseForMinutes(u32),
    Resume,
    ResetCycle,
    UpdateSettings(Settings),
    CompleteOnboarding(Settings),
    ClearStats,
    AddTaskReminder(TaskReminderInput),
    UpdateTaskReminder(u64, TaskReminderInput),
    ToggleTaskReminder(u64),
    DeleteTaskReminder(u64),
    ClearCompletedTaskReminders,
    CompleteTaskReminder(u64),
    SnoozeTaskReminder(u64, u32),
    DismissTaskReminder(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineEffect {
    ShowPreBreak,
    ShowGentleReminder,
    ShowOverlayLock,
    HideVisuals,
    ShowTaskReminder,
    HideTaskReminder,
    TriggerOsLock,
    OsLockNotConfirmed,
    PlaySound(SoundPreset, u8),
    SyncAutostart(bool),
    SyncHotkeys(bool),
    SaveSettings,
    SaveStats(bool),
    SaveReminders,
    WipeStatsStorage,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EngineSnapshot {
    pub revision: u64,
    pub phase: Phase,
    pub display_status: DisplayStatus,
    pub break_kind: BreakKind,
    pub effective_break_mode: BreakMode,
    pub opportunity_id: Option<u64>,
    pub remaining_ms: u64,
    pub total_ms: u64,
    pub fraction: f32,
    pub next_break_wall_ms: Option<i64>,
    pub paused_until_wall_ms: Option<i64>,
    pub cycle_index: u32,
    pub cycles_per_long_break: u32,
    pub excluded_app_name: Option<String>,
    pub settings: Settings,
    pub today: DaySummary,
    pub week: WeeklySummary,
    pub streak_current: u32,
    pub streak_best: u32,
    pub storage_error: Option<String>,
    pub reminders: Vec<TaskReminder>,
    pub active_task: Option<ActiveTaskPopup>,
}

struct Opportunity {
    id: u64,
    cohort_date: String,
    from_reminder: bool,
    reminded_recorded: bool,
    manual_override: bool,
    stats_epoch: u64,
}

struct PendingOsLock {
    opportunity: Opportunity,
    min_lock_ms: u64,
    requested_at_ms: u64,
    confirmed_at_ms: Option<u64>,
}

impl Opportunity {
    fn mark_reminded(&mut self, current_epoch: u64) -> bool {
        if self.stats_epoch != current_epoch || !self.from_reminder || self.reminded_recorded {
            return false;
        }
        self.reminded_recorded = true;
        true
    }
}

pub struct Engine {
    settings: Settings,
    stats: StatsStore,
    phase: Phase,
    break_kind: BreakKind,
    remaining_ms: u64,
    cycle_total_ms: u64,
    work_duration_snapshot_ms: u64,
    short_break_snapshot_ms: u64,
    long_break_snapshot_ms: u64,
    last_awake_ms: u64,
    manual_pause: bool,
    pause_remaining_ms: Option<u64>,
    cycle_index: u32,
    next_opportunity_id: u64,
    opportunity: Option<Opportunity>,
    away_started_wall_ms: Option<i64>,
    pre_break_visible: bool,
    gentle_shown_ms: u64,
    pending_os_lock: Option<PendingOsLock>,
    last_signals: ActivitySignals,
    revision: u64,
    stats_dirty: bool,
    ms_since_last_flush: u64,
    storage_error: Option<String>,
    reminders: RemindersStore,
    reminders_read_only: bool,
    active_task: Option<ActiveTaskPopup>,
    task_popup_shown: bool,
    task_sound_played_for: Option<(u64, i64)>,
}

impl Engine {
    pub fn new(
        settings: Settings,
        stats: StatsStore,
        now_awake_ms: u64,
        signals: ActivitySignals,
        storage_error: Option<String>,
    ) -> Self {
        let settings = settings.sanitized();
        let work_ms = u64::from(settings.work_minutes) * 60_000;
        let short_ms = u64::from(settings.short_break_seconds) * 1_000;
        let long_ms = u64::from(settings.long_break_minutes) * 60_000;
        Self {
            settings,
            stats,
            phase: Phase::Working,
            break_kind: BreakKind::Short,
            remaining_ms: work_ms,
            cycle_total_ms: work_ms,
            work_duration_snapshot_ms: work_ms,
            short_break_snapshot_ms: short_ms,
            long_break_snapshot_ms: long_ms,
            last_awake_ms: now_awake_ms,
            manual_pause: false,
            pause_remaining_ms: None,
            cycle_index: 0,
            next_opportunity_id: 1,
            opportunity: None,
            away_started_wall_ms: None,
            pre_break_visible: false,
            gentle_shown_ms: 0,
            pending_os_lock: None,
            last_signals: signals,
            revision: 1,
            stats_dirty: false,
            ms_since_last_flush: 0,
            storage_error,
            reminders: RemindersStore::default(),
            reminders_read_only: false,
            active_task: None,
            task_popup_shown: false,
            task_sound_played_for: None,
        }
    }

    pub fn with_reminders(mut self, mut reminders: RemindersStore, read_only: bool) -> Self {
        reminders.sanitize_after_load(
            &self.last_signals.local_date,
            self.last_signals.local_minutes_of_day,
            self.last_signals.now_wall_epoch_ms,
        );
        self.reminders = reminders;
        self.reminders_read_only = read_only;
        self
    }

    pub fn reminders(&self) -> &RemindersStore {
        &self.reminders
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn stats(&self) -> &StatsStore {
        &self.stats
    }

    pub fn set_storage_error(&mut self, error: Option<String>) {
        self.storage_error = error;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn mark_stats_flushed(&mut self) {
        self.stats_dirty = false;
        self.ms_since_last_flush = 0;
    }

    pub fn cancel_unconfirmed_os_lock(&mut self) -> bool {
        if self.pending_os_lock.as_ref().is_some_and(|pending| pending.confirmed_at_ms.is_none()) {
            self.pending_os_lock = None;
            return true;
        }
        false
    }

    pub fn current_break_duration_ms(&self) -> u64 {
        match self.break_kind {
            BreakKind::Short => self.short_break_snapshot_ms,
            BreakKind::Long => self.long_break_snapshot_ms,
        }
    }

    pub fn effective_break_mode(&self) -> BreakMode {
        if self.break_kind == BreakKind::Long && self.settings.long_break_os_lock {
            BreakMode::OsLock
        } else {
            self.settings.break_mode
        }
    }

    fn is_idle(&self, signals: &ActivitySignals) -> bool {
        self.settings.idle_enabled
            && signals.idle_ms >= u64::from(self.settings.idle_minutes) * 60_000
    }

    fn is_suspended(signals: &ActivitySignals) -> bool {
        signals.session_locked || signals.session_disconnected || signals.system_sleeping
    }

    fn is_focus_deferred(&self, signals: &ActivitySignals) -> bool {
        let fs = self.settings.pause_on_fullscreen && signals.fullscreen;
        let dnd = self.settings.respect_dnd && signals.dnd;
        let app = self
            .settings
            .is_app_excluded(signals.excluded_app.as_deref())
            .is_some();
        fs || dnd || app
    }

    fn is_quiet_hours(&self, signals: &ActivitySignals) -> bool {
        !self
            .settings
            .is_within_active_hours(signals.local_minutes_of_day)
    }

    fn display_status(&self, signals: &ActivitySignals) -> DisplayStatus {
        if Self::is_suspended(signals) {
            return DisplayStatus::Suspended;
        }
        if self.manual_pause {
            return DisplayStatus::Paused;
        }
        if self.is_quiet_hours(signals)
            && !self
                .opportunity
                .as_ref()
                .is_some_and(|o| o.manual_override)
        {
            return DisplayStatus::QuietHours;
        }
        if self.is_idle(signals) && self.phase != Phase::BreakActive {
            return DisplayStatus::Idle;
        }
        match self.phase {
            Phase::Working => DisplayStatus::Working,
            Phase::PreBreak if self.is_focus_deferred(signals) => DisplayStatus::FocusDeferred,
            Phase::PreBreak => DisplayStatus::PreBreak,
            Phase::BreakPending => {
                let manual = self
                    .opportunity
                    .as_ref()
                    .is_some_and(|o| o.manual_override);
                if !manual && self.is_focus_deferred(signals) {
                    DisplayStatus::FocusDeferred
                } else {
                    DisplayStatus::BreakPending
                }
            }
            Phase::BreakActive => DisplayStatus::BreakActive,
            Phase::Snoozed => DisplayStatus::Snoozed,
        }
    }

    pub fn handle(
        &mut self,
        cmd: Command,
        now_awake_ms: u64,
        signals: ActivitySignals,
    ) -> Vec<EngineEffect> {
        let mut effects = Vec::new();
        let now_awake_ms = now_awake_ms.max(self.last_awake_ms);
        let raw_delta = now_awake_ms - self.last_awake_ms;
        self.last_awake_ms = now_awake_ms;

        let was_waiting_for_os_lock = self.pending_os_lock.is_some();
        self.track_os_lock(now_awake_ms, &signals, &mut effects);

        // 2. Safety: session lock / sleep interrupts active break back to pending
        let suspended = Self::is_suspended(&signals);
        let was_suspended = Self::is_suspended(&self.last_signals);
        if suspended && !was_suspended {
            if self.phase == Phase::BreakActive {
                self.phase = Phase::BreakPending;
                self.remaining_ms = self.current_break_duration_ms();
                self.cycle_total_ms = self.remaining_ms;
                self.gentle_shown_ms = 0;
            }
            self.hide_visuals(&mut effects);
            if self.stats_dirty && !effects.contains(&EngineEffect::SaveStats(true)) {
                effects.push(EngineEffect::SaveStats(true));
            }
        }

        // 3. Track away duration for Smart Idle Reset
        let mut cycle_just_reset = false;
        let idle = self.is_idle(&signals);
        let is_away = suspended || idle;
        if is_away {
            if self.away_started_wall_ms.is_none() {
                // Approximate exact cutoff when idle triggered
                let backdate = if !suspended && idle {
                    signals.idle_ms.min(60 * 60_000) as i64
                } else {
                    0
                };
                self.away_started_wall_ms = Some(signals.now_wall_epoch_ms.saturating_sub(backdate));
            }
        } else if let Some(away_start) = self.away_started_wall_ms.take() {
            let away_elapsed_ms = signals
                .now_wall_epoch_ms
                .saturating_sub(away_start)
                .max(0) as u64;
            let reset_threshold_ms = u64::from(self.settings.smart_reset_minutes) * 60_000;
            if self.settings.smart_reset_enabled
                && !self.manual_pause
                && self.phase != Phase::BreakActive
                && away_elapsed_ms >= reset_threshold_ms
            {
                self.start_new_work_cycle();
                cycle_just_reset = true;
                self.hide_visuals(&mut effects);
            }
        }

        // 4. Handle timed pause countdown (uses monotonic awake clock)
        let mut pause_just_expired = false;
        if self.manual_pause
            && let Some(rem) = self.pause_remaining_ms.as_mut()
        {
            *rem = rem.saturating_sub(raw_delta);
            if *rem == 0 {
                self.manual_pause = false;
                self.pause_remaining_ms = None;
                pause_just_expired = true;
            }
        }

        let is_tick = matches!(cmd, Command::Tick);
        // Charge elapsed time under the old state, then apply the user command.
        // Only ticks may trigger automatic transitions, so a pause or skip at
        // the deadline takes precedence over a reminder or a Windows lock.
        if !cycle_just_reset && !pause_just_expired && !was_suspended && !was_waiting_for_os_lock {
            self.advance_time(raw_delta, &signals, is_tick, &mut effects);
        }

        match cmd {
            Command::Tick => {}
            Command::BreakNow => {
                if !suspended {
                    self.trigger_break_now(&signals, &mut effects);
                }
            }
            Command::StartBreak(id) => {
                if !suspended
                    && !self.manual_pause
                    && self.opportunity.as_ref().is_some_and(|o| o.id == id)
                    && matches!(self.phase, Phase::PreBreak | Phase::BreakPending)
                {
                    if self.effective_break_mode() == BreakMode::OsLock {
                        self.fire_os_lock(&mut effects);
                    } else {
                        self.enter_break_active(&mut effects);
                    }
                }
            }
            Command::Snooze(id, minutes_override) => {
                if self.opportunity.as_ref().is_some_and(|o| o.id == id)
                    && matches!(
                        self.phase,
                        Phase::PreBreak | Phase::BreakPending | Phase::BreakActive
                    )
                {
                    let mins = minutes_override
                        .unwrap_or(self.settings.snooze_minutes)
                        .clamp(1, 30);
                    if let Some(opp) = &self.opportunity
                        && opp.stats_epoch == self.stats.epoch
                    {
                        self.stats.record_snoozed(&opp.cohort_date);
                        self.stats_dirty = true;
                        effects.push(EngineEffect::SaveStats(true));
                    }
                    self.phase = Phase::Snoozed;
                    let snooze_ms = u64::from(mins) * 60_000;
                    self.remaining_ms = snooze_ms;
                    self.cycle_total_ms = snooze_ms;
                    self.gentle_shown_ms = 0;
                    self.hide_visuals(&mut effects);
                }
            }
            Command::Skip(id) => {
                if self.opportunity.as_ref().is_some_and(|o| o.id == id) {
                    if let Some(opp) = self.opportunity.take()
                        && opp.stats_epoch == self.stats.epoch
                    {
                        self.stats.record_skipped(&opp.cohort_date);
                        self.stats_dirty = true;
                        effects.push(EngineEffect::SaveStats(true));
                    }
                    self.start_new_work_cycle();
                    self.hide_visuals(&mut effects);
                }
            }
            Command::TogglePause => {
                if self.manual_pause {
                    self.manual_pause = false;
                    self.pause_remaining_ms = None;
                } else {
                    self.pause_indefinitely(&mut effects);
                }
            }
            Command::PauseForMinutes(mins) => {
                let mins = mins.clamp(1, 24 * 60);
                self.manual_pause = true;
                self.pause_remaining_ms = Some(u64::from(mins) * 60_000);
                if self.phase == Phase::BreakActive {
                    self.phase = Phase::BreakPending;
                    self.remaining_ms = self.current_break_duration_ms();
                    self.cycle_total_ms = self.remaining_ms;
                }
                self.gentle_shown_ms = 0;
                self.hide_visuals(&mut effects);
            }
            Command::Resume => {
                self.manual_pause = false;
                self.pause_remaining_ms = None;
            }
            Command::ResetCycle => {
                self.manual_pause = false;
                self.pause_remaining_ms = None;
                self.start_new_work_cycle();
                self.hide_visuals(&mut effects);
            }
            Command::UpdateSettings(new_settings) => {
                self.apply_settings(new_settings, false, &mut effects);
            }
            Command::CompleteOnboarding(new_settings) => {
                self.apply_settings(new_settings, true, &mut effects);
                self.start_new_work_cycle();
            }
            Command::ClearStats => {
                self.stats.clear();
                self.stats_dirty = false;
                self.ms_since_last_flush = 0;
                effects.push(EngineEffect::WipeStatsStorage);
            }
            Command::AddTaskReminder(input) => {
                if !self.reminders_read_only
                    && self
                        .reminders
                        .add(
                            input,
                            &signals.local_date,
                            signals.local_minutes_of_day,
                            signals.now_wall_epoch_ms,
                        )
                        .is_some()
                {
                    effects.push(EngineEffect::SaveReminders);
                }
            }
            Command::UpdateTaskReminder(id, input) => {
                if !self.reminders_read_only
                    && self.reminders.update(
                        id,
                        input,
                        &signals.local_date,
                        signals.local_minutes_of_day,
                        signals.now_wall_epoch_ms,
                    )
                {
                    if self.active_task.as_ref().is_some_and(|t| t.id == id) {
                        self.clear_active_task(&mut effects);
                    }
                    effects.push(EngineEffect::SaveReminders);
                }
            }
            Command::ToggleTaskReminder(id) => {
                if !self.reminders_read_only
                    && self.reminders.toggle(
                        id,
                        &signals.local_date,
                        signals.local_minutes_of_day,
                        signals.now_wall_epoch_ms,
                    )
                {
                    if self.active_task.as_ref().is_some_and(|t| t.id == id) {
                        self.clear_active_task(&mut effects);
                    }
                    effects.push(EngineEffect::SaveReminders);
                }
            }
            Command::DeleteTaskReminder(id) => {
                if !self.reminders_read_only && self.reminders.delete(id) {
                    if self.active_task.as_ref().is_some_and(|t| t.id == id) {
                        self.clear_active_task(&mut effects);
                    }
                    effects.push(EngineEffect::SaveReminders);
                }
            }
            Command::ClearCompletedTaskReminders => {
                if !self.reminders_read_only && self.reminders.clear_completed() {
                    effects.push(EngineEffect::SaveReminders);
                }
            }
            Command::CompleteTaskReminder(id) => {
                if self.reminders.complete(
                    id,
                    &signals.local_date,
                    signals.local_minutes_of_day,
                    signals.now_wall_epoch_ms,
                ) {
                    if self.active_task.as_ref().is_some_and(|t| t.id == id) {
                        self.clear_active_task(&mut effects);
                    }
                    if !self.reminders_read_only {
                        effects.push(EngineEffect::SaveReminders);
                    }
                }
            }
            Command::SnoozeTaskReminder(id, minutes) => {
                if self
                    .reminders
                    .snooze(id, minutes, signals.now_wall_epoch_ms)
                {
                    if self.active_task.as_ref().is_some_and(|t| t.id == id) {
                        self.clear_active_task(&mut effects);
                    }
                    if !self.reminders_read_only {
                        effects.push(EngineEffect::SaveReminders);
                    }
                }
            }
            Command::DismissTaskReminder(id) => {
                if self.reminders.dismiss(
                    id,
                    &signals.local_date,
                    signals.local_minutes_of_day,
                    signals.now_wall_epoch_ms,
                ) {
                    if self.active_task.as_ref().is_some_and(|t| t.id == id) {
                        self.clear_active_task(&mut effects);
                    }
                    if !self.reminders_read_only {
                        effects.push(EngineEffect::SaveReminders);
                    }
                }
            }
        }

        // 6. Periodic batched stats flush (at most once per 60s when dirty)
        if self.stats_dirty {
            self.ms_since_last_flush = self.ms_since_last_flush.saturating_add(raw_delta);
            if self.ms_since_last_flush >= 60_000
                && !effects.contains(&EngineEffect::SaveStats(true))
            {
                effects.push(EngineEffect::SaveStats(false));
            }
        }

        // 7. Keep visuals in sync when returning from pause/idle/focus deferral
        if !suspended
            && !self.manual_pause
            && matches!(self.phase, Phase::BreakPending)
            && !self.is_idle(&signals)
            && (!self.is_focus_deferred(&signals)
                || self
                    .opportunity
                    .as_ref()
                    .is_some_and(|o| o.manual_override))
            && (!self.is_quiet_hours(&signals)
                || self
                    .opportunity
                    .as_ref()
                    .is_some_and(|o| o.manual_override))
            && !effects.iter().any(|e| {
                matches!(
                    e,
                    EngineEffect::ShowGentleReminder
                        | EngineEffect::ShowOverlayLock
                        | EngineEffect::ShowPreBreak
                        | EngineEffect::HideVisuals
                )
            })
            && self.effective_break_mode() == BreakMode::Gentle
            && self.gentle_shown_ms == 0
        {
            self.gentle_shown_ms = 1;
            self.record_reminded_once(&mut effects);
            effects.push(EngineEffect::ShowGentleReminder);
        }

        self.sync_task_reminders(&signals, is_tick, &mut effects);

        self.last_signals = signals;
        self.revision = self.revision.saturating_add(1);
        effects
    }

    fn clear_active_task(&mut self, effects: &mut Vec<EngineEffect>) {
        self.active_task = None;
        if self.task_popup_shown {
            self.task_popup_shown = false;
            effects.push(EngineEffect::HideTaskReminder);
        }
    }

    fn sync_task_reminders(
        &mut self,
        signals: &ActivitySignals,
        is_tick: bool,
        effects: &mut Vec<EngineEffect>,
    ) {
        let suspended = Self::is_suspended(signals);
        let dnd_blocked = self.settings.respect_dnd && signals.dnd;
        let blocked = suspended || self.phase == Phase::BreakActive || dnd_blocked;

        if !blocked && self.active_task.is_none() && is_tick {
            let (due, mutated) = self.reminders.poll_due(
                &signals.local_date,
                signals.local_minutes_of_day,
                signals.now_wall_epoch_ms,
            );
            if mutated && !self.reminders_read_only && !effects.contains(&EngineEffect::SaveReminders)
            {
                effects.push(EngineEffect::SaveReminders);
            }
            if let Some(popup) = due {
                self.active_task = Some(popup);
            }
        } else if let Some(active) = self.active_task.as_mut() {
            let late_ms = signals.now_wall_epoch_ms.saturating_sub(active.due_epoch_ms).max(0);
            active.late_minutes = (late_ms / 60_000).min(i64::from(u32::MAX)) as u32;
        }

        if blocked {
            if self.task_popup_shown {
                self.task_popup_shown = false;
                effects.push(EngineEffect::HideTaskReminder);
            }
        } else if let Some(active) = &self.active_task {
            if !self.task_popup_shown {
                self.task_popup_shown = true;
                effects.push(EngineEffect::ShowTaskReminder);
                if active.sound_enabled
                    && self.task_sound_played_for != Some((active.id, active.due_epoch_ms))
                {
                    self.task_sound_played_for = Some((active.id, active.due_epoch_ms));
                    effects.push(EngineEffect::PlaySound(
                        self.settings.sound_preset,
                        self.settings.sound_volume,
                    ));
                }
            }
        }
    }

    fn hide_visuals(&mut self, effects: &mut Vec<EngineEffect>) {
        self.pre_break_visible = false;
        effects.push(EngineEffect::HideVisuals);
    }

    fn pause_indefinitely(&mut self, effects: &mut Vec<EngineEffect>) {
        self.manual_pause = true;
        self.pause_remaining_ms = None;
        if self.phase == Phase::BreakActive {
            self.phase = Phase::BreakPending;
            self.remaining_ms = self.current_break_duration_ms();
            self.cycle_total_ms = self.remaining_ms;
        }
        self.gentle_shown_ms = 0;
        self.hide_visuals(effects);
    }

    fn apply_settings(
        &mut self,
        incoming: Settings,
        complete_onboarding: bool,
        effects: &mut Vec<EngineEffect>,
    ) {
        let mut next = incoming.sanitized();
        if complete_onboarding {
            next.onboarding_completed = true;
        }
        let autostart_changed = next.autostart != self.settings.autostart || complete_onboarding;
        let hotkeys_changed = next.global_hotkeys_enabled != self.settings.global_hotkeys_enabled
            || complete_onboarding;
        let work_changed = next.work_minutes != self.settings.work_minutes;
        let rest_changed = next.short_break_seconds != self.settings.short_break_seconds
            || next.long_break_minutes != self.settings.long_break_minutes;

        self.settings = next;
        if complete_onboarding || self.phase == Phase::Working {
            if complete_onboarding || work_changed || rest_changed {
                self.work_duration_snapshot_ms = u64::from(self.settings.work_minutes) * 60_000;
                self.short_break_snapshot_ms = u64::from(self.settings.short_break_seconds) * 1_000;
                self.long_break_snapshot_ms = u64::from(self.settings.long_break_minutes) * 60_000;
            }
            if !complete_onboarding && work_changed {
                self.remaining_ms = self.work_duration_snapshot_ms;
                self.cycle_total_ms = self.work_duration_snapshot_ms;
            }
        }

        effects.push(EngineEffect::SaveSettings);
        if autostart_changed {
            effects.push(EngineEffect::SyncAutostart(self.settings.autostart));
        }
        if hotkeys_changed {
            effects.push(EngineEffect::SyncHotkeys(
                self.settings.global_hotkeys_enabled,
            ));
        }
    }

    fn advance_time(
        &mut self,
        delta_ms: u64,
        signals: &ActivitySignals,
        automatic: bool,
        effects: &mut Vec<EngineEffect>,
    ) {
        let suspended = Self::is_suspended(signals);
        if suspended || self.manual_pause {
            return;
        }

        let quiet = self.is_quiet_hours(signals);
        let idle = self.is_idle(signals);
        let deferred = self.is_focus_deferred(signals);
        let manual = self
            .opportunity
            .as_ref()
            .is_some_and(|o| o.manual_override);

        match self.phase {
            Phase::Working => {
                if quiet || idle {
                    return;
                }
                self.stats.add_work_ms(&signals.local_date, delta_ms);
                self.stats_dirty = true;
                self.remaining_ms = self.remaining_ms.saturating_sub(delta_ms);

                if !automatic {
                    return;
                }
                let mode = self.effective_break_mode();
                let needs_pre_break = self.settings.pre_break_enabled
                    || matches!(mode, BreakMode::OverlayLock | BreakMode::OsLock);
                let pre_ms = (u64::from(self.settings.pre_break_seconds.max(5)) * 1_000)
                    .min(self.work_duration_snapshot_ms / 2);

                if !deferred && needs_pre_break && pre_ms > 0 && self.remaining_ms <= pre_ms {
                    self.allocate_opportunity(signals, true, false);
                    if self.remaining_ms == 0 {
                        self.begin_due_break(signals, effects);
                    } else {
                        self.phase = Phase::PreBreak;
                        self.cycle_total_ms = pre_ms;
                        self.gentle_shown_ms = 0;
                        self.show_pre_break(effects);
                    }
                } else if self.remaining_ms == 0 {
                    if deferred {
                        // Hold cleanly until fullscreen / DND / excluded app clears
                        self.allocate_opportunity(signals, true, false);
                        self.phase = Phase::BreakPending;
                        self.remaining_ms = self.current_break_duration_ms();
                        self.cycle_total_ms = self.remaining_ms;
                        self.gentle_shown_ms = 0;
                    } else {
                        self.begin_due_break(signals, effects);
                    }
                }
            }
            Phase::PreBreak => {
                if self.pre_break_visible && (quiet || idle || deferred) {
                    self.hide_visuals(effects);
                }
                if quiet || idle {
                    return;
                }
                self.stats.add_work_ms(&signals.local_date, delta_ms);
                self.stats_dirty = true;
                if deferred {
                    return;
                }
                if !self.pre_break_visible {
                    if automatic {
                        self.begin_due_break(signals, effects);
                    }
                    return;
                }
                self.remaining_ms = self.remaining_ms.saturating_sub(delta_ms);
                if automatic && self.remaining_ms == 0 {
                    self.promote_pre_break(effects);
                }
            }
            Phase::BreakPending => {
                if !manual && (quiet || idle || deferred) {
                    if self.gentle_shown_ms > 0 {
                        self.gentle_shown_ms = 0;
                        self.hide_visuals(effects);
                    }
                    return;
                }
                if !idle {
                    self.stats.add_work_ms(&signals.local_date, delta_ms);
                    self.stats_dirty = true;
                }
                let mode = self.effective_break_mode();
                if mode == BreakMode::Gentle {
                    if self.gentle_shown_ms == 0 {
                        if !automatic {
                            return;
                        }
                        self.record_reminded_once(effects);
                        effects.push(EngineEffect::ShowGentleReminder);
                        self.gentle_shown_ms = 1;
                    } else {
                        self.gentle_shown_ms = self.gentle_shown_ms.saturating_add(delta_ms);
                    }
                    let hide_ms = u64::from(self.settings.gentle_auto_hide_seconds) * 1_000;
                    if automatic && self.gentle_shown_ms >= hide_ms {
                        // Auto-hide without inflating manual snooze counter
                        self.phase = Phase::Snoozed;
                        let snooze_ms = u64::from(self.settings.snooze_minutes) * 60_000;
                        self.remaining_ms = snooze_ms;
                        self.cycle_total_ms = snooze_ms;
                        self.gentle_shown_ms = 0;
                        self.hide_visuals(effects);
                    }
                } else if automatic {
                    // A forced break deferred by focus needs a fresh, visible warning.
                    self.begin_due_break(signals, effects);
                }
            }
            Phase::BreakActive => {
                self.remaining_ms = self.remaining_ms.saturating_sub(delta_ms);
                if automatic && self.remaining_ms == 0 {
                    if let Some(opp) = self.opportunity.take()
                        && opp.stats_epoch == self.stats.epoch
                    {
                        self.stats
                            .record_completed(&opp.cohort_date, opp.reminded_recorded);
                        self.stats_dirty = true;
                        effects.push(EngineEffect::SaveStats(true));
                    }
                    if self.settings.sound_on_end {
                        effects.push(EngineEffect::PlaySound(
                            self.settings.sound_preset,
                            self.settings.sound_volume,
                        ));
                    }
                    self.advance_cycle_after_completion();
                    self.start_new_work_cycle();
                    self.hide_visuals(effects);
                }
            }
            Phase::Snoozed => {
                if quiet {
                    return;
                }
                if !idle {
                    self.stats.add_work_ms(&signals.local_date, delta_ms);
                    self.stats_dirty = true;
                }
                self.remaining_ms = self.remaining_ms.saturating_sub(delta_ms);
                if automatic && self.remaining_ms == 0 {
                    if idle || deferred {
                        self.phase = Phase::BreakPending;
                        self.remaining_ms = self.current_break_duration_ms();
                        self.cycle_total_ms = self.remaining_ms;
                        self.gentle_shown_ms = 0;
                    } else {
                        self.begin_due_break(signals, effects);
                    }
                }
            }
        }
    }

    fn allocate_opportunity(
        &mut self,
        signals: &ActivitySignals,
        from_reminder: bool,
        manual_override: bool,
    ) {
        if self.opportunity.is_none() {
            let id = self.next_opportunity_id;
            self.next_opportunity_id = self.next_opportunity_id.saturating_add(1);
            self.opportunity = Some(Opportunity {
                id,
                cohort_date: signals.local_date.clone(),
                from_reminder,
                reminded_recorded: false,
                manual_override,
                stats_epoch: self.stats.epoch,
            });
        } else if let Some(opp) = self.opportunity.as_mut()
            && manual_override
        {
            opp.manual_override = true;
        }
    }

    fn record_reminded_once(&mut self, effects: &mut Vec<EngineEffect>) {
        if let Some(opp) = self.opportunity.as_mut()
            && opp.mark_reminded(self.stats.epoch)
        {
            self.stats.record_reminded(&opp.cohort_date);
            self.stats_dirty = true;
            effects.push(EngineEffect::SaveStats(true));
        }
    }

    fn show_pre_break(&mut self, effects: &mut Vec<EngineEffect>) {
        self.pre_break_visible = true;
        effects.push(EngineEffect::ShowPreBreak);
    }

    fn begin_due_break(&mut self, signals: &ActivitySignals, effects: &mut Vec<EngineEffect>) {
        self.allocate_opportunity(signals, true, false);
        let mode = self.effective_break_mode();
        let needs_pre_break =
            self.settings.pre_break_enabled || matches!(mode, BreakMode::OverlayLock | BreakMode::OsLock);
        if needs_pre_break {
            let pre_ms = u64::from(self.settings.pre_break_seconds.max(5)) * 1_000;
            self.phase = Phase::PreBreak;
            self.remaining_ms = pre_ms;
            self.cycle_total_ms = pre_ms;
            self.gentle_shown_ms = 0;
            self.show_pre_break(effects);
        } else {
            self.promote_pre_break(effects);
        }
    }

    fn promote_pre_break(&mut self, effects: &mut Vec<EngineEffect>) {
        self.pre_break_visible = false;
        match self.effective_break_mode() {
            BreakMode::Gentle => {
                self.phase = Phase::BreakPending;
                self.remaining_ms = self.current_break_duration_ms();
                self.cycle_total_ms = self.remaining_ms;
                self.gentle_shown_ms = 1; // mark shown
                self.record_reminded_once(effects);
                effects.push(EngineEffect::ShowGentleReminder);
                if self.settings.sound_on_start {
                    effects.push(EngineEffect::PlaySound(
                        self.settings.sound_preset,
                        self.settings.sound_volume,
                    ));
                }
            }
            BreakMode::OverlayLock => {
                self.enter_break_active(effects);
            }
            BreakMode::OsLock => {
                self.fire_os_lock(effects);
            }
        }
    }

    fn trigger_break_now(&mut self, signals: &ActivitySignals, effects: &mut Vec<EngineEffect>) {
        if self.pending_os_lock.is_some() {
            return;
        }
        self.manual_pause = false;
        self.pause_remaining_ms = None;
        self.allocate_opportunity(signals, false, true);
        if self.phase == Phase::BreakActive {
            // Already active; re-surface current UI without resetting timer
            if self.effective_break_mode() == BreakMode::OverlayLock {
                effects.push(EngineEffect::ShowOverlayLock);
            } else {
                effects.push(EngineEffect::ShowGentleReminder);
            }
            return;
        }
        match self.effective_break_mode() {
            BreakMode::Gentle => {
                self.pre_break_visible = false;
                self.phase = Phase::BreakPending;
                self.remaining_ms = self.current_break_duration_ms();
                self.cycle_total_ms = self.remaining_ms;
                self.gentle_shown_ms = 1;
                effects.push(EngineEffect::ShowGentleReminder);
            }
            BreakMode::OverlayLock => {
                self.enter_break_active(effects);
            }
            BreakMode::OsLock => {
                self.fire_os_lock(effects);
            }
        }
    }

    fn enter_break_active(&mut self, effects: &mut Vec<EngineEffect>) {
        self.pre_break_visible = false;
        self.phase = Phase::BreakActive;
        self.remaining_ms = self.current_break_duration_ms();
        self.cycle_total_ms = self.remaining_ms;
        self.gentle_shown_ms = 0;
        self.record_reminded_once(effects);
        if self.settings.sound_on_start {
            effects.push(EngineEffect::PlaySound(
                self.settings.sound_preset,
                self.settings.sound_volume,
            ));
        }
        match self.effective_break_mode() {
            BreakMode::OverlayLock => effects.push(EngineEffect::ShowOverlayLock),
            BreakMode::Gentle => effects.push(EngineEffect::ShowGentleReminder),
            BreakMode::OsLock => {}
        }
    }

    fn fire_os_lock(&mut self, effects: &mut Vec<EngineEffect>) {
        if let Some(opportunity) = self.opportunity.take() {
            self.pending_os_lock = Some(PendingOsLock {
                opportunity,
                min_lock_ms: self.current_break_duration_ms(),
                requested_at_ms: self.last_awake_ms,
                confirmed_at_ms: None,
            });
            self.hide_visuals(effects);
            effects.push(EngineEffect::TriggerOsLock);
            self.start_new_work_cycle();
        }
    }

    fn track_os_lock(
        &mut self,
        now_awake_ms: u64,
        signals: &ActivitySignals,
        effects: &mut Vec<EngineEffect>,
    ) {
        let Some(pending) = self.pending_os_lock.as_mut() else { return };
        if let Some(confirmed_at_ms) = pending.confirmed_at_ms {
            if signals.session_locked {
                return;
            }
            let completed = now_awake_ms - confirmed_at_ms >= pending.min_lock_ms;
            let opp = &pending.opportunity;
            if opp.stats_epoch == self.stats.epoch {
                if completed {
                    self.stats.record_completed(&opp.cohort_date, opp.reminded_recorded);
                } else {
                    self.stats.record_skipped(&opp.cohort_date);
                }
                self.stats_dirty = true;
                effects.push(EngineEffect::SaveStats(true));
            }
            self.pending_os_lock = None;
            if completed {
                self.advance_cycle_after_completion();
            }
            self.start_new_work_cycle();
        } else if signals.system_sleeping
            || signals.session_disconnected
            || now_awake_ms - pending.requested_at_ms >= OS_LOCK_CONFIRM_TIMEOUT_MS
        {
            self.pending_os_lock = None;
            effects.push(EngineEffect::OsLockNotConfirmed);
        } else if signals.session_locked && !self.last_signals.session_locked {
            pending.confirmed_at_ms = Some(now_awake_ms);
            let opp = &mut pending.opportunity;
            if opp.mark_reminded(self.stats.epoch) {
                self.stats.record_reminded(&opp.cohort_date);
                self.stats_dirty = true;
                effects.push(EngineEffect::SaveStats(true));
            }
        }
    }

    fn advance_cycle_after_completion(&mut self) {
        if !self.settings.long_break_enabled {
            self.cycle_index = 0;
            self.break_kind = BreakKind::Short;
            return;
        }
        if self.break_kind == BreakKind::Long {
            self.cycle_index = 0;
            self.break_kind = BreakKind::Short;
        } else {
            self.cycle_index = self.cycle_index.saturating_add(1);
            if self.cycle_index >= self.settings.long_break_every_cycles {
                self.break_kind = BreakKind::Long;
            } else {
                self.break_kind = BreakKind::Short;
            }
        }
    }

    fn start_new_work_cycle(&mut self) {
        self.work_duration_snapshot_ms = u64::from(self.settings.work_minutes) * 60_000;
        self.short_break_snapshot_ms = u64::from(self.settings.short_break_seconds) * 1_000;
        self.long_break_snapshot_ms = u64::from(self.settings.long_break_minutes) * 60_000;
        if !self.settings.long_break_enabled {
            self.cycle_index = 0;
            self.break_kind = BreakKind::Short;
        }
        self.phase = Phase::Working;
        self.remaining_ms = self.work_duration_snapshot_ms;
        self.cycle_total_ms = self.work_duration_snapshot_ms;
        self.opportunity = None;
        self.pre_break_visible = false;
        self.gentle_shown_ms = 0;
    }

    pub fn snapshot(&self, signals: Option<&ActivitySignals>) -> EngineSnapshot {
        let sig = signals.unwrap_or(&self.last_signals);
        let display_status = self.display_status(sig);
        let fraction = if self.cycle_total_ms == 0 {
            0.0
        } else {
            (self.remaining_ms as f32 / self.cycle_total_ms as f32).clamp(0.0, 1.0)
        };
        let next_break_wall_ms = if display_status == DisplayStatus::Working {
            Some(sig.now_wall_epoch_ms.saturating_add(self.remaining_ms as i64))
        } else {
            None
        };
        let paused_until_wall_ms = if self.manual_pause {
            self.pause_remaining_ms
                .map(|rem| sig.now_wall_epoch_ms.saturating_add(rem as i64))
        } else {
            None
        };
        let streaks = self.stats.streaks(&sig.local_date);
        EngineSnapshot {
            revision: self.revision,
            phase: self.phase,
            display_status,
            break_kind: self.break_kind,
            effective_break_mode: self.effective_break_mode(),
            opportunity_id: self.opportunity.as_ref().map(|o| o.id),
            remaining_ms: self.remaining_ms,
            total_ms: self.cycle_total_ms,
            fraction,
            next_break_wall_ms,
            paused_until_wall_ms,
            cycle_index: self.cycle_index,
            cycles_per_long_break: self.settings.long_break_every_cycles,
            excluded_app_name: self
                .settings
                .is_app_excluded(sig.excluded_app.as_deref()),
            settings: self.settings.clone(),
            today: self.stats.today_summary(&sig.local_date),
            week: self.stats.weekly_summary(&sig.local_date),
            streak_current: streaks.current,
            streak_best: streaks.best,
            storage_error: self.storage_error.clone(),
            reminders: self.reminders.items.clone(),
            active_task: self.active_task.clone(),
        }
    }
}

