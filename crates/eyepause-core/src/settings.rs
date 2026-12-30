use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    #[default]
    Standard202020,
    Pomodoro255,
    DeepWork455,
    Custom,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BreakMode {
    #[default]
    Gentle,
    OverlayLock,
    OsLock,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OverlayLockLevel {
    #[default]
    Soft,
    Strict,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Vi,
    En,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SoundPreset {
    #[default]
    SoftChime,
    Woodblock,
    CalmBowl,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub onboarding_completed: bool,
    pub preset: Preset,

    // Timing & Long Break
    pub work_minutes: u32,
    pub short_break_seconds: u32,
    pub long_break_enabled: bool,
    pub long_break_every_cycles: u32,
    pub long_break_minutes: u32,

    // Enforcement & Pre-break
    pub break_mode: BreakMode,
    pub overlay_lock_level: OverlayLockLevel,
    pub long_break_os_lock: bool,
    pub pre_break_enabled: bool,
    pub pre_break_seconds: u32,
    pub snooze_minutes: u32,
    pub gentle_auto_hide_seconds: u32,

    // Activity & Smart Focus
    pub idle_enabled: bool,
    pub idle_minutes: u32,
    pub smart_reset_enabled: bool,
    pub smart_reset_minutes: u32,
    pub pause_on_fullscreen: bool,
    pub respect_dnd: bool,
    pub excluded_apps: Vec<String>,
    pub active_hours_enabled: bool,
    pub active_start_minutes: u16,
    pub active_end_minutes: u16,

    // Audio, Hotkeys & System
    pub sound_on_start: bool,
    pub sound_on_end: bool,
    pub sound_preset: SoundPreset,
    pub sound_volume: u8,
    pub global_hotkeys_enabled: bool,
    pub autostart: bool,
    pub theme: ThemeMode,
    pub language: Language,
    pub compact_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            onboarding_completed: false,
            preset: Preset::Standard202020,
            work_minutes: 20,
            short_break_seconds: 20,
            long_break_enabled: false,
            long_break_every_cycles: 3,
            long_break_minutes: 5,
            break_mode: BreakMode::Gentle,
            overlay_lock_level: OverlayLockLevel::Soft,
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
            excluded_apps: Vec::new(),
            active_hours_enabled: false,
            active_start_minutes: 8 * 60,
            active_end_minutes: 22 * 60,
            sound_on_start: false,
            sound_on_end: true,
            sound_preset: SoundPreset::SoftChime,
            sound_volume: 70,
            global_hotkeys_enabled: true,
            autostart: false,
            theme: ThemeMode::System,
            language: Language::Vi,
            compact_mode: false,
        }
    }
}

impl Settings {
    pub fn apply_preset(&mut self, preset: Preset) {
        self.preset = preset;
        match preset {
            Preset::Standard202020 => {
                self.work_minutes = 20;
                self.short_break_seconds = 20;
            }
            Preset::Pomodoro255 => {
                self.work_minutes = 25;
                self.short_break_seconds = 300;
            }
            Preset::DeepWork455 => {
                self.work_minutes = 45;
                self.short_break_seconds = 300;
            }
            Preset::Custom => {}
        }
    }

    pub fn sanitized(mut self) -> Self {
        self.work_minutes = self.work_minutes.clamp(1, 180);
        self.short_break_seconds = self.short_break_seconds.clamp(5, 300);
        self.long_break_every_cycles = self.long_break_every_cycles.clamp(2, 12);
        self.long_break_minutes = self.long_break_minutes.clamp(1, 30);
        self.pre_break_seconds = self.pre_break_seconds.clamp(5, 30);
        self.snooze_minutes = self.snooze_minutes.clamp(1, 30);
        self.gentle_auto_hide_seconds = self.gentle_auto_hide_seconds.clamp(10, 120);
        self.idle_minutes = self.idle_minutes.clamp(1, 60);
        self.smart_reset_minutes = self.smart_reset_minutes.clamp(2, 60);
        self.active_start_minutes %= 24 * 60;
        self.active_end_minutes %= 24 * 60;
        self.sound_volume = self.sound_volume.clamp(0, 100);

        let mut cleaned_apps: Vec<String> = Vec::new();
        for app in self.excluded_apps {
            let trimmed = app.trim().to_ascii_lowercase();
            if trimmed.is_empty() || trimmed.len() > 128 {
                continue;
            }
            let normalized = if trimmed.ends_with(".exe") {
                trimmed
            } else {
                format!("{trimmed}.exe")
            };
            if !cleaned_apps.contains(&normalized) {
                cleaned_apps.push(normalized);
            }
        }
        cleaned_apps.truncate(64);
        self.excluded_apps = cleaned_apps;
        self
    }

    pub fn is_within_active_hours(&self, local_minutes_of_day: u16) -> bool {
        if !self.active_hours_enabled {
            return true;
        }
        let start = self.active_start_minutes;
        let end = self.active_end_minutes;
        let now = local_minutes_of_day % (24 * 60);
        if start == end {
            return true;
        }
        if start < end {
            now >= start && now < end
        } else {
            // Overnight active window (e.g. 20:00 - 04:00)
            now >= start || now < end
        }
    }

    pub fn is_app_excluded(&self, proc_name: Option<&str>) -> Option<String> {
        let name = proc_name?;
        let lower = name.to_ascii_lowercase();
        self.excluded_apps
            .iter()
            .find(|entry| entry.as_str() == lower)
            .cloned()
    }
}
