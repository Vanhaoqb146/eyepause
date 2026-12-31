import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { EngineSnapshot, FrontendAction, Settings, SoundPreset } from "./types";

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function createPreviewSnapshot(): EngineSnapshot {
  const now = Date.now();
  const params = new URLSearchParams(window.location.search);
  const startTheme = (params.get("theme") as "light" | "dark" | "system") ?? "light";
  const onboarded = params.get("onboarding") !== "1";
  const compact = params.get("compact") === "1";

  const days = [
    { date: "2026-12-28", work_ms: 15_120_000, reminded: 9, completed: 8, completed_reminded: 7, snoozed: 1, skipped: 1, completion_rate: 78 },
    { date: "2026-12-29", work_ms: 7_920_000, reminded: 5, completed: 4, completed_reminded: 4, snoozed: 1, skipped: 0, completion_rate: 80 },
    { date: "2026-12-30", work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null },
    { date: "2026-12-31", work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null },
    { date: "2027-01-01", work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null },
    { date: "2027-01-02", work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null },
    { date: "2027-01-03", work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null },
  ];

  return {
    revision: 1,
    phase: "working",
    display_status: "working",
    break_kind: "short",
    effective_break_mode: "overlay_lock",
    opportunity_id: null,
    remaining_ms: 14 * 60_000 + 28_000,
    total_ms: 20 * 60_000,
    fraction: (14 * 60 + 28) / (20 * 60),
    next_break_wall_ms: now + 14 * 60_000 + 28_000,
    paused_until_wall_ms: null,
    cycle_index: 1,
    cycles_per_long_break: 3,
    excluded_app_name: null,
    settings: {
      schema_version: 1,
      onboarding_completed: onboarded,
      preset: "standard202020",
      work_minutes: 20,
      short_break_seconds: 20,
      long_break_enabled: true,
      long_break_every_cycles: 3,
      long_break_minutes: 5,
      break_mode: "overlay_lock",
      overlay_lock_level: "soft",
      long_break_os_lock: false,
      pre_break_enabled: true,
      pre_break_seconds: 10,
      snooze_minutes: 5,
      gentle_auto_hide_seconds: 30,
      idle_enabled: true,
      idle_minutes: 5,
      smart_reset_enabled: true,
      smart_reset_minutes: 5,
      pause_on_fullscreen: true,
      respect_dnd: true,
      excluded_apps: ["zoom.exe", "obs64.exe"],
      active_hours_enabled: false,
      active_start_minutes: 8 * 60,
      active_end_minutes: 22 * 60,
      sound_on_start: false,
      sound_on_end: true,
      sound_preset: "soft_chime",
      sound_volume: 70,
      global_hotkeys_enabled: true,
      autostart: false,
      theme: startTheme,
      language: "vi",
      compact_mode: compact,
    },
    today: days[1]!,
    week: {
      days,
      work_ms: 23_040_000,
      reminded: 14,
      completed: 12,
      completed_reminded: 11,
      snoozed: 2,
      skipped: 1,
      completion_rate: 79,
    },
    streak_current: 5,
    streak_best: 12,
    storage_error: null,
    reminders: [
      {
        id: 1,
        title: "Uống một cốc nước",
        schedule: { type: "interval", every_minutes: 45 },
        enabled: true,
        completed: false,
        completed_today_date: null,
        next_due_epoch_ms: now + 22 * 60_000,
        snoozed_until_epoch_ms: null,
        sound_enabled: true,
        created_at_epoch_ms: now - 23 * 60_000,
      },
    ],
    active_task: null,
  };
}

let mockState: EngineSnapshot | null = null;
const mockListeners = new Set<(snap: EngineSnapshot) => void>();

function ensureMock(): EngineSnapshot {
  if (!mockState) mockState = createPreviewSnapshot();
  return mockState;
}

function notifyMock() {
  if (!mockState) return;
  for (const cb of mockListeners) cb(mockState);
}

