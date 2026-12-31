export type Preset = "standard202020" | "pomodoro255" | "deep_work455" | "custom";
export type BreakMode = "gentle" | "overlay_lock" | "os_lock";
export type OverlayLockLevel = "soft" | "strict";
export type ThemeMode = "system" | "light" | "dark";
export type Language = "vi" | "en";
export type SoundPreset = "soft_chime" | "woodblock" | "calm_bowl";
export type Phase = "working" | "pre_break" | "break_pending" | "break_active" | "snoozed";
export type BreakKind = "short" | "long";
export type DisplayStatus =
  | "working"
  | "paused"
  | "idle"
  | "suspended"
  | "focus_deferred"
  | "quiet_hours"
  | "pre_break"
  | "break_pending"
  | "break_active"
  | "snoozed";

export interface Settings {
  schema_version: number;
  onboarding_completed: boolean;
  preset: Preset;

  work_minutes: number;
  short_break_seconds: number;
  long_break_enabled: boolean;
  long_break_every_cycles: number;
  long_break_minutes: number;

  break_mode: BreakMode;
  overlay_lock_level: OverlayLockLevel;
  long_break_os_lock: boolean;
  pre_break_enabled: boolean;
  pre_break_seconds: number;
  snooze_minutes: number;
  gentle_auto_hide_seconds: number;

  idle_enabled: boolean;
  idle_minutes: number;
  smart_reset_enabled: boolean;
  smart_reset_minutes: number;
  pause_on_fullscreen: boolean;
  respect_dnd: boolean;
  excluded_apps: string[];
  active_hours_enabled: boolean;
  active_start_minutes: number;
  active_end_minutes: number;

  sound_on_start: boolean;
  sound_on_end: boolean;
  sound_preset: SoundPreset;
  sound_volume: number;
  global_hotkeys_enabled: boolean;
  autostart: boolean;
  theme: ThemeMode;
  language: Language;
  compact_mode: boolean;
}

export interface DaySummary {
  date: string;
  work_ms: number;
  reminded: number;
  completed: number;
  completed_reminded: number;
  snoozed: number;
  skipped: number;
  completion_rate: number | null;
}

export interface WeeklySummary {
  days: DaySummary[];
  work_ms: number;
  reminded: number;
  completed: number;
  completed_reminded: number;
  snoozed: number;
  skipped: number;
  completion_rate: number | null;
}

export interface EngineSnapshot {
  revision: number;
  phase: Phase;
  display_status: DisplayStatus;
  break_kind: BreakKind;
  effective_break_mode: BreakMode;
  opportunity_id: number | null;
  remaining_ms: number;
  total_ms: number;
  fraction: number;
  next_break_wall_ms: number | null;
  paused_until_wall_ms: number | null;
  cycle_index: number;
  cycles_per_long_break: number;
  excluded_app_name: string | null;
  settings: Settings;
  today: DaySummary;
  week: WeeklySummary;
  streak_current: number;
  streak_best: number;
  storage_error: string | null;
  reminders: TaskReminder[];
  active_task: ActiveTaskPopup | null;
}

export type ReminderSchedule =
  | { type: "countdown"; delay_minutes: number }
  | { type: "once_at"; date: string; minutes_of_day: number }
  | { type: "daily"; minutes_of_day: number }
  | { type: "workdays"; minutes_of_day: number }
  | { type: "interval"; every_minutes: number };

export interface TaskReminderInput {
  title: string;
  schedule: ReminderSchedule;
  sound_enabled: boolean;
}

export interface TaskReminder {
  id: number;
  title: string;
  schedule: ReminderSchedule;
  enabled: boolean;
  completed: boolean;
  completed_today_date: string | null;
  next_due_epoch_ms: number | null;
  snoozed_until_epoch_ms: number | null;
  sound_enabled: boolean;
  created_at_epoch_ms: number;
}

export interface ActiveTaskPopup {
  id: number;
  title: string;
  due_epoch_ms: number;
  late_minutes: number;
  is_recurring: boolean;
  sound_enabled: boolean;
}

export type FrontendAction =
  | { type: "break_now" }
  | { type: "toggle_pause" }
  | { type: "pause_for_minutes"; minutes: number }
  | { type: "resume" }
  | { type: "reset_cycle" }
  | { type: "select_preset"; preset: Preset }
  | { type: "set_break_mode"; mode: BreakMode }
  | { type: "set_theme"; theme: ThemeMode }
  | { type: "toggle_sound" }
  | { type: "toggle_compact" }
  | { type: "start_break"; id: number }
  | { type: "snooze"; id: number; minutes: number | null }
  | { type: "skip"; id: number }
  | { type: "add_task_reminder"; input: TaskReminderInput }
  | { type: "update_task_reminder"; id: number; input: TaskReminderInput }
  | { type: "toggle_task_reminder"; id: number }
  | { type: "delete_task_reminder"; id: number }
  | { type: "clear_completed_task_reminders" }
  | { type: "complete_task_reminder"; id: number }
  | { type: "snooze_task_reminder"; id: number; minutes: number }
  | { type: "dismiss_task_reminder"; id: number };

export type AppTab = "timer" | "reminders" | "stats" | "settings";
