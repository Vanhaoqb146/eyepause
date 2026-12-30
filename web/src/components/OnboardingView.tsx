import { useState } from "react";
import { getStrings } from "../i18n";
import type { BreakMode, Preset, Settings } from "../types";
import { BellIcon, CheckIcon, EyePauseLogo, LockIcon } from "./Icons";

interface OnboardingViewProps {
  initialSettings: Settings;
  onComplete: (settings: Settings) => void;
}

const PRESET_LIST: Preset[] = ["standard202020", "pomodoro255", "deep_work455"];

export function OnboardingView({ initialSettings, onComplete }: OnboardingViewProps) {
  const [draft, setDraft] = useState<Settings>({ ...initialSettings });
  const t = getStrings(draft.language);

  function pickPreset(preset: Preset) {
    const next = { ...draft, preset };
    if (preset === "standard202020") {
      next.work_minutes = 20;
      next.short_break_seconds = 20;
    } else if (preset === "pomodoro255") {
      next.work_minutes = 25;
      next.short_break_seconds = 300;
    } else if (preset === "deep_work455") {
      next.work_minutes = 45;
      next.short_break_seconds = 300;
    }
    setDraft(next);
  }

  function pickMode(mode: BreakMode) {
    setDraft({ ...draft, break_mode: mode });
  }

  return (
    <div className="ep-enter flex flex-col items-center justify-center h-full px-8 py-4">
      <div
        className="grid size-12 shrink-0 place-items-center rounded-2xl mb-2.5"
        style={{ background: "var(--ep-accent)", color: "var(--ep-accent-ink)" }}
      >
        <EyePauseLogo className="size-7" />
      </div>

      <span
        className="text-[11px] font-semibold tracking-[0.14em] px-3 py-0.5 rounded-full mb-2"
        style={{ background: "var(--ep-accent-soft)", color: "var(--ep-accent)" }}
      >
        {t.onboarding.badge}
      </span>

      <h1 className="font-display text-[27px] font-semibold tracking-tight text-center leading-tight">
        {t.onboarding.title}
      </h1>
      <p
        className="text-[13.5px] text-center max-w-[460px] mt-1.5 leading-snug"
        style={{ color: "var(--ep-muted)" }}
      >
        {t.onboarding.subtitle}
      </p>

      <div className="w-full max-w-[540px] mt-4 space-y-3">
        <div>
          <p className="text-[12px] font-semibold mb-2" style={{ color: "var(--ep-muted)" }}>
            {t.onboarding.choosePreset}
          </p>
          <div className="grid grid-cols-3 gap-2.5">
            {PRESET_LIST.map((preset) => {
              const active = draft.preset === preset;
              return (
                <button
                  key={preset}
                  type="button"
                  onClick={() => pickPreset(preset)}
                  className="text-left p-3 rounded-2xl border transition-all"
                  style={{
                    background: active ? "var(--ep-accent-soft)" : "var(--ep-bg-elev)",
                    borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                  }}
                >
                  <div className="flex items-center justify-between">
                    <span className="text-[13.5px] font-semibold">{t.presets[preset]}</span>
                    {active && <CheckIcon className="size-3.5 text-[var(--ep-accent)]" />}
                  </div>
                  <p className="text-[11.5px] mt-1" style={{ color: "var(--ep-muted)" }}>
                    {t.onboarding.presetMeta[preset as keyof typeof t.onboarding.presetMeta]}
                  </p>
                </button>
              );
            })}
          </div>
        </div>

        <div>
          <p className="text-[12px] font-semibold mb-2" style={{ color: "var(--ep-muted)" }}>
            {t.onboarding.chooseMode}
          </p>
          <div className="grid grid-cols-2 gap-2.5">
            {(
              [
                { mode: "gentle" as BreakMode, icon: <BellIcon className="size-4" />, title: t.onboarding.gentleTitle, sub: t.onboarding.gentleSub },
                { mode: "overlay_lock" as BreakMode, icon: <LockIcon className="size-4" />, title: t.onboarding.lockTitle, sub: t.onboarding.lockSub },
              ]
            ).map((opt) => {
              const active = draft.break_mode === opt.mode;
              return (
                <button
                  key={opt.mode}
                  type="button"
                  onClick={() => pickMode(opt.mode)}
                  className="flex items-start gap-2.5 text-left p-3 rounded-2xl border transition-all"
                  style={{
                    background: active ? "var(--ep-accent-soft)" : "var(--ep-bg-elev)",
                    borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                  }}
                >
                  <span
                    className="grid size-8 place-items-center rounded-xl shrink-0 mt-0.5"
                    style={{
                      background: active ? "var(--ep-accent)" : "var(--ep-bg-soft)",
                      color: active ? "var(--ep-accent-ink)" : "var(--ep-muted)",
                    }}
                  >
                    {opt.icon}
                  </span>
                  <div className="min-w-0">
                    <div className="text-[13px] font-semibold">{opt.title}</div>
                    <div className="text-[11.5px] mt-0.5 leading-snug" style={{ color: "var(--ep-muted)" }}>
                      {opt.sub}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        </div>

        <label
          className="flex items-center gap-2.5 px-3.5 py-2.5 rounded-xl border cursor-pointer"
          style={{ background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" }}
        >
          <input
            type="checkbox"
            checked={draft.autostart}
            onChange={(e) => setDraft({ ...draft, autostart: e.target.checked })}
            className="size-4 accent-[var(--ep-accent)] rounded"
          />
          <span className="text-[12.5px]" style={{ color: "var(--ep-muted)" }}>
            {t.onboarding.autostart}
          </span>
        </label>
      </div>

      <button
        type="button"
        onClick={() => onComplete({ ...draft, onboarding_completed: true })}
        className="mt-4 px-8 py-2.5 rounded-full text-[14px] font-semibold transition-all"
        style={{
          background: "var(--ep-accent)",
          color: "var(--ep-accent-ink)",
          boxShadow: "var(--ep-shadow)",
        }}
      >
        {t.onboarding.cta}
      </button>

      <p className="mt-2.5 text-[11px] flex items-center gap-1.5" style={{ color: "var(--ep-muted)" }}>
        <span>{t.onboarding.authorFooter}</span>
        <span aria-hidden="true">·</span>
        <span className="font-medium" style={{ color: "var(--ep-accent)" }}>lepcodeai.com</span>
      </p>
    </div>
  );
}