export async function getSnapshot(): Promise<EngineSnapshot> {
  if (!isTauri()) return structuredClone(ensureMock());
  return invoke<EngineSnapshot>("get_snapshot");
}

export async function takePendingTab(): Promise<string | null> {
  if (!isTauri()) {
    const t = new URLSearchParams(window.location.search).get("tab");
    return t;
  }
  return invoke<string | null>("take_pending_tab");
}

export async function dispatchAction(action: FrontendAction): Promise<EngineSnapshot> {
  if (!isTauri()) {
    const s = ensureMock();
    switch (action.type) {
      case "toggle_pause":
        s.display_status = s.display_status === "paused" ? "working" : "paused";
        break;
      case "pause_for_minutes":
        s.display_status = "paused";
        s.paused_until_wall_ms = Date.now() + action.minutes * 60_000;
        break;
      case "resume":
        s.display_status = "working";
        s.paused_until_wall_ms = null;
        break;
      case "select_preset":
        s.settings.preset = action.preset;
        if (action.preset === "standard202020") {
          s.settings.work_minutes = 20;
          s.settings.short_break_seconds = 20;
        } else if (action.preset === "pomodoro255") {
          s.settings.work_minutes = 25;
          s.settings.short_break_seconds = 300;
        } else if (action.preset === "deep_work455") {
          s.settings.work_minutes = 45;
          s.settings.short_break_seconds = 300;
        }
        s.total_ms = s.settings.work_minutes * 60_000;
        s.remaining_ms = s.total_ms;
        s.fraction = 1;
        break;
      case "set_break_mode":
        s.settings.break_mode = action.mode;
        s.effective_break_mode = action.mode;
        break;
      case "set_theme":
        s.settings.theme = action.theme;
        break;
      case "toggle_sound":
        s.settings.sound_on_end = !(s.settings.sound_on_end || s.settings.sound_on_start);
        break;
      case "toggle_compact":
        s.settings.compact_mode = !s.settings.compact_mode;
        break;
      case "break_now":
        s.phase = "break_active";
        s.display_status = "break_active";
        s.remaining_ms = s.settings.short_break_seconds * 1000;
        s.total_ms = s.remaining_ms;
        s.fraction = 1;
        break;
      case "reset_cycle":
        s.phase = "working";
        s.display_status = "working";
        s.remaining_ms = s.settings.work_minutes * 60_000;
        s.total_ms = s.remaining_ms;
        s.fraction = 1;
        break;
      case "add_task_reminder": {
        const nextId = s.reminders.reduce((m, r) => Math.max(m, r.id), 0) + 1;
        const delay = action.input.schedule.type === "countdown"
          ? action.input.schedule.delay_minutes * 60_000
          : action.input.schedule.type === "interval"
            ? action.input.schedule.every_minutes * 60_000
            : 30 * 60_000;
        s.reminders.push({
          id: nextId,
          title: action.input.title,
          schedule: action.input.schedule,
          enabled: true,
          completed: false,
          completed_today_date: null,
          next_due_epoch_ms: Date.now() + delay,
          snoozed_until_epoch_ms: null,
          sound_enabled: action.input.sound_enabled,
          created_at_epoch_ms: Date.now(),
        });
        break;
      }
      case "update_task_reminder": {
        const item = s.reminders.find((r) => r.id === action.id);
        if (item) {
          item.title = action.input.title;
          item.schedule = action.input.schedule;
          item.sound_enabled = action.input.sound_enabled;
        }
        break;
      }
      case "toggle_task_reminder": {
        const item = s.reminders.find((r) => r.id === action.id);
        if (item) {
          if (item.enabled && !item.completed) {
            item.enabled = false;
          } else {
            item.enabled = true;
            item.completed = false;
          }
        }
        break;
      }
      case "delete_task_reminder":
        s.reminders = s.reminders.filter((r) => r.id !== action.id);
        if (s.active_task?.id === action.id) s.active_task = null;
        break;
      case "clear_completed_task_reminders":
        s.reminders = s.reminders.filter((r) => !r.completed && r.enabled);
        break;
      case "complete_task_reminder": {
        const item = s.reminders.find((r) => r.id === action.id);
        if (item) {
          if (item.schedule.type === "countdown" || item.schedule.type === "once_at") {
            item.completed = true;
            item.enabled = false;
          } else {
            item.next_due_epoch_ms = Date.now() + 24 * 3600_000;
          }
        }
        if (s.active_task?.id === action.id) s.active_task = null;
        break;
      }
      case "snooze_task_reminder":
        if (s.active_task?.id === action.id) s.active_task = null;
        break;
      case "dismiss_task_reminder":
        if (s.active_task?.id === action.id) s.active_task = null;
        break;
      default:
        break;
    }
    notifyMock();
    return structuredClone(s);
  }
  return invoke<EngineSnapshot>("dispatch_action", { action });
}

