import { getStrings } from "../i18n";
import type { AppTab, EngineSnapshot, FrontendAction } from "../types";
import {
  ChartIcon,
  ChecklistIcon,
  ClockIcon,
  CompactIcon,
  ExpandIcon,
  EyePauseLogo,
  MoonIcon,
  SettingsIcon,
  SunIcon,
  VolumeOffIcon,
  VolumeOnIcon,
} from "./Icons";

interface HeaderProps {
  snapshot: EngineSnapshot;
  activeTab: AppTab;
  isDark: boolean;
  onTabChange: (tab: AppTab) => void;
  onAction: (action: FrontendAction) => void;
}

export function Header({ snapshot, activeTab, isDark, onTabChange, onAction }: HeaderProps) {
  const t = getStrings(snapshot.settings.language);
  const compact = snapshot.settings.compact_mode;
  const soundOn = snapshot.settings.sound_on_end || snapshot.settings.sound_on_start;

  const activeReminderCount = snapshot.reminders.filter((r) => r.enabled && !r.completed).length;
  const hasDueTask = snapshot.active_task !== null;

  const navItems: { id: AppTab; label: string; icon: React.ReactNode; badge?: number }[] = [
    { id: "timer", label: t.nav.timer, icon: <ClockIcon className="size-3.5" /> },
    {
      id: "reminders",
      label: t.nav.reminders,
      icon: <ChecklistIcon className="size-3.5" />,
      badge: activeReminderCount > 0 ? activeReminderCount : undefined,
    },
    { id: "stats", label: t.nav.stats, icon: <ChartIcon className="size-3.5" /> },
    { id: "settings", label: t.nav.settings, icon: <SettingsIcon className="size-3.5" /> },
  ];

  return (
    <header className="flex items-center justify-between gap-2 px-5 pt-4 pb-2 shrink-0">
      <div className="flex items-center gap-2 shrink-0">
        <div
          className="grid size-8 place-items-center rounded-xl shrink-0"
          style={{ background: "var(--ep-accent-soft)", color: "var(--ep-accent)" }}
        >
          <EyePauseLogo className="size-[18px]" />
        </div>
        <span className="font-semibold tracking-tight text-[15px] whitespace-nowrap">EyePause</span>
      </div>

      {!compact && (
        <nav
          aria-label="Primary"
          className="flex items-center gap-0.5 p-1 rounded-full border shrink-0"
          style={{ background: "var(--ep-bg-pill)", borderColor: "var(--ep-border)" }}
        >
          {navItems.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => onTabChange(item.id)}
                className="flex items-center gap-1 px-2.5 py-1 rounded-full text-[12.5px] font-medium transition-colors whitespace-nowrap"
                style={{
                  background: active ? "var(--ep-bg-elev)" : "transparent",
                  color: active ? "var(--ep-ink)" : "var(--ep-muted)",
                  boxShadow: active ? "var(--ep-shadow)" : "none",
                }}
              >
                {item.icon}
                <span>{item.label}</span>
                {item.badge !== undefined && (
                  <span
                    className="px-1.5 rounded-full text-[10px] font-semibold tabular-nums leading-4"
                    style={{
                      background: hasDueTask ? "var(--ep-warn-soft)" : "var(--ep-accent-soft)",
                      color: hasDueTask ? "var(--ep-warn)" : "var(--ep-accent)",
                    }}
                  >
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      )}

      <div className="flex items-center gap-1.5 shrink-0">
        <button
          type="button"
          title={t.tooltips.soundToggle}
          aria-label={t.tooltips.soundToggle}
          onClick={() => onAction({ type: "toggle_sound" })}
          className="grid size-8 place-items-center rounded-full border transition-colors"
          style={{
            background: "var(--ep-bg-elev)",
            borderColor: "var(--ep-border)",
            color: soundOn ? "var(--ep-accent)" : "var(--ep-muted)",
          }}
        >
          {soundOn ? <VolumeOnIcon className="size-4" /> : <VolumeOffIcon className="size-4" />}
        </button>
        <button
          type="button"
          title={t.tooltips.themeToggle}
          aria-label={t.tooltips.themeToggle}
          onClick={() => onAction({ type: "set_theme", theme: isDark ? "light" : "dark" })}
          className="grid size-8 place-items-center rounded-full border transition-colors"
          style={{
            background: "var(--ep-bg-elev)",
            borderColor: "var(--ep-border)",
            color: "var(--ep-muted)",
          }}
        >
          {isDark ? <SunIcon className="size-4" /> : <MoonIcon className="size-4" />}
        </button>
        <button
          type="button"
          title={t.tooltips.compactToggle}
          aria-label={t.tooltips.compactToggle}
          onClick={() => onAction({ type: "toggle_compact" })}
          className="grid size-8 place-items-center rounded-full border transition-colors"
          style={{
            background: "var(--ep-bg-elev)",
            borderColor: "var(--ep-border)",
            color: compact ? "var(--ep-accent)" : "var(--ep-muted)",
          }}
        >
          {compact ? <ExpandIcon className="size-3.5" /> : <CompactIcon className="size-3.5" />}
        </button>
      </div>
    </header>
  );
}
