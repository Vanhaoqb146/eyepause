use crate::settings::SCHEMA_VERSION;
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};

const MAX_TITLE_LEN: usize = 120;
const RECURRING_GRACE_MS: i64 = 2 * 60 * 60_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ReminderSchedule {
    Countdown { delay_minutes: u32 },
    OnceAt { date: String, minutes_of_day: u16 },
    Daily { minutes_of_day: u16 },
    Workdays { minutes_of_day: u16 },
    Interval { every_minutes: u32 },
}

impl ReminderSchedule {
    pub fn sanitized(&self, fallback_date: &str, _fallback_minutes: u16) -> Self {
        match self {
            Self::Countdown { delay_minutes } => Self::Countdown {
                delay_minutes: (*delay_minutes).clamp(1, 24 * 60),
            },
            Self::OnceAt {
                date,
                minutes_of_day,
            } => {
                let valid_date = if NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok() {
                    date.clone()
                } else {
                    fallback_date.to_owned()
                };
                Self::OnceAt {
                    date: valid_date,
                    minutes_of_day: (*minutes_of_day).min(1439),
                }
            }
            Self::Daily { minutes_of_day } => Self::Daily {
                minutes_of_day: (*minutes_of_day).min(1439),
            },
            Self::Workdays { minutes_of_day } => Self::Workdays {
                minutes_of_day: (*minutes_of_day).min(1439),
            },
            Self::Interval { every_minutes } => Self::Interval {
                every_minutes: (*every_minutes).clamp(5, 12 * 60),
            },
        }
    }

    pub fn is_recurring(&self) -> bool {
        matches!(
            self,
            Self::Daily { .. } | Self::Workdays { .. } | Self::Interval { .. }
        )
    }