export async function saveSettings(settings: Settings): Promise<EngineSnapshot> {
  if (!isTauri()) {
    const s = ensureMock();
    const workChanged = settings.work_minutes !== s.settings.work_minutes;
    s.settings = structuredClone(settings);
    s.effective_break_mode = settings.break_mode;
    if (s.phase === "working" && workChanged) {
      s.total_ms = settings.work_minutes * 60_000;
      s.remaining_ms = s.total_ms;
      s.fraction = 1;
    }
    notifyMock();
    return structuredClone(s);
  }
  return invoke<EngineSnapshot>("save_settings", { settings });
}

export async function completeOnboarding(settings: Settings): Promise<EngineSnapshot> {
  if (!isTauri()) {
    const s = ensureMock();
    s.settings = { ...structuredClone(settings), onboarding_completed: true };
    s.effective_break_mode = settings.break_mode;
    s.total_ms = settings.work_minutes * 60_000;
    s.remaining_ms = s.total_ms;
    s.fraction = 1;
    notifyMock();
    return structuredClone(s);
  }
  return invoke<EngineSnapshot>("complete_onboarding", { settings });
}

export async function clearStats(): Promise<EngineSnapshot> {
  if (!isTauri()) {
    const s = ensureMock();
    s.today = { ...s.today, work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null };
    s.week = { ...s.week, work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null, days: s.week.days.map((d) => ({ ...d, work_ms: 0, reminded: 0, completed: 0, completed_reminded: 0, snoozed: 0, skipped: 0, completion_rate: null })) };
    s.streak_current = 0;
    s.streak_best = 0;
    notifyMock();
    return structuredClone(s);
  }
  return invoke<EngineSnapshot>("clear_stats");
}

export async function testSound(preset: SoundPreset, volume: number): Promise<void> {
  if (!isTauri()) return;
  return invoke("test_sound", { preset, volume });
}

export async function previewOverlay(): Promise<void> {
  if (!isTauri()) return;
  return invoke("preview_overlay");
}

export async function listRunningApps(): Promise<string[]> {
  if (!isTauri()) return ["chrome.exe", "code.exe", "zalo.exe", "figma.exe"];
  return invoke<string[]>("list_running_apps");
}

export async function pickExeFile(): Promise<string | null> {
  if (!isTauri()) return "capcut.exe";
  return invoke<string | null>("pick_exe_file");
}

export async function openWebsite(): Promise<void> {
  if (!isTauri()) {
    window.open("https://lepcodeai.com", "_blank", "noopener,noreferrer");
    return;
  }
  return invoke("open_website");
}

export async function subscribeSnapshot(cb: (snap: EngineSnapshot) => void): Promise<UnlistenFn> {
  if (!isTauri()) {
    mockListeners.add(cb);
    return () => {
      mockListeners.delete(cb);
    };
  }
  return listen<EngineSnapshot>("eyepause-snapshot", (event) => cb(event.payload));
}

export async function subscribeNavigate(cb: (tab: string) => void): Promise<UnlistenFn> {
  if (!isTauri()) return () => {};
  return listen<string>("eyepause-navigate", (event) => cb(event.payload));
}
