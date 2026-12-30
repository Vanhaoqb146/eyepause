use crate::settings::SCHEMA_VERSION;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct DailyBucket {
    pub date: String,
    pub work_ms: u64,
    pub reminded: u32,
    pub completed: u32,
    pub completed_reminded: u32,
    pub snoozed: u32,
    pub skipped: u32,
}

impl DailyBucket {
    pub fn completion_rate(&self) -> Option<u8> {
        completion_rate(self.completed_reminded, self.reminded)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct DaySummary {
    pub date: String,
    pub work_ms: u64,
    pub reminded: u32,
    pub completed: u32,
    pub completed_reminded: u32,
    pub snoozed: u32,
    pub skipped: u32,
    pub completion_rate: Option<u8>,
}

impl From<DailyBucket> for DaySummary {
    fn from(b: DailyBucket) -> Self {
        let rate = b.completion_rate();
        Self {
            date: b.date,
            work_ms: b.work_ms,
            reminded: b.reminded,
            completed: b.completed,
            completed_reminded: b.completed_reminded,
            snoozed: b.snoozed,
            skipped: b.skipped,
            completion_rate: rate,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct WeeklySummary {
    pub days: Vec<DaySummary>,
    pub work_ms: u64,
    pub reminded: u32,
    pub completed: u32,
    pub completed_reminded: u32,
    pub snoozed: u32,
    pub skipped: u32,
    pub completion_rate: Option<u8>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreakInfo {
    pub current: u32,
    pub best: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct StatsStore {
    pub schema_version: u32,
    pub epoch: u64,
    pub buckets: BTreeMap<String, DailyBucket>,
}

impl Default for StatsStore {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            epoch: 1,
            buckets: BTreeMap::new(),
        }
    }
}

impl StatsStore {
    fn bucket_mut(&mut self, date: &str) -> &mut DailyBucket {
        self.buckets
            .entry(date.to_owned())
            .or_insert_with(|| DailyBucket {
                date: date.to_owned(),
                ..Default::default()
            })
    }

    pub fn add_work_ms(&mut self, date: &str, ms: u64) {
        if ms == 0 {
            return;
        }
        let b = self.bucket_mut(date);
        b.work_ms = b.work_ms.saturating_add(ms);
    }

    pub fn record_reminded(&mut self, cohort_date: &str) {
        let b = self.bucket_mut(cohort_date);
        b.reminded = b.reminded.saturating_add(1);
    }

    pub fn record_completed(&mut self, cohort_date: &str, from_reminder: bool) {
        let b = self.bucket_mut(cohort_date);
        b.completed = b.completed.saturating_add(1);
        if from_reminder {
            b.completed_reminded = b.completed_reminded.saturating_add(1);
        }
    }

    pub fn record_snoozed(&mut self, cohort_date: &str) {
        let b = self.bucket_mut(cohort_date);
        b.snoozed = b.snoozed.saturating_add(1);
    }

    pub fn record_skipped(&mut self, cohort_date: &str) {
        let b = self.bucket_mut(cohort_date);
        b.skipped = b.skipped.saturating_add(1);
    }

    pub fn clear(&mut self) {
        self.buckets.clear();
        self.epoch = self.epoch.saturating_add(1);
    }

    pub fn today_summary(&self, today: &str) -> DaySummary {
        self.buckets
            .get(today)
            .cloned()
            .unwrap_or_else(|| DailyBucket {
                date: today.to_owned(),
                ..Default::default()
            })
            .into()
    }

    pub fn weekly_summary(&self, today: &str) -> WeeklySummary {
        let Some(today_date) = parse_date(today) else {
            return WeeklySummary::default();
        };
        let days_from_monday = today_date.weekday().num_days_from_monday() as i64;
        let monday = today_date - Duration::days(days_from_monday);

        let mut days = Vec::with_capacity(7);
        let mut work_ms = 0u64;
        let mut reminded = 0u32;
        let mut completed = 0u32;
        let mut completed_reminded = 0u32;
        let mut snoozed = 0u32;
        let mut skipped = 0u32;

        for offset in 0..7 {
            let key = (monday + Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string();
            let summary = self.today_summary(&key);
            work_ms = work_ms.saturating_add(summary.work_ms);
            reminded = reminded.saturating_add(summary.reminded);
            completed = completed.saturating_add(summary.completed);
            completed_reminded = completed_reminded.saturating_add(summary.completed_reminded);
            snoozed = snoozed.saturating_add(summary.snoozed);
            skipped = skipped.saturating_add(summary.skipped);
            days.push(summary);
        }

        WeeklySummary {
            days,
            work_ms,
            reminded,
            completed,
            completed_reminded,
            snoozed,
            skipped,
            completion_rate: completion_rate(completed_reminded, reminded),
        }
    }

    pub fn streaks(&self, today: &str) -> StreakInfo {
        let Some(today_date) = parse_date(today) else {
            return StreakInfo::default();
        };

        // Best streak across all recorded dates
        let mut best = 0u32;
        let mut run = 0u32;
        let mut prev_date: Option<NaiveDate> = None;

        for (key, bucket) in &self.buckets {
            if bucket.completed == 0 {
                continue;
            }
            let Some(date) = parse_date(key) else {
                continue;
            };
            if let Some(prev) = prev_date
                && date == prev + Duration::days(1)
            {
                run = run.saturating_add(1);
            } else {
                run = 1;
            }
            if run > best {
                best = run;
            }
            prev_date = Some(date);
        }

        // Current streak anchored at today, or yesterday if today has 0 completed so far
        let has_completed = |d: NaiveDate| {
            let key = d.format("%Y-%m-%d").to_string();
            self.buckets.get(&key).is_some_and(|b| b.completed > 0)
        };
        let mut cursor = if has_completed(today_date) {
            today_date
        } else {
            today_date - Duration::days(1)
        };
        let mut current = 0u32;
        while has_completed(cursor) {
            current = current.saturating_add(1);
            cursor -= Duration::days(1);
        }

        StreakInfo { current, best }
    }
}

fn completion_rate(completed_reminded: u32, reminded: u32) -> Option<u8> {
    if reminded == 0 {
        return None;
    }
    let pct = ((completed_reminded as u64) * 100 + (reminded as u64 / 2)) / (reminded as u64);
    Some(pct.min(100) as u8)
}

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}