    pub fn default_once(fallback_date: &str, fallback_minutes: u16) -> Self {
        Self::OnceAt {
            date: fallback_date.to_owned(),
            minutes_of_day: fallback_minutes.min(1439),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TaskReminderInput {
    pub title: String,
    pub schedule: ReminderSchedule,
    #[serde(default = "default_true")]
    pub sound_enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct TaskReminder {
    pub id: u64,
    pub title: String,
    pub schedule: ReminderSchedule,
    pub enabled: bool,
    pub completed: bool,
    pub completed_today_date: Option<String>,
    pub next_due_epoch_ms: Option<i64>,
    pub snoozed_until_epoch_ms: Option<i64>,
    pub sound_enabled: bool,
    pub created_at_epoch_ms: i64,
}

impl Default for TaskReminder {
    fn default() -> Self {
        Self {
            id: 0,
            title: String::new(),
            schedule: ReminderSchedule::Countdown { delay_minutes: 15 },
            enabled: true,
            completed: false,
            completed_today_date: None,
            next_due_epoch_ms: None,
            snoozed_until_epoch_ms: None,
            sound_enabled: true,
            created_at_epoch_ms: 0,
        }
    }
}

impl TaskReminder {
    pub fn effective_due_ms(&self) -> Option<i64> {
        self.snoozed_until_epoch_ms.or(self.next_due_epoch_ms)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ActiveTaskPopup {
    pub id: u64,
    pub title: String,
    pub due_epoch_ms: i64,
    pub late_minutes: u32,
    pub is_recurring: bool,
    pub sound_enabled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct RemindersStore {
    pub schema_version: u32,
    pub next_id: u64,
    pub items: Vec<TaskReminder>,
}

impl Default for RemindersStore {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            next_id: 1,
            items: Vec::new(),
        }
    }
}

impl RemindersStore {
    pub fn sanitize_after_load(&mut self, local_date: &str, local_minutes: u16, now_wall_ms: i64) {
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let mut max_id = 0u64;
        self.items.retain_mut(|item| {
            item.title = sanitize_title(&item.title);
            if item.title.is_empty() {
                return false;
            }
            item.schedule = item.schedule.sanitized(local_date, local_minutes);
            max_id = max_id.max(item.id);
            if item.enabled && !item.completed && item.next_due_epoch_ms.is_none() {
                item.next_due_epoch_ms = compute_initial_due_ms(
                    &item.schedule,
                    local_date,
                    local_minutes,
                    now_wall_ms,
                );
            }
            true
        });
        if self.next_id <= max_id {
            self.next_id = max_id.saturating_add(1);
        }
    }

    pub fn add(
        &mut self,
        input: TaskReminderInput,
        local_date: &str,
        local_minutes: u16,
        now_wall_ms: i64,
    ) -> Option<&TaskReminder> {
        let title = sanitize_title(&input.title);
        if title.is_empty() {
            return None;
        }
        let schedule = input.schedule.sanitized(local_date, local_minutes);
        let id = self.next_id.max(1);
        self.next_id = id.saturating_add(1);
        let due = compute_initial_due_ms(&schedule, local_date, local_minutes, now_wall_ms);
        self.items.push(TaskReminder {
            id,
            title,
            schedule,
            enabled: true,
            completed: false,
            completed_today_date: None,
            next_due_epoch_ms: due,
            snoozed_until_epoch_ms: None,
            sound_enabled: input.sound_enabled,
            created_at_epoch_ms: now_wall_ms,
        });
        self.items.last()
    }

    pub fn update(
        &mut self,
        id: u64,
        input: TaskReminderInput,
        local_date: &str,
        local_minutes: u16,
        now_wall_ms: i64,
    ) -> bool {
        let title = sanitize_title(&input.title);
        if title.is_empty() {
            return false;
        }
        let Some(item) = self.items.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        let schedule = input.schedule.sanitized(local_date, local_minutes);
        item.title = title;
        item.schedule = schedule;
        item.sound_enabled = input.sound_enabled;
        item.enabled = true;
        item.completed = false;
        item.completed_today_date = None;
        item.snoozed_until_epoch_ms = None;
        item.next_due_epoch_ms =
            compute_initial_due_ms(&item.schedule, local_date, local_minutes, now_wall_ms);
        true
    }

    pub fn toggle(&mut self, id: u64, local_date: &str, local_minutes: u16, now_wall_ms: i64) -> bool {
        let Some(item) = self.items.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        if item.enabled && !item.completed {
            item.enabled = false;
            item.snoozed_until_epoch_ms = None;
        } else {
            item.enabled = true;
            item.completed = false;
            item.snoozed_until_epoch_ms = None;
            item.next_due_epoch_ms =
                compute_initial_due_ms(&item.schedule, local_date, local_minutes, now_wall_ms);
        }
        true
    }

    pub fn delete(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|r| r.id != id);
        self.items.len() != before
    }

    pub fn clear_completed(&mut self) -> bool {
        let before = self.items.len();
        self.items.retain(|r| !r.completed && r.enabled);
        self.items.len() != before
    }

    pub fn complete(
        &mut self,
        id: u64,
        local_date: &str,
        local_minutes: u16,
        now_wall_ms: i64,
    ) -> bool {
        let Some(item) = self.items.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        item.snoozed_until_epoch_ms = None;
        if item.schedule.is_recurring() {
            item.completed_today_date = Some(local_date.to_owned());
            item.next_due_epoch_ms = Some(compute_next_recurring_due_ms(
                &item.schedule,
                local_date,
                local_minutes,
                now_wall_ms,
            ));
        } else {
            item.completed = true;
            item.enabled = false;
            item.next_due_epoch_ms = None;
        }
        true
    }

    pub fn snooze(&mut self, id: u64, minutes: u32, now_wall_ms: i64) -> bool {
        let Some(item) = self.items.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        if !item.enabled || item.completed {
            return false;
        }
        let mins = i64::from(minutes.clamp(1, 240));
        item.snoozed_until_epoch_ms = Some(now_wall_ms.saturating_add(mins * 60_000));
        true
    }

    pub fn dismiss(
        &mut self,
        id: u64,
        local_date: &str,
        local_minutes: u16,
        now_wall_ms: i64,
    ) -> bool {
        let Some(item) = self.items.iter_mut().find(|r| r.id == id) else {
            return false;
        };
        item.snoozed_until_epoch_ms = None;
        if item.schedule.is_recurring() {
            item.next_due_epoch_ms = Some(compute_next_recurring_due_ms(
                &item.schedule,
                local_date,
                local_minutes,
                now_wall_ms,
            ));
        } else {
            item.enabled = false;
            item.next_due_epoch_ms = None;
        }
        true
    }

    /// Advances recurring schedules whose un-snoozed slot was missed by more than 2 hours
    /// (e.g. PC stayed off for days), and returns the oldest due reminder if one is ready now.
    /// The `bool` indicates whether `items` was mutated and needs saving.
    pub fn poll_due(
        &mut self,
        local_date: &str,
        local_minutes: u16,
        now_wall_ms: i64,
    ) -> (Option<ActiveTaskPopup>, bool) {
        let mut mutated = false;
        let mut best: Option<(i64, ActiveTaskPopup)> = None;

        for item in &mut self.items {
            if !item.enabled || item.completed {
                continue;
            }
            let Some(eff_due) = item.effective_due_ms() else {
                continue;
            };
            if now_wall_ms < eff_due {
                continue;
            }

            let late_ms = now_wall_ms - eff_due;
            if item.snoozed_until_epoch_ms.is_none()
                && item.schedule.is_recurring()
                && late_ms > RECURRING_GRACE_MS
            {
                item.next_due_epoch_ms = Some(compute_next_recurring_due_ms(
                    &item.schedule,
                    local_date,
                    local_minutes,
                    now_wall_ms,
                ));
                mutated = true;
                continue;
            }

            let late_minutes = (late_ms / 60_000).min(u64::from(u32::MAX) as i64) as u32;
            let candidate = ActiveTaskPopup {
                id: item.id,
                title: item.title.clone(),
                due_epoch_ms: eff_due,
                late_minutes,
                is_recurring: item.schedule.is_recurring(),
                sound_enabled: item.sound_enabled,
            };
            if best.as_ref().is_none_or(|(best_due, _)| eff_due < *best_due) {
                best = Some((eff_due, candidate));
            }
        }

        (best.map(|(_, popup)| popup), mutated)
    }
}

fn sanitize_title(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_TITLE_LEN)
        .collect()
}

fn minute_floor_epoch_ms(now_wall_ms: i64) -> i64 {
    now_wall_ms - now_wall_ms.rem_euclid(60_000)
}

fn epoch_for_date_minute(
    target_date: NaiveDate,
    target_minute: u16,
    current_date: NaiveDate,
    current_minute: u16,
    now_wall_ms: i64,
) -> i64 {
    let day_diff = target_date.signed_duration_since(current_date).num_days();
    let min_diff = day_diff * 1_440 + (i64::from(target_minute) - i64::from(current_minute));
    minute_floor_epoch_ms(now_wall_ms).saturating_add(min_diff * 60_000)
}

fn is_workday(date: NaiveDate) -> bool {
    !matches!(date.weekday(), Weekday::Sat | Weekday::Sun)
}

fn compute_initial_due_ms(
    schedule: &ReminderSchedule,
    local_date: &str,
    local_minutes: u16,
    now_wall_ms: i64,
) -> Option<i64> {
    let cur_date = NaiveDate::parse_from_str(local_date, "%Y-%m-%d").ok()?;
    match schedule {
        ReminderSchedule::Countdown { delay_minutes } => {
            Some(now_wall_ms.saturating_add(i64::from(*delay_minutes) * 60_000))
        }
        ReminderSchedule::Interval { every_minutes } => {
            Some(now_wall_ms.saturating_add(i64::from(*every_minutes) * 60_000))
        }
        ReminderSchedule::OnceAt {
            date,
            minutes_of_day,
        } => {
            let target_date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap_or(cur_date);
            Some(epoch_for_date_minute(
                target_date,
                *minutes_of_day,
                cur_date,
                local_minutes,
                now_wall_ms,
            ))
        }
        ReminderSchedule::Daily { .. } | ReminderSchedule::Workdays { .. } => {
            Some(compute_next_recurring_due_ms(
                schedule,
                local_date,
                local_minutes,
                now_wall_ms,
            ))
        }
    }
}

fn compute_next_recurring_due_ms(
    schedule: &ReminderSchedule,
    local_date: &str,
    local_minutes: u16,
    now_wall_ms: i64,
) -> i64 {
    let Ok(cur_date) = NaiveDate::parse_from_str(local_date, "%Y-%m-%d") else {
        return now_wall_ms.saturating_add(24 * 60 * 60_000);
    };

    match schedule {
        ReminderSchedule::Interval { every_minutes } => {
            now_wall_ms.saturating_add(i64::from(*every_minutes) * 60_000)
        }
        ReminderSchedule::Daily { minutes_of_day } => {
            let mut target_date = cur_date;
            if *minutes_of_day <= local_minutes {
                target_date += Duration::days(1);
            }
            epoch_for_date_minute(
                target_date,
                *minutes_of_day,
                cur_date,
                local_minutes,
                now_wall_ms,
            )
        }
        ReminderSchedule::Workdays { minutes_of_day } => {
            let mut target_date = cur_date;
            if *minutes_of_day <= local_minutes || !is_workday(target_date) {
                target_date += Duration::days(1);
                while !is_workday(target_date) {
                    target_date += Duration::days(1);
                }
            }
            epoch_for_date_minute(
                target_date,
                *minutes_of_day,
                cur_date,
                local_minutes,
                now_wall_ms,
            )
        }
        ReminderSchedule::Countdown { delay_minutes } => {
            now_wall_ms.saturating_add(i64::from(*delay_minutes) * 60_000)
        }
        ReminderSchedule::OnceAt { .. } => now_wall_ms.saturating_add(24 * 60 * 60_000),
    }
}
