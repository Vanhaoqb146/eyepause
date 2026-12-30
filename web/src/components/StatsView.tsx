import { useState } from "react";
import { formatDuration, getStrings } from "../i18n";
import type { EngineSnapshot, Language } from "../types";
import { CheckIcon, ClockIcon, CloseIcon, FlameIcon, PauseIcon } from "./Icons";

interface StatsViewProps {
  snapshot: EngineSnapshot;
}

const DAILY_GOAL_BREAKS = 8;

function formatBarFocus(ms: number, lang: Language): string {
  const mins = Math.round(ms / 60_000);
  if (mins === 0) return "·";
  if (lang === "vi") {
    if (mins < 60) return `${mins}p`;
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return m === 0 ? `${h}g` : `${h}g${m}`;
  }
  if (mins < 60) return `${mins}m`;
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  return m === 0 ? `${h}h` : `${h}h${m}`;
}

export function StatsView({ snapshot }: StatsViewProps) {
  const [range, setRange] = useState<"today" | "week">("week");
  const [metric, setMetric] = useState<"breaks" | "focus">("breaks");
  const todayIdx = Math.max(
    0,
    snapshot.week.days.findIndex((d) => d.date === snapshot.today.date),
  );
  const [selectedIdx, setSelectedIdx] = useState<number>(todayIdx);

  const lang = snapshot.settings.language;
  const t = getStrings(lang);
  const active = range === "today" ? snapshot.today : snapshot.week;

  // Eye-care ring calculation: use real completion_rate when reminded > 0,
  // or fall back to daily goal progress so manual breaks still feel rewarding.
  const hasReminders = active.reminded > 0 && active.completion_rate !== null;
  const goalPct = Math.min(100, Math.round((snapshot.today.completed / DAILY_GOAL_BREAKS) * 100));
  const ringPct = hasReminders
    ? active.completion_rate!
    : active.completed > 0
      ? goalPct
      : 0;
  const ringStrokeColor = hasReminders
    ? ringPct >= 75
      ? "var(--ep-accent)"
      : ringPct >= 45
        ? "var(--ep-warn)"
        : "var(--ep-danger)"
    : active.completed > 0
      ? "var(--ep-accent)"
      : "var(--ep-track)";

  let insight: string;
  if (active.completed === 0 && active.reminded === 0) {
    insight = t.stats.insightEmpty;
  } else if (!hasReminders) {
    insight = t.stats.insightManual;
  } else if (ringPct >= 75) {
    insight = t.stats.insightHigh;
  } else if (ringPct >= 45) {
    insight = t.stats.insightMid;
  } else {
    insight = t.stats.insightLow;
  }

  // Best day in week for highlight line
  let bestIdx = -1;
  let bestVal = 0;
  snapshot.week.days.forEach((d, idx) => {
    if (d.completed > bestVal) {
      bestVal = d.completed;
      bestIdx = idx;
    }
  });

  // Chart calculations
  const values = snapshot.week.days.map((d) =>
    metric === "breaks" ? d.completed : Math.round(d.work_ms / 60_000),
  );
  const maxValue = Math.max(1, ...values);
  const activeDay = snapshot.week.days[selectedIdx] ?? snapshot.today;
  const activeDayLabel =
    selectedIdx === todayIdx ? t.stats.todayTag : (t.stats.fullDays[selectedIdx] ?? "");

  const cardStyle = { background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" };

  return (
    <div className="ep-enter flex flex-col justify-between h-full px-6 pb-2.5 pt-2 gap-3">
      {/* Top Range Switch + Streak Pill */}
      <div className="flex items-center justify-between gap-3 shrink-0">
        <div
          className="inline-flex items-center gap-1 p-1 rounded-full border"
          style={{ background: "var(--ep-bg-pill)", borderColor: "var(--ep-border)" }}
        >
          {(["today", "week"] as const).map((key) => {
            const selected = range === key;
            return (
              <button
                key={key}
                type="button"
                onClick={() => setRange(key)}
                className="px-4 py-1 rounded-full text-[12.5px] font-medium transition-colors"
                style={{
                  background: selected ? "var(--ep-bg-elev)" : "transparent",
                  color: selected ? "var(--ep-ink)" : "var(--ep-muted)",
                  boxShadow: selected ? "var(--ep-shadow)" : "none",
                }}
              >
                {key === "today" ? t.stats.today : t.stats.week}
              </button>
            );
          })}
        </div>

        <div
          className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-[12px]"
          style={{ background: "var(--ep-warn-soft)", color: "var(--ep-warn)" }}
        >
          <FlameIcon className="size-3.5" />
          <span className="font-semibold tabular-nums">
            {snapshot.streak_current} {t.timer.daysUnit}
          </span>
          <span className="opacity-75 text-[11px]">
            · {t.stats.bestStreak}: {snapshot.streak_best}
          </span>
        </div>
      </div>

      {/* Bento Row 1: Eye-Care Ring + Smart Insight | 2x2 Metric Tiles */}
      <div className="grid grid-cols-[1.18fr_1fr] gap-3 shrink-0">
        {/* Left: Progress Ring Card */}
        <div
          className="rounded-2xl border p-4 flex flex-col justify-between gap-3"
          style={cardStyle}
        >
          <div className="flex items-center gap-4">
            <div
              className="relative size-[86px] shrink-0 grid place-items-center"
              style={{
                filter: ringPct > 0 ? "drop-shadow(0 0 14px var(--ep-ring-glow))" : "none",
              }}
            >
              <svg viewBox="0 0 100 100" className="absolute inset-0 size-full" aria-hidden="true">
                <circle
                  cx="50"
                  cy="50"
                  r="41"
                  fill="none"
                  stroke="var(--ep-track)"
                  strokeWidth="8.5"
                />
                <circle
                  cx="50"
                  cy="50"
                  r="41"
                  fill="none"
                  stroke={ringStrokeColor}
                  strokeWidth="8.5"
                  strokeLinecap="round"
                  pathLength="100"
                  strokeDasharray={`${Math.max(ringPct > 0 ? 4 : 0, ringPct)} 100`}
                  transform="rotate(-90 50 50)"
                  style={{ transition: "stroke-dasharray 400ms cubic-bezier(0.22,1,0.36,1)" }}
                />
              </svg>
              <span className="font-display text-[21px] font-semibold leading-none tabular-nums">
                {ringPct}%
              </span>
            </div>

            <div className="min-w-0 space-y-1">
              <div className="text-[12px] font-semibold">
                {hasReminders ? t.stats.completionRate : t.stats.eyeCareScore}
              </div>
              <div className="text-[11.5px] tabular-nums" style={{ color: "var(--ep-muted)" }}>
                {hasReminders
                  ? `${active.completed_reminded}/${active.reminded} ${t.stats.ofReminders}`
                  : active.completed > 0
                    ? `${active.completed} ${t.stats.manualStartNote}`
                    : t.stats.noRemindersYet}
              </div>
              <p className="text-[11.5px] leading-snug pt-0.5" style={{ color: "var(--ep-accent)" }}>
                {insight}
              </p>
            </div>
          </div>

          {/* Bottom micro goal / best-day strip */}
          <div className="pt-2.5 border-t border-[var(--ep-border)] space-y-1.5">
            {range === "today" || bestIdx < 0 ? (
              <>
                <div className="flex items-center justify-between text-[11px]">
                  <span style={{ color: "var(--ep-muted)" }}>{t.stats.dailyGoal}</span>
                  <span className="font-semibold tabular-nums">
                    {snapshot.today.completed} / {DAILY_GOAL_BREAKS} {t.timer.breaksUnit}
                  </span>
                </div>
                <div
                  className="h-1.5 w-full rounded-full overflow-hidden"
                  style={{ background: "var(--ep-bg-soft)" }}
                >
                  <div
                    className="h-full rounded-full transition-all duration-300"
                    style={{ width: `${goalPct}%`, background: "var(--ep-accent)" }}
                  />
                </div>
              </>
            ) : (
              <div className="flex items-center justify-between text-[11.5px]">
                <span style={{ color: "var(--ep-muted)" }}>{t.stats.bestDay}</span>
                <span className="font-semibold" style={{ color: "var(--ep-ink)" }}>
                  {t.stats.fullDays[bestIdx]} ·{" "}
                  <span style={{ color: "var(--ep-accent)" }}>
                    {bestVal} {t.timer.breaksUnit}
                  </span>
                </span>
              </div>
            )}
          </div>
        </div>

        {/* Right: 2x2 Metric Tiles */}
        <div className="grid grid-cols-2 gap-2.5">
          {[
            {
              label: t.stats.completedLabel,
              value: String(active.completed),
              icon: <CheckIcon className="size-3.5" />,
              tintBg: "var(--ep-accent-soft)",
              tintFg: "var(--ep-accent)",
            },
            {
              label: t.stats.workTimeLabel,
              value: formatDuration(active.work_ms, lang),
              icon: <ClockIcon className="size-3.5" />,
              tintBg: "var(--ep-bg-soft)",
              tintFg: "var(--ep-ink)",
            },
            {
              label: t.stats.snoozedLabel,
              value: String(active.snoozed),
              icon: <PauseIcon className="size-3.5" />,
              tintBg: "var(--ep-warn-soft)",
              tintFg: "var(--ep-warn)",
            },
            {
              label: t.stats.skippedLabel,
              value: String(active.skipped),
              icon: <CloseIcon className="size-3.5" />,
              tintBg: "var(--ep-danger-soft)",
              tintFg: "var(--ep-danger)",
            },
          ].map((tile) => (
            <div
              key={tile.label}
              className="rounded-2xl border p-3 flex flex-col justify-between gap-1.5"
              style={cardStyle}
            >
              <div className="flex items-center justify-between gap-1">
                <span className="text-[11px] font-medium truncate" style={{ color: "var(--ep-muted)" }}>
                  {tile.label}
                </span>
                <span
                  className="grid size-6 place-items-center rounded-lg shrink-0"
                  style={{ background: tile.tintBg, color: tile.tintFg }}
                >
                  {tile.icon}
                </span>
              </div>
              <div className="font-display text-[20px] font-semibold leading-none tabular-nums">
                {tile.value}
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Row 2: Interactive Weekly Activity Chart */}
      <div
        className="rounded-2xl border p-4 flex-1 min-h-0 flex flex-col justify-between"
        style={cardStyle}
      >
        <div className="flex items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <h2 className="text-[13px] font-semibold shrink-0">{t.stats.chartTitle}</h2>
            <span
              className="text-[11px] px-2.5 py-0.5 rounded-full truncate tabular-nums"
              style={{ background: "var(--ep-accent-soft)", color: "var(--ep-accent)" }}
            >
              {activeDayLabel} · {activeDay.completed} {t.timer.breaksUnit} ·{" "}
              {formatDuration(activeDay.work_ms, lang)}
            </span>
          </div>

          <div
            className="inline-flex items-center gap-0.5 p-0.5 rounded-full border shrink-0"
            style={{ background: "var(--ep-bg-pill)", borderColor: "var(--ep-border)" }}
          >
            {(["breaks", "focus"] as const).map((m) => {
              const selected = metric === m;
              return (
                <button
                  key={m}
                  type="button"
                  onClick={() => setMetric(m)}
                  className="px-2.5 py-1 rounded-full text-[11px] font-medium transition-colors"
                  style={{
                    background: selected ? "var(--ep-bg-elev)" : "transparent",
                    color: selected ? "var(--ep-ink)" : "var(--ep-muted)",
                    boxShadow: selected ? "var(--ep-shadow)" : "none",
                  }}
                >
                  {m === "breaks" ? t.stats.metricBreaks : t.stats.metricFocus}
                </button>
              );
            })}
          </div>
        </div>

        {/* Bars + reference lines */}
        <div className="relative flex-1 min-h-[124px] mt-3 flex flex-col justify-end">
          {/* Subtle dashed horizontal guides */}
          <div
            className="pointer-events-none absolute inset-x-0 top-5 bottom-6 flex flex-col justify-between"
            aria-hidden="true"
          >
            <div className="border-t border-dashed border-[var(--ep-border)] opacity-60" />
            <div className="border-t border-dashed border-[var(--ep-border)] opacity-60" />
            <div className="border-t border-[var(--ep-border)] opacity-80" />
          </div>

          <div
            className="relative grid grid-cols-7 gap-3 items-end h-full pt-1"
            role="img"
            aria-label={t.stats.chartTitle}
          >
            {snapshot.week.days.map((day, idx) => {
              const val = values[idx] ?? 0;
              const pct = val === 0 ? 0 : Math.max(12, Math.round((val / maxValue) * 100));
              const isToday = idx === todayIdx;
              const isSelected = idx === selectedIdx;
              const valueLabel =
                metric === "breaks"
                  ? val > 0
                    ? String(val)
                    : "·"
                  : formatBarFocus(day.work_ms, lang);

              return (
                <button
                  key={day.date}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={() => setSelectedIdx(idx)}
                  className="flex flex-col items-center h-full justify-end gap-1.5 rounded-xl transition-colors"
                >
                  <span
                    className="text-[11px] font-semibold tabular-nums leading-none"
                    style={{
                      color: isSelected || val > 0 ? "var(--ep-ink)" : "var(--ep-muted)",
                    }}
                  >
                    {valueLabel}
                  </span>
                  <div
                    className="w-full max-w-[38px] flex-1 rounded-full flex items-end overflow-hidden"
                    style={{
                      background: isSelected ? "var(--ep-accent-soft)" : "var(--ep-bg-soft)",
                    }}
                  >
                    <div
                      className="w-full rounded-full transition-all duration-300"
                      style={{
                        height: `${pct}%`,
                        background: "var(--ep-accent)",
                        opacity: val === 0 ? 0 : isSelected || isToday ? 1 : 0.56,
                      }}
                    />
                  </div>
                  <div className="flex flex-col items-center gap-0.5 leading-none">
                    <span
                      className="text-[11.5px] font-medium"
                      style={{ color: isSelected || isToday ? "var(--ep-accent)" : "var(--ep-muted)" }}
                    >
                      {t.stats.days[idx]}
                    </span>
                    <span
                      className="size-1 rounded-full"
                      style={{ background: isToday ? "var(--ep-accent)" : "transparent" }}
                    />
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        {/* Screen-reader accessible summary table */}
        <table className="sr-only">
          <tbody>
            {snapshot.week.days.map((d, i) => (
              <tr key={d.date}>
                <td>{t.stats.fullDays[i]}</td>
                <td>{d.completed}</td>
                <td>{formatDuration(d.work_ms, lang)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
