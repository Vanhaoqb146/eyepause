import { useEffect, useRef, useState } from "react";
import { version } from "../../package.json";
import { listRunningApps, pickExeFile } from "../api";
import { getStrings, minutesToTimeInput, timeInputToMinutes } from "../i18n";
import type {
  BreakMode,
  EngineSnapshot,
  Language,
  OverlayLockLevel,
  Settings,
  SoundPreset,
  ThemeMode,
} from "../types";
import {
  BellIcon,
  CheckIcon,
  CloseIcon,
  EyeIcon,
  EyePauseLogo,
  LockIcon,
  PlusIcon,
  RotateIcon,
  ShieldIcon,
  VolumeOnIcon,
} from "./Icons";

interface SettingsViewProps {
  snapshot: EngineSnapshot;
  onSave: (settings: Settings) => Promise<void>;
  onClearStats: () => Promise<void>;
  onTestSound: (preset: SoundPreset, volume: number) => void;
  onPreviewOverlay: () => void;
}

type ProfileKey = "gentle" | "balanced" | "deep";

const QUICK_APPS = ["zoom.exe", "ms-teams.exe", "obs64.exe", "powerpnt.exe"];

const PROFILE_PATCHES: Record<ProfileKey, Partial<Settings>> = {
  gentle: {
    preset: "standard202020",
    work_minutes: 20,
    short_break_seconds: 20,
    long_break_enabled: false,
    break_mode: "gentle",
    pre_break_enabled: true,
    pre_break_seconds: 10,
    pause_on_fullscreen: true,
    respect_dnd: true,
    smart_reset_enabled: true,
    smart_reset_minutes: 5,
    sound_on_end: true,
  },
  balanced: {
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
    pause_on_fullscreen: true,
    respect_dnd: true,
    smart_reset_enabled: true,
    smart_reset_minutes: 5,
    sound_on_end: true,
  },
  deep: {
    preset: "deep_work455",
    work_minutes: 45,
    short_break_seconds: 300,
    long_break_enabled: false,
    break_mode: "os_lock",
    pre_break_enabled: true,
    pre_break_seconds: 10,
    pause_on_fullscreen: true,
    respect_dnd: true,
    smart_reset_enabled: true,
    smart_reset_minutes: 5,
    sound_on_end: true,
  },
};

function matchesProfile(s: Settings, key: ProfileKey): boolean {
  const p = PROFILE_PATCHES[key];
  if (s.work_minutes !== p.work_minutes) return false;
  if (s.short_break_seconds !== p.short_break_seconds) return false;
  if (s.long_break_enabled !== p.long_break_enabled) return false;
  if (s.break_mode !== p.break_mode) return false;
  if (key === "balanced") {
    return (
      s.long_break_every_cycles === p.long_break_every_cycles &&
      s.long_break_minutes === p.long_break_minutes &&
      s.overlay_lock_level === p.overlay_lock_level
    );
  }
  return true;
}

function Toggle({
  checked,
  onChange,
  label,
  desc,
  inlineRight,
}: {
  checked: boolean;
  onChange: (val: boolean) => void;
  label: string;
  desc?: string;
  inlineRight?: React.ReactNode;
}) {
  return (
    <div className="flex items-start justify-between gap-3 py-2.5">
      <div className="min-w-0 flex-1">
        <div className="text-[13px] font-medium leading-snug">{label}</div>
        {desc && (
          <div className="text-[11.5px] mt-0.5 leading-snug" style={{ color: "var(--ep-muted)" }}>
            {desc}
          </div>
        )}
      </div>
      <div className="flex items-center gap-2.5 shrink-0">
        {inlineRight}
        <button
          type="button"
          role="switch"
          aria-checked={checked}
          aria-label={label}
          onClick={() => onChange(!checked)}
          className="relative w-10 h-[22px] rounded-full shrink-0 transition-colors"
          style={{ background: checked ? "var(--ep-accent)" : "var(--ep-track)" }}
        >
          <span
            className="absolute top-[3px] size-4 rounded-full bg-white shadow-sm transition-transform"
            style={{ left: checked ? "21px" : "3px" }}
          />
        </button>
      </div>
    </div>
  );
}

