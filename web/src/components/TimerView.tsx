import { useEffect, useRef, useState } from "react";
import { formatDuration, formatMmSs, formatWallTime, getStrings } from "../i18n";
import type { BreakMode, EngineSnapshot, FrontendAction, Preset, Settings } from "../types";
import {
  BellIcon,
  ChevronDownIcon,
  CloseIcon,
  EyeIcon,
  FlameIcon,
  LockIcon,
  PauseIcon,
  PlayIcon,
  RotateIcon,
  ShieldIcon,
} from "./Icons";

interface TimerViewProps {
  snapshot: EngineSnapshot;
  onAction: (action: FrontendAction) => void;
  onSaveSettings: (settings: Settings) => Promise<void>;
  onOpenReminders?: () => void;
}

const PRESETS: Preset[] = ["standard202020", "pomodoro255", "deep_work455", "custom"];
const MODES: BreakMode[] = ["gentle", "overlay_lock", "os_lock"];
const QUICK_WORK_MINS = [15, 30, 60];
const QUICK_BREAK_SECS = [20, 60, 300] as const;

export function TimerView({ snapshot, onAction, onSaveSettings, onOpenReminders }: TimerViewProps) {
  const { settings, display_status, phase, break_kind } = snapshot;
  const t = getStrings(settings.language);
  const compact = settings.compact_mode;
  const isPaused = display_status === "paused";
  const isBreakActive = phase === "break_active";
  const isBreakPending = phase === "break_pending" || phase === "pre_break";

  const [pauseMenuOpen, setPauseMenuOpen] = useState(false);
  const [customOpen, setCustomOpen] = useState(false);
  const [customWork, setCustomWork] = useState(settings.work_minutes);
  const [customBreak, setCustomBreak] = useState(settings.short_break_seconds);

  const pauseWrapRef = useRef<HTMLDivElement | null>(null);
  const presetWrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!pauseMenuOpen && !customOpen) return;
    function onPointerDown(e: PointerEvent) {
      const target = e.target as Node;
      if (pauseMenuOpen && !pauseWrapRef.current?.contains(target)) {
        setPauseMenuOpen(false);
      }
      if (customOpen && !presetWrapRef.current?.contains(target)) {
        setCustomOpen(false);
      }
    }
    function onKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape") {
        setPauseMenuOpen(false);
        setCustomOpen(false);
      }
    }
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [pauseMenuOpen, customOpen]);

  function handlePresetClick(p: Preset) {
    if (p === "custom") {
      setCustomWork(settings.work_minutes);
      setCustomBreak(settings.short_break_seconds);
      setCustomOpen((open) => !open);
      return;
    }
    setCustomOpen(false);
    onAction({ type: "select_preset", preset: p });
  }

  async function applyCustom() {
    const work = Math.max(1, Math.min(180, Math.round(customWork) || 20));
    const brk = Math.max(5, Math.min(300, Math.round(customBreak) || 20));
    setCustomOpen(false);
    await onSaveSettings({
      ...settings,
      preset: "custom",
      work_minutes: work,
      short_break_seconds: brk,
    });
  }

  function cycleMode() {
    const idx = MODES.indexOf(settings.break_mode);
    const next = MODES[(idx + 1) % MODES.length]!;
    onAction({ type: "set_break_mode", mode: next });
  }

  function statusSubtitle(): string {
    if (display_status === "working" && snapshot.next_break_wall_ms) {
      return `${t.timer.nextBreakAt} ${formatWallTime(snapshot.next_break_wall_ms)}`;
    }
    if (isPaused) {
      return snapshot.paused_until_wall_ms
        ? `${t.timer.pausedUntil} ${formatWallTime(snapshot.paused_until_wall_ms)}`
        : t.timer.pausedManual;
    }
    if (display_status === "focus_deferred") {
      return snapshot.excluded_app_name
        ? `${t.timer.deferredApp} ${snapshot.excluded_app_name}`
        : t.timer.deferredFocus;
    }
    if (display_status === "idle") return t.timer.idleMsg;
    if (display_status === "quiet_hours") return t.timer.quietMsg;
    return break_kind === "long" ? t.timer.breakLong : t.timer.breakShort;
  }

  const modeIcon =
    settings.break_mode === "gentle" ? (
      <BellIcon className="size-3.5" />
    ) : settings.break_mode === "overlay_lock" ? (
      <ShieldIcon className="size-3.5" />
    ) : (
      <LockIcon className="size-3.5" />
    );

  const ringSize = compact ? 184 : 232;
  const radius = 98;
  const stroke = compact ? 10 : 11;
  const fraction = Math.max(0.012, Math.min(1, snapshot.fraction));

  const compactLabel: Record<Preset, string> = {
    standard202020: "20-20-20",
    pomodoro255: "25/5",
    deep_work455: "45/5",
    custom: settings.language === "vi" ? "Khác" : "Custom",
  };

  return (
    <div className={`ep-enter flex flex-col justify-between h-full ${compact ? "px-4 pb-2 pt-1" : "px-6 pb-2.5 pt-2"}`}>
      {/* Top FocusFlow-style preset pill strip + Break Mode chip */}
      <div
        ref={presetWrapRef}
        className={`relative flex ${compact ? "flex-col items-center gap-2" : "items-center justify-between"}`}
      >
        <div
          className="inline-flex items-center gap-0.5 p-1 rounded-full border max-w-full"
          style={{ background: "var(--ep-bg-pill)", borderColor: "var(--ep-border)" }}
        >
          {PRESETS.map((p) => {
            const active = settings.preset === p || (p === "custom" && customOpen);
            return (
              <button
                key={p}
                type="button"
                onClick={() => handlePresetClick(p)}
                className={`${compact ? "px-2.5 text-[11.5px]" : "px-3 text-[12px]"} py-1 rounded-full font-medium whitespace-nowrap transition-colors`}
                style={{
                  background: active ? "var(--ep-bg-elev)" : "transparent",
                  color: active ? "var(--ep-ink)" : "var(--ep-muted)",
                  boxShadow: active ? "var(--ep-shadow)" : "none",
                }}
              >
                {compact ? compactLabel[p] : t.presets[p]}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={cycleMode}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full border text-[12px] font-medium transition-colors"
          style={{
            background: settings.break_mode === "gentle" ? "var(--ep-bg-elev)" : "var(--ep-accent-soft)",
            borderColor: settings.break_mode === "gentle" ? "var(--ep-border)" : "var(--ep-accent)",
            color: settings.break_mode === "gentle" ? "var(--ep-muted)" : "var(--ep-accent)",
          }}
        >
          {modeIcon}
          <span>{t.modes[settings.break_mode]}</span>
        </button>

        {/* Inline Quick Customizer Popover */}
        {customOpen && (
          <div
            role="dialog"
            aria-label={t.timer.customTitle}
            className={`absolute ${compact ? "top-[42px] left-1/2 -translate-x-1/2 w-[310px]" : "top-[44px] left-0 w-[348px]"} z-30 rounded-2xl border p-4 space-y-3`}
            style={{
              background: "var(--ep-bg-elev)",
              borderColor: "var(--ep-border-strong)",
              boxShadow: "0 18px 42px -18px rgba(0,0,0,0.35)",
            }}
          >
            <div className="flex items-center justify-between">
              <span className="text-[13px] font-semibold">{t.timer.customTitle}</span>
              <button
                type="button"
                aria-label="Close"
                onClick={() => setCustomOpen(false)}
                className="grid size-6 place-items-center rounded-full"
                style={{ color: "var(--ep-muted)" }}
              >
                <CloseIcon className="size-3.5" />
              </button>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <label className="block text-[11px] font-medium" style={{ color: "var(--ep-muted)" }}>
                  {t.timer.customWork}
                </label>
                <input
                  type="number"
                  min={1}
                  max={180}
                  value={customWork}
                  onChange={(e) => setCustomWork(Number.parseInt(e.target.value, 10) || 1)}
                  className="w-full px-2.5 py-1.5 rounded-xl border text-[13px] tabular-nums"
                  style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                />
                <div className="flex gap-1">
                  {QUICK_WORK_MINS.map((m) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setCustomWork(m)}
                      className="flex-1 py-0.5 rounded-full border text-[11px] font-medium"
                      style={{
                        background: customWork === m ? "var(--ep-accent-soft)" : "var(--ep-bg-pill)",
                        borderColor: customWork === m ? "var(--ep-accent)" : "var(--ep-border)",
                        color: customWork === m ? "var(--ep-accent)" : "var(--ep-muted)",
                      }}
                    >
                      {m}{settings.language === "vi" ? "p" : "m"}
                    </button>
                  ))}
                </div>
              </div>

              <div className="space-y-1.5">
                <label className="block text-[11px] font-medium" style={{ color: "var(--ep-muted)" }}>
                  {t.timer.customBreak}
                </label>
                <input
                  type="number"
                  min={5}
                  max={300}
                  value={customBreak}
                  onChange={(e) => setCustomBreak(Number.parseInt(e.target.value, 10) || 5)}
                  className="w-full px-2.5 py-1.5 rounded-xl border text-[13px] tabular-nums"
                  style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                />
                <div className="flex gap-1">
                  {QUICK_BREAK_SECS.map((val) => (
                    <button
                      key={val}
                      type="button"
                      onClick={() => setCustomBreak(val)}
                      className="flex-1 py-0.5 rounded-full border text-[11px] font-medium"
                      style={{
                        background: customBreak === val ? "var(--ep-accent-soft)" : "var(--ep-bg-pill)",
                        borderColor: customBreak === val ? "var(--ep-accent)" : "var(--ep-border)",
                        color: customBreak === val ? "var(--ep-accent)" : "var(--ep-muted)",
                      }}
                    >
                      {val === 300 ? (settings.language === "vi" ? "5p" : "5m") : `${val}s`}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="flex justify-end">
              <button
                type="button"
                onClick={() => void applyCustom()}
                className="px-5 py-1.5 rounded-full text-[12.5px] font-semibold"
                style={{ background: "var(--ep-accent)", color: "var(--ep-accent-ink)" }}
              >
                {t.timer.customApply}
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Centered Hero Ring */}
      <div className={`flex flex-col items-center justify-center my-auto ${compact ? "py-1" : "py-2"}`}>
        <div
          className="relative grid place-items-center"
          style={{
            width: ringSize,
            height: ringSize,
            filter: `drop-shadow(0 0 26px var(--ep-ring-glow))`,
          }}
        >
          <svg viewBox="0 0 220 220" className="absolute inset-0 size-full" aria-hidden="true">
            <circle cx="110" cy="110" r={radius} fill="none" stroke="var(--ep-track)" strokeWidth={stroke} />
            <circle
              cx="110"
              cy="110"
              r={radius}
              fill="none"
              stroke={isPaused ? "var(--ep-warn)" : "var(--ep-accent)"}
              strokeWidth={stroke}
              strokeLinecap="round"
              pathLength="1"
              strokeDasharray={`${fraction} 1`}
              transform="rotate(-90 110 110)"
              style={{ transition: "stroke-dasharray 320ms cubic-bezier(0.22,1,0.36,1)" }}
            />
          </svg>

          <div className="relative flex flex-col items-center text-center px-4">
            <span
              className="text-[11px] font-semibold tracking-[0.14em] uppercase"
              style={{ color: isPaused ? "var(--ep-warn)" : "var(--ep-accent)" }}
            >
              {t.status[display_status]}
            </span>

            <span
              className={`font-display ${compact ? "text-[42px]" : "text-[54px]"} font-semibold leading-none tracking-[-0.035em] mt-2`}
            >
              {formatMmSs(snapshot.remaining_ms)}
            </span>

            <span className="text-[12px] mt-2 max-w-[168px] truncate" style={{ color: "var(--ep-muted)" }}>
              {statusSubtitle()}
            </span>

            {settings.long_break_enabled && (
              <div
                className="flex items-center gap-1.5 mt-3"
                title={`${t.timer.cycleLabel}: ${snapshot.cycle_index}/${snapshot.cycles_per_long_break}`}
              >
                {Array.from({ length: snapshot.cycles_per_long_break }).map((_, i) => (
                  <span
                    key={i}
                    className="size-2 rounded-full transition-colors"
                    style={{
                      background: i < snapshot.cycle_index ? "var(--ep-accent)" : "var(--ep-track)",
                    }}
                  />
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Centered Pill Actions */}
        <div className={`flex flex-wrap items-center justify-center ${compact ? "gap-1.5 mt-4" : "gap-2.5 mt-4"}`}>
          {isBreakActive && snapshot.opportunity_id !== null ? (
            <button
              type="button"
              onClick={() => onAction({ type: "skip", id: snapshot.opportunity_id! })}
              className="inline-flex items-center gap-2 px-6 py-2.5 rounded-full text-[13.5px] font-semibold transition-all"
              style={{
                background: "var(--ep-accent)",
                color: "var(--ep-accent-ink)",
                boxShadow: "var(--ep-shadow)",
              }}
            >
              {t.timer.endEarly}
            </button>
          ) : isBreakPending && snapshot.opportunity_id !== null ? (
            <>
              <button
                type="button"
                onClick={() => onAction({ type: "start_break", id: snapshot.opportunity_id! })}
                className="inline-flex items-center gap-2 px-6 py-2.5 rounded-full text-[13.5px] font-semibold transition-all"
                style={{
                  background: "var(--ep-accent)",
                  color: "var(--ep-accent-ink)",
                  boxShadow: "var(--ep-shadow)",
                }}
              >
                <EyeIcon className="size-4" />
                {t.timer.startBreak}
              </button>
              <button
                type="button"
                onClick={() => onAction({ type: "snooze", id: snapshot.opportunity_id!, minutes: null })}
                className="px-4 py-2.5 rounded-full border text-[13px] font-medium"
                style={{ background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" }}
              >
                {t.timer.snooze5}
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                onClick={() => onAction({ type: "break_now" })}
                className={`inline-flex items-center gap-1.5 ${compact ? "px-4 py-2 text-[13px]" : "px-6 py-2.5 text-[13.5px]"} rounded-full font-semibold whitespace-nowrap transition-all`}
                style={{
                  background: "var(--ep-accent)",
                  color: "var(--ep-accent-ink)",
                  boxShadow: "var(--ep-shadow)",
                }}
              >
                <EyeIcon className="size-4" />
                {t.timer.restNow}
              </button>

              {isPaused ? (
                <button
                  type="button"
                  onClick={() => onAction({ type: "resume" })}
                  className={`inline-flex items-center gap-1.5 ${compact ? "px-3.5 py-2 text-[13px]" : "px-5 py-2.5 text-[13.5px]"} rounded-full border font-medium whitespace-nowrap transition-colors`}
                  style={{ background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" }}
                >
                  <PlayIcon className="size-3.5" />
                  {t.timer.resume}
                </button>
              ) : (
                <div ref={pauseWrapRef} className="relative inline-flex items-stretch">
                  <div
                    className="inline-flex items-stretch rounded-full border overflow-hidden"
                    style={{ background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" }}
                  >
                    <button
                      type="button"
                      onClick={() => {
                        setPauseMenuOpen(false);
                        onAction({ type: "toggle_pause" });
                      }}
                      className={`inline-flex items-center gap-1.5 ${compact ? "pl-3 pr-2 py-2 text-[13px]" : "pl-4 pr-3 py-2.5 text-[13.5px]"} font-medium whitespace-nowrap transition-colors`}
                    >
                      <PauseIcon className="size-3.5" />
                      {t.timer.pause}
                    </button>
                    <button
                      type="button"
                      aria-label={t.timer.pauseMenuLabel}
                      aria-expanded={pauseMenuOpen}
                      onClick={() => setPauseMenuOpen((v) => !v)}
                      className={`grid place-items-center ${compact ? "px-2" : "px-2.5"} border-l transition-colors`}
                      style={{ borderColor: "var(--ep-border)", color: "var(--ep-muted)" }}
                    >
                      <ChevronDownIcon className="size-3.5" />
                    </button>
                  </div>

                  {pauseMenuOpen && (
                    <div
                      role="menu"
                      className={`absolute bottom-[calc(100%+8px)] ${compact ? "right-0" : "left-1/2 -translate-x-1/2"} z-30 min-w-[238px] rounded-2xl border p-1.5`}
                      style={{
                        background: "var(--ep-bg-elev)",
                        borderColor: "var(--ep-border-strong)",
                        boxShadow: "0 16px 38px -16px rgba(0,0,0,0.38)",
                      }}
                    >
                      {(
                        [
                          { label: t.timer.pauseIndefinite, action: { type: "toggle_pause" } as FrontendAction },
                          { label: t.timer.pauseFor30, action: { type: "pause_for_minutes", minutes: 30 } as FrontendAction },
                          { label: t.timer.pauseFor60, action: { type: "pause_for_minutes", minutes: 60 } as FrontendAction },
                        ]
                      ).map((opt) => (
                        <button
                          key={opt.label}
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            setPauseMenuOpen(false);
                            onAction(opt.action);
                          }}
                          className="w-full text-left px-3 py-2 rounded-xl text-[12.5px] font-medium whitespace-nowrap transition-colors hover:bg-[var(--ep-bg-soft)]"
                        >
                          {opt.label}
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              )}

              <button
                type="button"
                title={t.timer.resetTitle}
                aria-label={t.timer.resetTitle}
                onClick={() => onAction({ type: "reset_cycle" })}
                className={`grid ${compact ? "size-9" : "size-10"} place-items-center rounded-full border shrink-0 transition-colors`}
                style={{
                  background: "var(--ep-bg-elev)",
                  borderColor: "var(--ep-border)",
                  color: "var(--ep-muted)",
                }}
              >
                <RotateIcon className="size-4" />
              </button>
            </>
          )}
        </div>
      </div>

      {/* Subtle next task reminder chip (when active/upcoming, standard mode) */}
      {!compact && (() => {
        const due = snapshot.active_task;
        const nextTask = [...snapshot.reminders]
          .filter((r) => r.enabled && !r.completed && (r.snoozed_until_epoch_ms ?? r.next_due_epoch_ms) !== null)
          .sort((a, b) => (a.snoozed_until_epoch_ms ?? a.next_due_epoch_ms ?? 0) - (b.snoozed_until_epoch_ms ?? b.next_due_epoch_ms ?? 0))[0];
        if (!due && !nextTask) return null;
        const targetTime = due
          ? due.due_epoch_ms
          : (nextTask!.snoozed_until_epoch_ms ?? nextTask!.next_due_epoch_ms!);
        return (
          <div className="flex justify-center pb-1.5">
            <button
              type="button"
              onClick={onOpenReminders}
              className="inline-flex items-center gap-1.5 max-w-full px-3 py-1 rounded-full border text-[11.5px] transition-colors hover:bg-[var(--ep-bg-soft)]"
              style={{
                background: due ? "var(--ep-warn-soft)" : "var(--ep-bg-elev)",
                borderColor: due ? "var(--ep-warn)" : "var(--ep-border)",
                color: due ? "var(--ep-warn)" : "var(--ep-muted)",
              }}
            >
              <BellIcon className="size-3 shrink-0" />
              <span className="font-medium shrink-0">
                {due ? t.timer.dueTaskLabel : t.timer.nextTaskLabel}:
              </span>
              <span className="truncate font-medium" style={{ color: "var(--ep-ink)" }}>
                {due ? due.title : nextTask!.title}
              </span>
              <span className="tabular-nums shrink-0">· {formatWallTime(targetTime)}</span>
            </button>
          </div>
        );
      })()}

      {/* Bottom Today Summary Strip */}
      <div
        className={`grid ${compact ? "grid-cols-2 py-2.5 px-3" : "grid-cols-3 py-3 px-4"} gap-2 rounded-2xl border`}
        style={{ background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" }}
      >
        <div className="flex flex-col items-center">
          <span className="text-[11px]" style={{ color: "var(--ep-muted)" }}>
            {t.timer.todayDone}
          </span>
          <span className="text-[15px] font-semibold tabular-nums mt-0.5">
            {snapshot.today.completed}{" "}
            <span className="text-[12px] font-normal" style={{ color: "var(--ep-muted)" }}>
              {t.timer.breaksUnit}
            </span>
          </span>
        </div>

        <div
          className={`flex flex-col items-center ${compact ? "border-l" : "border-x"}`}
          style={{ borderColor: "var(--ep-border)" }}
        >
          <span className="text-[11px]" style={{ color: "var(--ep-muted)" }}>
            {t.timer.todayWork}
          </span>
          <span className="text-[15px] font-semibold tabular-nums mt-0.5">
            {formatDuration(snapshot.today.work_ms, settings.language)}
          </span>
        </div>

        {!compact && (
          <div className="flex flex-col items-center">
            <span className="text-[11px]" style={{ color: "var(--ep-muted)" }}>
              {t.timer.streak}
            </span>
            <span className="inline-flex items-center gap-1 text-[15px] font-semibold tabular-nums mt-0.5">
              <FlameIcon className="size-3.5 text-[var(--ep-warn)]" />
              {snapshot.streak_current}{" "}
              <span className="text-[12px] font-normal" style={{ color: "var(--ep-muted)" }}>
                {t.timer.daysUnit}
              </span>
            </span>
          </div>
        )}
      </div>
    </div>
  );
}
