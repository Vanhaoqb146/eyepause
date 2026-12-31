import { useEffect, useState } from "react";
import {
  clearStats,
  completeOnboarding,
  dispatchAction,
  getSnapshot,
  openWebsite,
  previewOverlay,
  saveSettings,
  subscribeNavigate,
  subscribeSnapshot,
  takePendingTab,
  testSound,
} from "./api";
import { Header } from "./components/Header";
import { OnboardingView } from "./components/OnboardingView";
import { RemindersView } from "./components/RemindersView";
import { SettingsView } from "./components/SettingsView";
import { StatsView } from "./components/StatsView";
import { TimerView } from "./components/TimerView";
import type { AppTab, EngineSnapshot, FrontendAction, Settings, ThemeMode } from "./types";

function resolveIsDark(mode: ThemeMode): boolean {
  if (mode === "dark") return true;
  if (mode === "light") return false;
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}

export function App() {
  const [snapshot, setSnapshot] = useState<EngineSnapshot | null>(null);
  const [activeTab, setActiveTab] = useState<AppTab>("timer");
  const [isDark, setIsDark] = useState<boolean>(false);

  function applySnapshot(next: EngineSnapshot) {
    setSnapshot((prev) => (prev && next.revision < prev.revision ? prev : next));
    setIsDark(resolveIsDark(next.settings.theme));
  }

  useEffect(() => {
    let mounted = true;
    void getSnapshot().then((snap) => {
      if (!mounted) return;
      applySnapshot(snap);
    });
    void takePendingTab().then((tab) => {
      if (!mounted) return;
      if (tab === "stats" || tab === "settings" || tab === "timer" || tab === "reminders") {
        setActiveTab(tab);
      }
    });

    const unsubSnap = subscribeSnapshot((next) => {
      if (!mounted) return;
      applySnapshot(next);
    });
    const unsubNav = subscribeNavigate((tab) => {
      if (!mounted) return;
      if (tab === "stats" || tab === "settings" || tab === "timer" || tab === "reminders") {
        setActiveTab(tab);
      }
    });

    return () => {
      mounted = false;
      void unsubSnap.then((fn) => fn());
      void unsubNav.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = isDark ? "dark" : "light";
  }, [isDark]);

  if (!snapshot) {
    return <div className="h-full" style={{ background: "var(--ep-bg)" }} />;
  }

  async function handleAction(action: FrontendAction) {
    const next = await dispatchAction(action);
    applySnapshot(next);
    if (action.type === "toggle_compact" && next.settings.compact_mode) {
      setActiveTab("timer");
    }
  }

  async function handleSaveSettings(nextSettings: Settings) {
    const next = await saveSettings(nextSettings);
    applySnapshot(next);
  }

  async function handleOnboarding(nextSettings: Settings) {
    const next = await completeOnboarding(nextSettings);
    applySnapshot(next);
    setActiveTab("timer");
  }

  async function handleClearStats() {
    const next = await clearStats();
    applySnapshot(next);
  }

  if (!snapshot.settings.onboarding_completed) {
    return <OnboardingView initialSettings={snapshot.settings} onComplete={handleOnboarding} />;
  }

  return (
    <div className="flex flex-col h-full">
      <Header
        snapshot={snapshot}
        activeTab={activeTab}
        isDark={isDark}
        onTabChange={setActiveTab}
        onAction={handleAction}
      />

      {snapshot.storage_error && (
        <div
          className="mx-6 mb-1 px-3.5 py-1.5 rounded-xl text-[12px] truncate"
          style={{ background: "var(--ep-warn-soft)", color: "var(--ep-warn)" }}
          role="alert"
        >
          {snapshot.storage_error}
        </div>
      )}

      <main className="flex-1 min-h-0">
        {activeTab === "timer" || snapshot.settings.compact_mode ? (
          <TimerView
            snapshot={snapshot}
            onAction={handleAction}
            onSaveSettings={handleSaveSettings}
            onOpenReminders={() => setActiveTab("reminders")}
          />
        ) : activeTab === "reminders" ? (
          <RemindersView snapshot={snapshot} onAction={handleAction} />
        ) : activeTab === "stats" ? (
          <StatsView snapshot={snapshot} />
        ) : (
          <SettingsView
            snapshot={snapshot}
            onSave={handleSaveSettings}
            onClearStats={handleClearStats}
            onTestSound={(preset, volume) => void testSound(preset, volume)}
            onPreviewOverlay={() => void previewOverlay()}
          />
        )}
      </main>

      <footer
        className={`shrink-0 ${
          snapshot.settings.compact_mode
            ? "px-4 pb-2.5 pt-0.5 flex justify-center"
            : "px-6 pb-2.5 pt-0.5 flex justify-end"
        }`}
      >
        <div
          className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full border text-[10.5px]"
          style={{
            background: "var(--ep-bg-elev)",
            borderColor: "var(--ep-border)",
            color: "var(--ep-muted)",
          }}
        >
          <span>Văn Hào - Lép Code AI</span>
          <span aria-hidden="true">·</span>
          <button
            type="button"
            onClick={() => void openWebsite()}
            className="font-medium transition-colors hover:underline"
            style={{ color: "var(--ep-accent)" }}
          >
            lepcodeai.com
          </button>
        </div>
      </footer>
    </div>
  );
}