function NumberField({
  label,
  value,
  min,
  max,
  onChange,
  onBlur,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (v: number) => void;
  onBlur?: () => void;
}) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-[11.5px] font-medium" style={{ color: "var(--ep-muted)" }}>
        {label}
      </span>
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(e) => {
          const parsed = Number.parseInt(e.target.value, 10);
          if (!Number.isNaN(parsed)) onChange(parsed);
        }}
        onBlur={onBlur}
        className="px-3 py-1.5 rounded-xl border text-[13.5px] tabular-nums"
        style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
      />
    </label>
  );
}

export function SettingsView({
  snapshot,
  onSave,
  onClearStats,
  onTestSound,
  onPreviewOverlay,
}: SettingsViewProps) {
  const [draft, setDraft] = useState<Settings>(() => structuredClone(snapshot.settings));
  const [saveState, setSaveState] = useState<"idle" | "saving" | "saved">("saved");
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [newApp, setNewApp] = useState("");
  const [runningApps, setRunningApps] = useState<string[]>([]);
  const [confirmClear, setConfirmClear] = useState(false);
  const appInputRef = useRef<HTMLInputElement | null>(null);

  // Track exact JSON last synced with backend so 1 Hz timer ticks NEVER overwrite user edits.
  const lastSyncedJsonRef = useRef<string>(JSON.stringify(snapshot.settings));
  const debounceRef = useRef<number | null>(null);
  const savingInFlightRef = useRef<boolean>(false);
  const latestDraftRef = useRef<Settings>(draft);
  const savedBadgeTimerRef = useRef<number | null>(null);

  latestDraftRef.current = draft;

  useEffect(() => {
    const incomingJson = JSON.stringify(snapshot.settings);
    if (
      incomingJson !== lastSyncedJsonRef.current &&
      !savingInFlightRef.current &&
      debounceRef.current === null
    ) {
      lastSyncedJsonRef.current = incomingJson;
      setDraft(structuredClone(snapshot.settings));
    }
  }, [snapshot.settings]);

  useEffect(() => {
    return () => {
      if (debounceRef.current !== null) window.clearTimeout(debounceRef.current);
      if (savedBadgeTimerRef.current !== null) window.clearTimeout(savedBadgeTimerRef.current);
    };
  }, []);

  async function persist(next: Settings) {
    if (debounceRef.current !== null) {
      window.clearTimeout(debounceRef.current);
      debounceRef.current = null;
    }
    const serialized = JSON.stringify(next);
    lastSyncedJsonRef.current = serialized;
    savingInFlightRef.current = true;
    setSaveState("saving");
    try {
      await onSave(next);
      setSaveState("saved");
      if (savedBadgeTimerRef.current !== null) window.clearTimeout(savedBadgeTimerRef.current);
      savedBadgeTimerRef.current = window.setTimeout(() => setSaveState("idle"), 1800);
    } finally {
      savingInFlightRef.current = false;
    }
  }

  function commitNow(next: Settings) {
    setDraft(next);
    latestDraftRef.current = next;
    void persist(next);
  }

  function updateInstant<K extends keyof Settings>(key: K, value: Settings[K]) {
    const next: Settings = {
      ...latestDraftRef.current,
      [key]: value,
    };
    commitNow(next);
  }

  function updateDebounced<K extends keyof Settings>(key: K, value: Settings[K]) {
    const next: Settings = {
      ...latestDraftRef.current,
      [key]: value,
      ...(key === "work_minutes" || key === "short_break_seconds"
        ? { preset: "custom" as const }
        : {}),
    };
    setDraft(next);
    latestDraftRef.current = next;
    setSaveState("saving");
    if (debounceRef.current !== null) window.clearTimeout(debounceRef.current);
    debounceRef.current = window.setTimeout(() => {
      debounceRef.current = null;
      void persist(latestDraftRef.current);
    }, 350);
  }

  function flushDebounce() {
    if (debounceRef.current !== null) {
      window.clearTimeout(debounceRef.current);
      debounceRef.current = null;
      void persist(latestDraftRef.current);
    }
  }

  function applyProfile(key: ProfileKey) {
    const next: Settings = { ...latestDraftRef.current, ...PROFILE_PATCHES[key] };
    commitNow(next);
  }

  function refreshRunningApps() {
    void listRunningApps().then((list) => setRunningApps(list));
  }

  useEffect(() => {
    if (advancedOpen) {
      refreshRunningApps();
    }
  }, [advancedOpen]);

  function normalizeExeName(raw: string): string | null {
    const trimmed = raw.trim().replace(/^["']+|["']+$/g, "");
    if (!trimmed) return null;
    const parts = trimmed.split(/[\\/]/);
    const base = (parts[parts.length - 1] ?? "").trim().toLowerCase();
    if (!base) return null;
    return base.endsWith(".exe") ? base : `${base}.exe`;
  }

  function addExcludedApp(raw: string) {
    const exe = normalizeExeName(raw);
    if (!exe) {
      refreshRunningApps();
      appInputRef.current?.focus();
      return;
    }
    const current = latestDraftRef.current.excluded_apps;
    if (!current.includes(exe)) {
      updateInstant("excluded_apps", [...current, exe]);
    }
    setNewApp("");
  }

  async function handleBrowseExe() {
    const picked = await pickExeFile();
    if (picked) addExcludedApp(picked);
  }

  const t = getStrings(draft.language);
  const cardStyle = { background: "var(--ep-bg-elev)", borderColor: "var(--ep-border)" };

  return (
    <div className="ep-enter flex flex-col h-full px-6 pb-2 pt-1">
      {/* Slim header row with quiet auto-save badge */}
      <div className="flex items-center justify-between gap-3 pb-2.5 shrink-0">
        <p className="text-[12.5px] truncate" style={{ color: "var(--ep-muted)" }}>
          {t.settings.pageTitle}
        </p>
        <span
          className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium shrink-0 transition-opacity"
          style={{
            background: saveState === "saving" ? "var(--ep-warn-soft)" : "var(--ep-accent-soft)",
            color: saveState === "saving" ? "var(--ep-warn)" : "var(--ep-accent)",
            opacity: saveState === "idle" ? 0.55 : 1,
          }}
        >
          {saveState !== "saving" && <CheckIcon className="size-3" />}
          {saveState === "saving" ? t.settings.saving : t.settings.autoSaved}
        </span>
      </div>

      {/* Single cohesive guided scroll page */}
      <div className="ep-scroll flex-1 space-y-3.5 pr-1 pb-2">
        {/* 0. Recommended 1-Click Profiles */}
        <section className="space-y-2">
          <h3 className="text-[12px] font-semibold uppercase tracking-wider" style={{ color: "var(--ep-muted)" }}>
            {t.settings.profileHeading}
          </h3>
          <div className="grid grid-cols-3 gap-2.5">
            {(["gentle", "balanced", "deep"] as ProfileKey[]).map((key) => {
              const info = t.settings.profiles[key];
              const active = matchesProfile(draft, key);
              return (
                <button
                  key={key}
                  type="button"
                  onClick={() => applyProfile(key)}
                  className="text-left p-3 rounded-2xl border transition-all flex flex-col gap-1"
                  style={{
                    background: active ? "var(--ep-accent-soft)" : "var(--ep-bg-elev)",
                    borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                  }}
                >
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="text-[13px] font-semibold">{info.title}</span>
                    <span
                      className="text-[10px] font-semibold px-2 py-0.5 rounded-full shrink-0"
                      style={{
                        background: active ? "var(--ep-accent)" : "var(--ep-bg-soft)",
                        color: active ? "var(--ep-accent-ink)" : "var(--ep-muted)",
                      }}
                    >
                      {active ? t.settings.profileInUse : info.badge}
                    </span>
                  </div>
                  <p className="text-[11px] leading-snug" style={{ color: "var(--ep-muted)" }}>
                    {info.desc}
                  </p>
                </button>
              );
            })}
          </div>
        </section>

        {/* 1. Schedule & Long Break */}
        <section className="rounded-2xl border p-4 space-y-2.5" style={cardStyle}>
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-[13.5px] font-semibold">{t.settings.secCycle}</h3>
            <span className="text-[11px]" style={{ color: "var(--ep-muted)" }}>
              {t.settings.immediateNote}
            </span>
          </div>
          <div className="grid grid-cols-3 gap-3">
            <NumberField
              label={t.settings.workMin}
              value={draft.work_minutes}
              min={1}
              max={180}
              onChange={(v) => updateDebounced("work_minutes", v)}
              onBlur={flushDebounce}
            />
            <NumberField
              label={t.settings.shortBreakSec}
              value={draft.short_break_seconds}
              min={5}
              max={300}
              onChange={(v) => updateDebounced("short_break_seconds", v)}
              onBlur={flushDebounce}
            />
            <NumberField
              label={t.settings.snoozeMin}
              value={draft.snooze_minutes}
              min={1}
              max={30}
              onChange={(v) => updateDebounced("snooze_minutes", v)}
              onBlur={flushDebounce}
            />
          </div>

          <div className="pt-1 border-t border-[var(--ep-border)]">
            <Toggle
              checked={draft.long_break_enabled}
              onChange={(v) => updateInstant("long_break_enabled", v)}
              label={t.settings.longBreakToggle}
              desc={t.settings.longBreakDesc}
            />
            {draft.long_break_enabled && (
              <div className="grid grid-cols-2 gap-3 pb-1">
                <NumberField
                  label={t.settings.longBreakEvery}
                  value={draft.long_break_every_cycles}
                  min={2}
                  max={12}
                  onChange={(v) => updateDebounced("long_break_every_cycles", v)}
                  onBlur={flushDebounce}
                />
                <NumberField
                  label={t.settings.longBreakMin}
                  value={draft.long_break_minutes}
                  min={1}
                  max={30}
                  onChange={(v) => updateDebounced("long_break_minutes", v)}
                  onBlur={flushDebounce}
                />
              </div>
            )}
          </div>
        </section>

        {/* 2. Break Mode & Screen Lock */}
        <section className="rounded-2xl border p-4 space-y-3" style={cardStyle}>
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-[13.5px] font-semibold">{t.settings.secMode}</h3>
            <button
              type="button"
              onClick={onPreviewOverlay}
              className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full border text-[12px] font-medium"
              style={{ borderColor: "var(--ep-accent)", color: "var(--ep-accent)" }}
            >
              <EyeIcon className="size-3.5" />
              {t.settings.previewBtn}
            </button>
          </div>

          <div className="grid grid-cols-3 gap-2.5">
            {(
              [
                { mode: "gentle" as BreakMode, icon: <BellIcon className="size-4" />, title: t.modes.gentle, desc: t.modes.gentleDesc },
                { mode: "overlay_lock" as BreakMode, icon: <ShieldIcon className="size-4" />, title: t.modes.overlay_lock, desc: t.modes.overlayDesc },
                { mode: "os_lock" as BreakMode, icon: <LockIcon className="size-4" />, title: t.modes.os_lock, desc: t.modes.osLockDesc },
              ]
            ).map((m) => {
              const active = draft.break_mode === m.mode;
              return (
                <button
                  key={m.mode}
                  type="button"
                  onClick={() => updateInstant("break_mode", m.mode)}
                  className="text-left p-2.5 rounded-2xl border transition-all flex flex-col gap-1.5"
                  style={{
                    background: active ? "var(--ep-accent-soft)" : "var(--ep-bg)",
                    borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                  }}
                >
                  <span
                    className="grid size-7 place-items-center rounded-lg"
                    style={{
                      background: active ? "var(--ep-accent)" : "var(--ep-bg-soft)",
                      color: active ? "var(--ep-accent-ink)" : "var(--ep-muted)",
                    }}
                  >
                    {m.icon}
                  </span>
                  <div className="text-[12.5px] font-semibold">{m.title}</div>
                  <div className="text-[11px] leading-snug" style={{ color: "var(--ep-muted)" }}>
                    {m.desc}
                  </div>
                </button>
              );
            })}
          </div>

          {draft.break_mode === "overlay_lock" && (
            <div className="grid grid-cols-2 gap-2 pt-1">
              {(
                [
                  { id: "soft" as OverlayLockLevel, title: t.settings.softLock, desc: t.settings.softLockDesc },
                  { id: "strict" as OverlayLockLevel, title: t.settings.strictLock, desc: t.settings.strictLockDesc },
                ]
              ).map((lv) => {
                const active = draft.overlay_lock_level === lv.id;
                return (
                  <button
                    key={lv.id}
                    type="button"
                    onClick={() => updateInstant("overlay_lock_level", lv.id)}
                    className="text-left p-2.5 rounded-xl border"
                    style={{
                      background: active ? "var(--ep-accent-soft)" : "var(--ep-bg)",
                      borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                    }}
                  >
                    <div className="text-[12px] font-semibold">{lv.title}</div>
                    <div className="text-[11px] mt-0.5 leading-snug" style={{ color: "var(--ep-muted)" }}>
                      {lv.desc}
                    </div>
                  </button>
                );
              })}
            </div>
          )}

          <div className="divide-y divide-[var(--ep-border)] border-t border-[var(--ep-border)]">
            {draft.long_break_enabled && draft.break_mode !== "os_lock" && (
              <Toggle
                checked={draft.long_break_os_lock}
                onChange={(v) => updateInstant("long_break_os_lock", v)}
                label={t.settings.longBreakOsLock}
                desc={t.settings.longBreakOsLockDesc}
              />
            )}
            <Toggle
              checked={draft.pre_break_enabled}
              onChange={(v) => updateInstant("pre_break_enabled", v)}
              label={t.settings.preBreakToggle}
              desc={t.settings.preBreakDesc}
              inlineRight={
                <div className="flex items-center gap-1 text-[12px]" style={{ color: "var(--ep-muted)" }}>
                  <input
                    type="number"
                    min={5}
                    max={30}
                    value={draft.pre_break_seconds}
                    onChange={(e) => {
                      const p = Number.parseInt(e.target.value, 10);
                      if (!Number.isNaN(p)) updateDebounced("pre_break_seconds", p);
                    }}
                    onBlur={flushDebounce}
                    className="w-14 px-2 py-1 rounded-lg border text-center tabular-nums"
                    style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                  />
                  <span>{t.settings.preBreakSec}</span>
                </div>
              }
            />
          </div>
        </section>

        {/* 3. Smart Essentials & System */}
        <section className="rounded-2xl border p-4 space-y-1" style={cardStyle}>
          <h3 className="text-[13.5px] font-semibold mb-1">{t.settings.secSmart}</h3>
          <div className="divide-y divide-[var(--ep-border)]">
            <Toggle
              checked={draft.pause_on_fullscreen}
              onChange={(v) => updateInstant("pause_on_fullscreen", v)}
              label={t.settings.fullscreenToggle}
            />
            <Toggle
              checked={draft.respect_dnd}
              onChange={(v) => updateInstant("respect_dnd", v)}
              label={t.settings.dndToggle}
            />
            <Toggle
              checked={draft.smart_reset_enabled}
              onChange={(v) => updateInstant("smart_reset_enabled", v)}
              label={t.settings.smartResetToggle}
              desc={t.settings.smartResetDesc}
              inlineRight={
                draft.smart_reset_enabled ? (
                  <div className="flex items-center gap-1 text-[12px]" style={{ color: "var(--ep-muted)" }}>
                    <input
                      type="number"
                      min={2}
                      max={60}
                      value={draft.smart_reset_minutes}
                      onChange={(e) => {
                        const p = Number.parseInt(e.target.value, 10);
                        if (!Number.isNaN(p)) updateDebounced("smart_reset_minutes", p);
                      }}
                      onBlur={flushDebounce}
                      className="w-14 px-2 py-1 rounded-lg border text-center tabular-nums"
                      style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                    />
                    <span>{t.settings.smartResetMin}</span>
                  </div>
                ) : null
              }
            />
            <Toggle
              checked={draft.sound_on_end}
              onChange={(v) => updateInstant("sound_on_end", v)}
              label={t.settings.soundEnd}
              inlineRight={
                <div className="flex items-center gap-1.5">
                  <select
                    value={draft.sound_preset}
                    onChange={(e) => updateInstant("sound_preset", e.target.value as SoundPreset)}
                    className="px-2 py-1 rounded-lg border text-[12px]"
                    style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                  >
                    <option value="soft_chime">{t.settings.soundPresets.soft_chime}</option>
                    <option value="woodblock">{t.settings.soundPresets.woodblock}</option>
                    <option value="calm_bowl">{t.settings.soundPresets.calm_bowl}</option>
                  </select>
                  <button
                    type="button"
                    onClick={() => onTestSound(draft.sound_preset, draft.sound_volume)}
                    title={t.settings.testSound}
                    aria-label={t.settings.testSound}
                    className="grid size-7 place-items-center rounded-full border"
                    style={{ borderColor: "var(--ep-accent)", color: "var(--ep-accent)" }}
                  >
                    <VolumeOnIcon className="size-3.5" />
                  </button>
                </div>
              }
            />
            <Toggle
              checked={draft.autostart}
              onChange={(v) => updateInstant("autostart", v)}
              label={t.settings.autostartToggle}
            />
          </div>

          <div className="grid grid-cols-2 gap-4 pt-3 mt-1 border-t border-[var(--ep-border)]">
            <div>
              <div className="text-[11.5px] font-medium mb-1.5" style={{ color: "var(--ep-muted)" }}>
                {t.settings.themeLabel}
              </div>
              <div className="flex gap-1.5">
                {(["system", "light", "dark"] as ThemeMode[]).map((tm) => {
                  const active = draft.theme === tm;
                  return (
                    <button
                      key={tm}
                      type="button"
                      onClick={() => updateInstant("theme", tm)}
                      className="flex-1 py-1.5 rounded-full border text-[11.5px] font-medium"
                      style={{
                        background: active ? "var(--ep-accent-soft)" : "var(--ep-bg)",
                        borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                        color: active ? "var(--ep-accent)" : "var(--ep-muted)",
                      }}
                    >
                      {t.settings.themes[tm]}
                    </button>
                  );
                })}
              </div>
            </div>

            <div>
              <div className="text-[11.5px] font-medium mb-1.5" style={{ color: "var(--ep-muted)" }}>
                {t.settings.languageLabel}
              </div>
              <div className="flex gap-1.5">
                {(
                  [
                    { id: "vi" as Language, label: "Tiếng Việt" },
                    { id: "en" as Language, label: "English" },
                  ]
                ).map((lg) => {
                  const active = draft.language === lg.id;
                  return (
                    <button
                      key={lg.id}
                      type="button"
                      onClick={() => updateInstant("language", lg.id)}
                      className="flex-1 py-1.5 rounded-full border text-[11.5px] font-medium"
                      style={{
                        background: active ? "var(--ep-accent-soft)" : "var(--ep-bg)",
                        borderColor: active ? "var(--ep-accent)" : "var(--ep-border)",
                        color: active ? "var(--ep-accent)" : "var(--ep-muted)",
                      }}
                    >
                      {lg.label}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </section>

        {/* 4. Collapsible Advanced Options */}
        <section className="rounded-2xl border overflow-hidden" style={cardStyle}>
          <button
            type="button"
            onClick={() => setAdvancedOpen((v) => !v)}
            className="w-full flex items-center justify-between gap-3 px-4 py-3 text-left"
          >
            <div className="min-w-0">
              <div className="text-[13.5px] font-semibold">{t.settings.secAdvanced}</div>
              <div className="text-[11.5px] truncate" style={{ color: "var(--ep-muted)" }}>
                {t.settings.secAdvancedHint}
              </div>
            </div>
            <span
              className="px-3 py-1 rounded-full border text-[11.5px] font-medium shrink-0"
              style={{ borderColor: "var(--ep-border)", color: "var(--ep-muted)" }}
            >
              {advancedOpen ? t.settings.hideAdvanced : t.settings.showAdvanced}
            </span>
          </button>

          {advancedOpen && (
            <div className="px-4 pb-4 pt-2 border-t border-[var(--ep-border)] space-y-3">
              {/* App exclusions */}
              <div className="space-y-2.5">
                <h4 className="text-[12.5px] font-semibold">{t.settings.excludedAppsTitle}</h4>
                <div className="flex gap-2">
                  <input
                    ref={appInputRef}
                    type="text"
                    value={newApp}
                    onChange={(e) => setNewApp(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        addExcludedApp(newApp);
                      }
                    }}
                    placeholder={t.settings.excludedPlaceholder}
                    className="flex-1 min-w-0 px-3 py-1.5 rounded-xl border text-[12.5px]"
                    style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                  />
                  <button
                    type="button"
                    onClick={() => addExcludedApp(newApp)}
                    className="inline-flex items-center gap-1 px-3 py-1.5 rounded-xl text-[12px] font-medium shrink-0"
                    style={{ background: "var(--ep-accent)", color: "var(--ep-accent-ink)" }}
                  >
                    <PlusIcon className="size-3.5" />
                    {t.settings.addApp}
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleBrowseExe()}
                    className="px-3 py-1.5 rounded-xl border text-[12px] font-medium shrink-0"
                    style={{ borderColor: "var(--ep-border)", color: "var(--ep-ink)", background: "var(--ep-bg)" }}
                  >
                    {t.settings.browseExe}
                  </button>
                </div>

                {/* Active excluded list */}
                <div className="space-y-1.5">
                  <div className="text-[11px] font-semibold uppercase tracking-wide" style={{ color: "var(--ep-muted)" }}>
                    {t.settings.activeExcluded} ({draft.excluded_apps.length})
                  </div>
                  {draft.excluded_apps.length === 0 ? (
                    <p className="text-[11.5px]" style={{ color: "var(--ep-muted)" }}>
                      {t.settings.emptyExcluded}
                    </p>
                  ) : (
                    <div className="flex flex-wrap gap-1.5">
                      {draft.excluded_apps.map((app) => (
                        <span
                          key={app}
                          className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full border text-[11.5px] font-medium"
                          style={{
                            background: "var(--ep-accent-soft)",
                            borderColor: "var(--ep-accent)",
                            color: "var(--ep-accent)",
                          }}
                        >
                          {app}
                          <button
                            type="button"
                            onClick={() =>
                              updateInstant(
                                "excluded_apps",
                                latestDraftRef.current.excluded_apps.filter((a) => a !== app),
                              )
                            }
                            aria-label={`Remove ${app}`}
                          >
                            <CloseIcon className="size-3" />
                          </button>
                        </span>
                      ))}
                    </div>
                  )}
                </div>

                {/* Running apps on PC */}
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] font-semibold uppercase tracking-wide" style={{ color: "var(--ep-muted)" }}>
                      {t.settings.runningApps}
                    </span>
                    <button
                      type="button"
                      onClick={refreshRunningApps}
                      className="inline-flex items-center gap-1 text-[11px] font-medium"
                      style={{ color: "var(--ep-accent)" }}
                    >
                      <RotateIcon className="size-3" />
                      {t.settings.refreshRunning}
                    </button>
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {runningApps
                      .filter((app) => !draft.excluded_apps.includes(app))
                      .map((app) => (
                        <button
                          key={app}
                          type="button"
                          onClick={() => addExcludedApp(app)}
                          className="px-2.5 py-1 rounded-full border text-[11px] transition-colors"
                          style={{
                            background: "var(--ep-bg-soft)",
                            borderColor: "var(--ep-border)",
                            color: "var(--ep-ink)",
                          }}
                        >
                          + {app}
                        </button>
                      ))}
                  </div>
                </div>

                {/* Popular suggestions */}
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="text-[11px] mr-0.5" style={{ color: "var(--ep-muted)" }}>
                    {t.settings.suggestedApps}:
                  </span>
                  {QUICK_APPS.filter(
                    (q) => !draft.excluded_apps.includes(q) && !runningApps.includes(q),
                  ).map((q) => (
                    <button
                      key={q}
                      type="button"
                      onClick={() => addExcludedApp(q)}
                      className="px-2.5 py-1 rounded-full border border-dashed text-[11px]"
                      style={{ borderColor: "var(--ep-border-strong)", color: "var(--ep-muted)" }}
                    >
                      + {q}
                    </button>
                  ))}
                </div>
              </div>

              <div className="divide-y divide-[var(--ep-border)] border-t border-[var(--ep-border)]">
                <Toggle
                  checked={draft.active_hours_enabled}
                  onChange={(v) => updateInstant("active_hours_enabled", v)}
                  label={t.settings.activeHoursToggle}
                />
                {draft.active_hours_enabled && (
                  <div className="grid grid-cols-2 gap-3 py-2.5">
                    <label className="flex flex-col gap-1">
                      <span className="text-[11.5px]" style={{ color: "var(--ep-muted)" }}>
                        {t.settings.activeStart}
                      </span>
                      <input
                        type="time"
                        value={minutesToTimeInput(draft.active_start_minutes)}
                        onChange={(e) =>
                          updateDebounced("active_start_minutes", timeInputToMinutes(e.target.value))
                        }
                        onBlur={flushDebounce}
                        className="px-3 py-1.5 rounded-xl border text-[12.5px]"
                        style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                      />
                    </label>
                    <label className="flex flex-col gap-1">
                      <span className="text-[11.5px]" style={{ color: "var(--ep-muted)" }}>
                        {t.settings.activeEnd}
                      </span>
                      <input
                        type="time"
                        value={minutesToTimeInput(draft.active_end_minutes)}
                        onChange={(e) =>
                          updateDebounced("active_end_minutes", timeInputToMinutes(e.target.value))
                        }
                        onBlur={flushDebounce}
                        className="px-3 py-1.5 rounded-xl border text-[12.5px]"
                        style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                      />
                    </label>
                  </div>
                )}

                <Toggle
                  checked={draft.idle_enabled}
                  onChange={(v) => updateInstant("idle_enabled", v)}
                  label={t.settings.idleToggle}
                  inlineRight={
                    draft.idle_enabled ? (
                      <div className="flex items-center gap-1 text-[12px]" style={{ color: "var(--ep-muted)" }}>
                        <input
                          type="number"
                          min={1}
                          max={60}
                          value={draft.idle_minutes}
                          onChange={(e) => {
                            const p = Number.parseInt(e.target.value, 10);
                            if (!Number.isNaN(p)) updateDebounced("idle_minutes", p);
                          }}
                          onBlur={flushDebounce}
                          className="w-14 px-2 py-1 rounded-lg border text-center tabular-nums"
                          style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                        />
                        <span>{t.settings.smartResetMin}</span>
                      </div>
                    ) : null
                  }
                />

                <div className="py-2.5 flex items-center justify-between gap-4">
                  <span className="text-[13px] font-medium">{t.settings.autoHideSec}</span>
                  <input
                    type="number"
                    min={10}
                    max={120}
                    value={draft.gentle_auto_hide_seconds}
                    onChange={(e) => {
                      const p = Number.parseInt(e.target.value, 10);
                      if (!Number.isNaN(p)) updateDebounced("gentle_auto_hide_seconds", p);
                    }}
                    onBlur={flushDebounce}
                    className="w-20 px-2.5 py-1 rounded-lg border text-center text-[13px] tabular-nums"
                    style={{ background: "var(--ep-bg)", borderColor: "var(--ep-border)" }}
                  />
                </div>

                <Toggle
                  checked={draft.sound_on_start}
                  onChange={(v) => updateInstant("sound_on_start", v)}
                  label={t.settings.soundStart}
                />

                <label className="flex items-center gap-3 py-2.5 text-[12.5px]">
                  <span className="font-medium shrink-0">{t.settings.volume}</span>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={draft.sound_volume}
                    onChange={(e) => updateDebounced("sound_volume", Number.parseInt(e.target.value, 10))}
                    onMouseUp={flushDebounce}
                    onTouchEnd={flushDebounce}
                    className="flex-1 accent-[var(--ep-accent)]"
                  />
                  <span className="w-9 text-right tabular-nums" style={{ color: "var(--ep-muted)" }}>
                    {draft.sound_volume}%
                  </span>
                </label>

                <Toggle
                  checked={draft.global_hotkeys_enabled}
                  onChange={(v) => updateInstant("global_hotkeys_enabled", v)}
                  label={t.settings.hotkeysToggle}
                />
              </div>

              <div className="pt-2 border-t border-[var(--ep-border)] flex items-center justify-between gap-3">
                <p className="text-[11.5px] leading-snug" style={{ color: "var(--ep-muted)" }}>
                  {t.settings.privacyNote}
                </p>
                {!confirmClear ? (
                  <button
                    type="button"
                    onClick={() => setConfirmClear(true)}
                    className="px-3.5 py-1.5 rounded-full border text-[12px] font-medium shrink-0"
                    style={{ borderColor: "var(--ep-danger)", color: "var(--ep-danger)" }}
                  >
                    {t.settings.clearStats}
                  </button>
                ) : (
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={async () => {
                        await onClearStats();
                        setConfirmClear(false);
                      }}
                      className="px-3 py-1.5 rounded-full text-[12px] font-semibold"
                      style={{ background: "var(--ep-danger)", color: "#fff" }}
                    >
                      {t.settings.clearConfirm}
                    </button>
                    <button
                      type="button"
                      onClick={() => setConfirmClear(false)}
                      className="px-3 py-1.5 rounded-full border text-[12px]"
                      style={{ borderColor: "var(--ep-border)" }}
                    >
                      {t.settings.cancel}
                    </button>
                  </div>
                )}
              </div>
            </div>
          )}
        </section>

        {/* Author & Version Footer */}
        <footer
          className="rounded-2xl border px-4 py-3 flex items-center justify-between gap-3"
          style={cardStyle}
        >
          <div className="flex items-center gap-2.5 min-w-0">
            <div
              className="grid size-8 place-items-center rounded-xl shrink-0"
              style={{ background: "var(--ep-accent-soft)", color: "var(--ep-accent)" }}
            >
              <EyePauseLogo className="size-[18px]" />
            </div>
            <div className="min-w-0">
              <div className="text-[12.5px] font-semibold">EyePause v{version}</div>
              <div className="text-[11.5px] truncate" style={{ color: "var(--ep-muted)" }}>
                {t.settings.authorLabel}: <span className="font-medium" style={{ color: "var(--ep-ink)" }}>{t.settings.authorName}</span>
              </div>
            </div>
          </div>
          <span
            className="text-[11.5px] font-medium px-3 py-1 rounded-full shrink-0"
            style={{ background: "var(--ep-bg-soft)", color: "var(--ep-muted)" }}
          >
            lepcodeai.com
          </span>
        </footer>
      </div>
    </div>
  );
}
