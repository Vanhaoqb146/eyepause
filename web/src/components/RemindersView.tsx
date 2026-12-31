import { useState } from "react";
import { formatDuration, formatWallTime, getStrings, minutesToTimeInput, timeInputToMinutes } from "../i18n";
import type {
  EngineSnapshot,
  FrontendAction,
  Language,
  ReminderSchedule,
  TaskReminder,
  TaskReminderInput,
} from "../types";
import {
  BellIcon,
  CheckIcon,
  CloseIcon,
  EditIcon,
  PlusIcon,
  VolumeOffIcon,
  VolumeOnIcon,
} from "./Icons";

interface RemindersViewProps {
  snapshot: EngineSnapshot;
  onAction: (action: FrontendAction) => void;
}

type ScheduleMode = "countdown" | "clock" | "interval";
type ClockFreq = "once" | "daily" | "workdays";

function todayDateIso(): string {
  const d = new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function addDaysIso(iso: string, days: number): string {
  const [y, m, d] = iso.split("-").map((n) => Number.parseInt(n, 10));
  const dt = new Date(y || 2026, (m || 1) - 1, (d || 1) + days);
  return `${dt.getFullYear()}-${String(dt.getMonth() + 1).padStart(2, "0")}-${String(dt.getDate()).padStart(2, "0")}`;
}

function currentMinutesOfDay(): number {
  const d = new Date();
  return d.getHours() * 60 + d.getMinutes();
}

function suggestClockTime(): string {
  const next = (currentMinutesOfDay() + 30) % 1440;
  return minutesToTimeInput(next);
}

function smartDefaultDate(timeStr: string): string {
  const mins = timeInputToMinutes(timeStr);
  const today = todayDateIso();
  return mins <= currentMinutesOfDay() ? addDaysIso(today, 1) : today;
}

function formatTimeHm(mins: number): string {
  return minutesToTimeInput(mins);
}

function scheduleLabel(schedule: ReminderSchedule, lang: Language): string {
  const t = getStrings(lang).reminders;
  switch (schedule.type) {
    case "countdown":
      return `${t.badgeCountdown} ${schedule.delay_minutes}${t.minShort}`;
    case "interval":
      return `${t.badgeInterval} ${schedule.every_minutes}${t.minShort}`;
    case "once_at": {
      const today = todayDateIso();
      const datePart = schedule.date === today ? (lang === "vi" ? "Hôm nay" : "Today") : schedule.date;
      return `${t.badgeOnce} · ${datePart} ${formatTimeHm(schedule.minutes_of_day)}`;
    }
    case "daily":
      return `${t.badgeDaily} · ${formatTimeHm(schedule.minutes_of_day)}`;
    case "workdays":
      return `${t.badgeWorkdays} · ${formatTimeHm(schedule.minutes_of_day)}`;
  }
}

export function RemindersView({ snapshot, onAction }: RemindersViewProps) {
  const lang = snapshot.settings.language;
  const t = getStrings(lang).reminders;

  const [editingId, setEditingId] = useState<number | null>(null);
  const [title, setTitle] = useState("");
  const [mode, setMode] = useState<ScheduleMode>("countdown");
  const [delayMinutes, setDelayMinutes] = useState(15);
  const [everyMinutes, setEveryMinutes] = useState(45);
  const [clockTime, setClockTime] = useState<string>(() => suggestClockTime());
  const [clockFreq, setClockFreq] = useState<ClockFreq>("once");
  const [onceDate, setOnceDate] = useState<string>(() => smartDefaultDate(suggestClockTime()));
  const [dateManual, setDateManual] = useState(false);
  const [soundEnabled, setSoundEnabled] = useState(true);

  const activeTask = snapshot.active_task;
  const upcoming = [...snapshot.reminders]
    .filter((r) => r.enabled && !r.completed)
    .sort((a, b) => {
      const da = a.snoozed_until_epoch_ms ?? a.next_due_epoch_ms ?? Number.MAX_SAFE_INTEGER;
      const db = b.snoozed_until_epoch_ms ?? b.next_due_epoch_ms ?? Number.MAX_SAFE_INTEGER;
      return da - db;
    });
  const finishedOrOff = [...snapshot.reminders]
    .filter((r) => r.completed || !r.enabled)
    .sort((a, b) => b.id - a.id);

  function resetForm() {
    const defTime = suggestClockTime();
    setEditingId(null);
    setTitle("");
    setMode("countdown");
    setDelayMinutes(15);
    setEveryMinutes(45);
    setClockTime(defTime);
    setClockFreq("once");
    setOnceDate(smartDefaultDate(defTime));
    setDateManual(false);
    setSoundEnabled(true);
  }

  function startEdit(item: TaskReminder) {
    setEditingId(item.id);
    setTitle(item.title);
    setSoundEnabled(item.sound_enabled);
    const s = item.schedule;
    if (s.type === "countdown") {
      setMode("countdown");
      setDelayMinutes(s.delay_minutes);
    } else if (s.type === "interval") {
      setMode("interval");
      setEveryMinutes(s.every_minutes);
    } else {
      setMode("clock");
      setClockTime(formatTimeHm(s.minutes_of_day));
      if (s.type === "once_at") {
        setClockFreq("once");
        setOnceDate(s.date);
        setDateManual(true);
      } else if (s.type === "daily") {
        setClockFreq("daily");
      } else {
        setClockFreq("workdays");
      }
    }
  }

  function buildInput(): TaskReminderInput | null {
    const clean = title.trim();
    if (!clean) return null;
    let schedule: ReminderSchedule;
    if (mode === "countdown") {
      schedule = { type: "countdown", delay_minutes: Math.max(1, Math.min(1440, delayMinutes || 15)) };
    } else if (mode === "interval") {
      schedule = { type: "interval", every_minutes: Math.max(5, Math.min(720, everyMinutes || 45)) };
    } else {
      const mins = timeInputToMinutes(clockTime);
      if (clockFreq === "once") {
        schedule = { type: "once_at", date: onceDate || todayDateIso(), minutes_of_day: mins };
      } else if (clockFreq === "daily") {
        schedule = { type: "daily", minutes_of_day: mins };
      } else {
        schedule = { type: "workdays", minutes_of_day: mins };
      }
    }
    return { title: clean, schedule, sound_enabled: soundEnabled };
  }

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const input = buildInput();
    if (!input) return;
    if (editingId !== null) {
      onAction({ type: "update_task_reminder", id: editingId, input });
    } else {
      onAction({ type: "add_task_reminder", input });
    }
    resetForm();
  }

  function handleQuickSample(sample: (typeof t.quickSamples)[number]) {
    let schedule: ReminderSchedule;
    if ("mode" in sample && sample.mode === "interval") {
      schedule = { type: "interval", every_minutes: sample.value };
    } else if ("mode" in sample && sample.mode === "countdown") {
      schedule = { type: "countdown", delay_minutes: sample.value };
    } else {
      const mins = "minutes" in sample ? sample.minutes : 17 * 60;
      schedule = { type: "workdays", minutes_of_day: mins };
    }
    onAction({
      type: "add_task_reminder",
      input: { title: sample.title, schedule, sound_enabled: true },
    });
  }

  function dueSubline(item: TaskReminder): string {
    const now = Date.now();
    const eff = item.snoozed_until_epoch_ms ?? item.next_due_epoch_ms;
    if (!eff) return "";
    const hm = formatWallTime(eff);
    if (item.snoozed_until_epoch_ms) {
      return `${t.snoozedUntil} ${hm}`;
    }
    const diff = eff - now;
    if (diff <= 0) {
      return `${t.overdueNow} · ${hm}`;
    }
    if (diff < 60_000) {
      return `${t.dueIn} <1${t.minShort} · ${hm}`;
    }
    return `${t.dueIn} ${formatDuration(diff, lang)} · ${hm}`;
  }

  const cardStyle = { background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" };

  return (
    <div className="ep-enter h-full overflow-y-auto px-6 pb-3 pt-2 space-y-3">
      {/* Header subnote */}
      <div className="flex items-center justify-between gap-2">
        <p className="text-[12px]" style={{ color: "var(--ep-muted)" }}>
          {t.pageSub}
        </p>
      </div>

      {/* Active Due Reminder Banner */}
      {activeTask && (
        <div
          className="rounded-2xl border p-3.5 flex items-center justify-between gap-3"
          style={{
            background: "var(--ep-warn-soft)",
            borderColor: "var(--ep-warn)",
          }}
        >
          <div className="min-w-0 space-y-0.5">
            <div className="flex items-center gap-2 text-[11px] font-bold tracking-wide" style={{ color: "var(--ep-warn)" }}>
              <BellIcon className="size-3.5" />
              <span>{t.dueBadge}</span>
              <span>·</span>
              <span>
                {activeTask.late_minutes > 0
                  ? `${activeTask.late_minutes} ${t.lateSuffix}`
                  : `${t.onTime} (${formatWallTime(activeTask.due_epoch_ms)})`}
              </span>
            </div>
            <div className="text-[14.5px] font-semibold truncate">{activeTask.title}</div>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => onAction({ type: "complete_task_reminder", id: activeTask.id })}
              className="px-3.5 py-1.5 rounded-full text-[12px] font-semibold"
              style={{ background: "var(--ep-accent)", color: "var(--ep-accent-ink)" }}
            >
              {t.doneBtn}
            </button>
            <button
              type="button"
              onClick={() => onAction({ type: "snooze_task_reminder", id: activeTask.id, minutes: 5 })}
              className="px-3 py-1.5 rounded-full border text-[12px] font-medium"
              style={{ background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" }}
            >
              {t.snooze5Btn}
            </button>
            <button
              type="button"
              onClick={() => onAction({ type: "dismiss_task_reminder", id: activeTask.id })}
              className="px-2.5 py-1.5 rounded-full text-[12px] font-medium"
              style={{ color: "var(--ep-muted)" }}
            >
              {t.dismissBtn}
            </button>
          </div>
        </div>
      )}

      {/* Quick Add / Edit Form */}
      <form onSubmit={handleSubmit} className="rounded-2xl border p-3.5 space-y-2.5" style={cardStyle}>
        <div className="flex items-center justify-between gap-2">
          <span className="text-[12.5px] font-semibold">
            {editingId !== null ? t.formEditTitle : t.formAddTitle}
          </span>
          <div
            className="inline-flex items-center gap-0.5 p-0.5 rounded-full border"
            style={{ background: "var(--ep-bg-pill)", borderColor: "var(--ep-border)" }}
          >
            {(
              [
                { id: "countdown" as const, label: t.modeCountdown },
                { id: "clock" as const, label: t.modeClock },
                { id: "interval" as const, label: t.modeInterval },
              ]
            ).map((opt) => {
              const active = mode === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setMode(opt.id)}
                  className="px-2.5 py-1 rounded-full text-[11.5px] font-medium transition-colors"
                  style={{
                    background: active ? "var(--ep-bg-elev)" : "transparent",
                    color: active ? "var(--ep-ink)" : "var(--ep-muted)",
                    boxShadow: active ? "var(--ep-shadow)" : "none",
                  }}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>

        <input
          type="text"
          maxLength={120}
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          placeholder={t.titlePlaceholder}
          className="w-full px-3.5 py-2 rounded-xl border text-[13.5px]"
          style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
        />

        <div className="flex flex-wrap items-center justify-between gap-2">
          {mode === "countdown" && (
            <div className="flex items-center gap-1.5 flex-wrap">
              {[10, 15, 30, 60].map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => setDelayMinutes(m)}
                  className="px-2.5 py-1 rounded-full border text-[11.5px] font-medium tabular-nums"
                  style={{
                    background: delayMinutes === m ? "var(--ep-accent-soft)" : "var(--ep-bg-pill)",
                    borderColor: delayMinutes === m ? "var(--ep-accent)" : "var(--ep-border)",
                    color: delayMinutes === m ? "var(--ep-accent)" : "var(--ep-muted)",
                  }}
                >
                  {m}{t.minShort}
                </button>
              ))}
              <div className="inline-flex items-center gap-1 ml-1">
                <input
                  type="number"
                  min={1}
                  max={1440}
                  aria-label={t.delayMinutes}
                  value={delayMinutes}
                  onChange={(e) => setDelayMinutes(Number.parseInt(e.target.value, 10) || 1)}
                  className="w-16 px-2 py-1 rounded-xl border text-[12.5px] tabular-nums"
                  style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                />
                <span className="text-[11.5px]" style={{ color: "var(--ep-muted)" }}>
                  {t.minuteUnit}
                </span>
              </div>
            </div>
          )}

          {mode === "interval" && (
            <div className="flex items-center gap-1.5 flex-wrap">
              {[30, 45, 60, 90].map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => setEveryMinutes(m)}
                  className="px-2.5 py-1 rounded-full border text-[11.5px] font-medium tabular-nums"
                  style={{
                    background: everyMinutes === m ? "var(--ep-accent-soft)" : "var(--ep-bg-pill)",
                    borderColor: everyMinutes === m ? "var(--ep-accent)" : "var(--ep-border)",
                    color: everyMinutes === m ? "var(--ep-accent)" : "var(--ep-muted)",
                  }}
                >
                  {m}{t.minShort}
                </button>
              ))}
              <div className="inline-flex items-center gap-1 ml-1">
                <input
                  type="number"
                  min={5}
                  max={720}
                  aria-label={t.everyMinutes}
                  value={everyMinutes}
                  onChange={(e) => setEveryMinutes(Number.parseInt(e.target.value, 10) || 5)}
                  className="w-16 px-2 py-1 rounded-xl border text-[12.5px] tabular-nums"
                  style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                />
                <span className="text-[11.5px]" style={{ color: "var(--ep-muted)" }}>
                  {t.minuteUnit}
                </span>
              </div>
            </div>
          )}

          {mode === "clock" && (
            <div className="flex items-center gap-2 flex-wrap">
              <input
                type="time"
                aria-label={t.timeLabel}
                value={clockTime}
                onChange={(e) => {
                  const val = e.target.value;
                  setClockTime(val);
                  if (!dateManual) {
                    setOnceDate(smartDefaultDate(val));
                  }
                }}
                className="px-2.5 py-1 rounded-xl border text-[12.5px] tabular-nums"
                style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
              />
              <div
                className="inline-flex items-center gap-0.5 p-0.5 rounded-full border"
                style={{ background: "var(--ep-bg-pill)", borderColor: "var(--ep-border)" }}
              >
                {(
                  [
                    { id: "once" as const, label: t.freqOnce },
                    { id: "daily" as const, label: t.freqDaily },
                    { id: "workdays" as const, label: t.freqWorkdays },
                  ]
                ).map((f) => {
                  const active = clockFreq === f.id;
                  return (
                    <button
                      key={f.id}
                      type="button"
                      onClick={() => setClockFreq(f.id)}
                      className="px-2 py-0.5 rounded-full text-[11px] font-medium"
                      style={{
                        background: active ? "var(--ep-bg-elev)" : "transparent",
                        color: active ? "var(--ep-ink)" : "var(--ep-muted)",
                      }}
                    >
                      {f.label}
                    </button>
                  );
                })}
              </div>
              {clockFreq === "once" && (
                <input
                  type="date"
                  aria-label={t.dateLabel}
                  value={onceDate}
                  min={todayDateIso()}
                  onChange={(e) => {
                    setDateManual(true);
                    setOnceDate(e.target.value);
                  }}
                  className="px-2 py-1 rounded-xl border text-[12px] tabular-nums"
                  style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                />
              )}
            </div>
          )}

          <div className="flex items-center gap-1.5 ml-auto">
            <button
              type="button"
              onClick={() => setSoundEnabled((v) => !v)}
              title={t.soundLabel}
              className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-full border text-[11.5px] font-medium"
              style={{
                background: soundEnabled ? "var(--ep-accent-soft)" : "var(--ep-bg-pill)",
                borderColor: soundEnabled ? "var(--ep-accent)" : "var(--ep-border)",
                color: soundEnabled ? "var(--ep-accent)" : "var(--ep-muted)",
              }}
            >
              {soundEnabled ? <VolumeOnIcon className="size-3.5" /> : <VolumeOffIcon className="size-3.5" />}
              <span>{t.soundLabel}</span>
            </button>

            {editingId !== null && (
              <button
                type="button"
                onClick={resetForm}
                className="px-3 py-1.5 rounded-full border text-[12px] font-medium"
                style={{ borderColor: "var(--ep-border)", color: "var(--ep-muted)" }}
              >
                {t.cancelEdit}
              </button>
            )}

            <button
              type="submit"
              disabled={!title.trim()}
              className="inline-flex items-center gap-1 px-3.5 py-1.5 rounded-full text-[12.5px] font-semibold disabled:opacity-45"
              style={{ background: "var(--ep-accent)", color: "var(--ep-accent-ink)" }}
            >
              <PlusIcon className="size-3.5" />
              <span>{editingId !== null ? t.saveBtn : t.addBtn}</span>
            </button>
          </div>
        </div>
      </form>

      {/* Upcoming & Active Reminders */}
      {snapshot.reminders.length === 0 ? (
        <div className="rounded-2xl border p-4 space-y-2.5" style={cardStyle}>
          <div>
            <div className="text-[13px] font-semibold">{t.emptyTitle}</div>
            <p className="text-[12px] mt-0.5" style={{ color: "var(--ep-muted)" }}>
              {t.emptySub}
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            {t.quickSamples.map((sample) => (
              <button
                key={sample.title}
                type="button"
                onClick={() => handleQuickSample(sample)}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full border border-dashed text-[12px] font-medium transition-colors hover:bg-[var(--ep-bg-soft)]"
                style={{ borderColor: "var(--ep-border-strong)", color: "var(--ep-ink)" }}
              >
                <PlusIcon className="size-3" />
                <span>{sample.title}</span>
              </button>
            ))}
          </div>
        </div>
      ) : (
        <div className="space-y-3">
          {upcoming.length > 0 && (
            <section className="space-y-1.5">
              <div className="flex items-center justify-between px-1">
                <h2 className="text-[12px] font-semibold uppercase tracking-wider" style={{ color: "var(--ep-muted)" }}>
                  {t.upcomingHeading} ({upcoming.length})
                </h2>
              </div>
              <div className="rounded-2xl border divide-y divide-[var(--ep-border)]" style={cardStyle}>
                {upcoming.map((item) => (
                  <div key={item.id} className="px-3.5 py-2.5 flex items-center justify-between gap-3">
                    <div className="flex items-center gap-2.5 min-w-0">
                      <button
                        type="button"
                        title={t.doneBtn}
                        aria-label={`${t.doneBtn}: ${item.title}`}
                        onClick={() => onAction({ type: "complete_task_reminder", id: item.id })}
                        className="grid size-6 shrink-0 place-items-center rounded-full border transition-colors hover:bg-[var(--ep-accent-soft)]"
                        style={{ borderColor: "var(--ep-border-strong)", color: "var(--ep-accent)" }}
                      >
                        <CheckIcon className="size-3.5 opacity-60" />
                      </button>

                      <div className="min-w-0">
                        <div className="text-[13.5px] font-medium truncate">{item.title}</div>
                        <div className="flex items-center gap-2 text-[11.5px] mt-0.5 flex-wrap" style={{ color: "var(--ep-muted)" }}>
                          <span
                            className="px-2 py-0.5 rounded-full text-[10.5px] font-medium"
                            style={{ background: "var(--ep-bg-soft)", color: "var(--ep-ink)" }}
                          >
                            {scheduleLabel(item.schedule, lang)}
                          </span>
                          <span className="tabular-nums">{dueSubline(item)}</span>
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        title={t.editTooltip}
                        aria-label={t.editTooltip}
                        onClick={() => startEdit(item)}
                        className="grid size-7 place-items-center rounded-full hover:bg-[var(--ep-bg-soft)]"
                        style={{ color: "var(--ep-muted)" }}
                      >
                        <EditIcon className="size-3.5" />
                      </button>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={item.enabled}
                        onClick={() => onAction({ type: "toggle_task_reminder", id: item.id })}
                        className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors"
                        style={{ background: item.enabled ? "var(--ep-accent)" : "var(--ep-track)" }}
                      >
                        <span
                          className="inline-block size-3.5 rounded-full bg-white transition-transform"
                          style={{ transform: item.enabled ? "translateX(18px)" : "translateX(3px)" }}
                        />
                      </button>
                      <button
                        type="button"
                        title={t.deleteTooltip}
                        aria-label={t.deleteTooltip}
                        onClick={() => onAction({ type: "delete_task_reminder", id: item.id })}
                        className="grid size-7 place-items-center rounded-full hover:bg-[var(--ep-danger-soft)]"
                        style={{ color: "var(--ep-muted)" }}
                      >
                        <CloseIcon className="size-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}

          {finishedOrOff.length > 0 && (
            <section className="space-y-1.5">
              <div className="flex items-center justify-between px-1">
                <h2 className="text-[12px] font-semibold uppercase tracking-wider" style={{ color: "var(--ep-muted)" }}>
                  {t.completedHeading} ({finishedOrOff.length})
                </h2>
                <button
                  type="button"
                  onClick={() => onAction({ type: "clear_completed_task_reminders" })}
                  className="text-[11.5px] font-medium hover:underline"
                  style={{ color: "var(--ep-muted)" }}
                >
                  {t.clearCompleted}
                </button>
              </div>
              <div className="rounded-2xl border divide-y divide-[var(--ep-border)] opacity-80" style={cardStyle}>
                {finishedOrOff.map((item) => (
                  <div key={item.id} className="px-3.5 py-2 flex items-center justify-between gap-3">
                    <div className="min-w-0">
                      <div
                        className={`text-[13px] truncate ${item.completed ? "line-through" : ""}`}
                        style={{ color: "var(--ep-muted)" }}
                      >
                        {item.title}
                      </div>
                      <div className="text-[11px]" style={{ color: "var(--ep-muted)" }}>
                        {scheduleLabel(item.schedule, lang)}
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => onAction({ type: "toggle_task_reminder", id: item.id })}
                        className="px-2.5 py-1 rounded-full border text-[11px] font-medium"
                        style={{ borderColor: "var(--ep-border)", color: "var(--ep-accent)" }}
                      >
                        {t.reactivate}
                      </button>
                      <button
                        type="button"
                        title={t.deleteTooltip}
                        aria-label={t.deleteTooltip}
                        onClick={() => onAction({ type: "delete_task_reminder", id: item.id })}
                        className="grid size-7 place-items-center rounded-full hover:bg-[var(--ep-danger-soft)]"
                        style={{ color: "var(--ep-muted)" }}
                      >
                        <CloseIcon className="size-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
