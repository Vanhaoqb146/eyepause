pub const WORK_SECONDS: u64 = 20 * 60;
pub const REST_SECONDS: u64 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Working,
    Pending,
    Resting,
}

#[derive(Clone, Copy)]
pub struct Snapshot {
    pub remaining: u64,
    pub fraction: f32,
    pub phase: Phase,
    pub paused: bool,
    pub completed: u32,
}

impl Snapshot {
    pub fn time(self) -> String {
        format!("{:02}:{:02}", self.remaining / 60, self.remaining % 60)
    }

    pub fn status(self) -> &'static str {
        match (self.phase, self.paused) {
            (_, true) => "Đang tạm dừng",
            (Phase::Working, false) => "Đang làm việc",
            (Phase::Pending, false) => "Đến giờ nghỉ mắt",
            (Phase::Resting, false) => "Đang nghỉ mắt",
        }
    }

    pub fn pause_text(self) -> &'static str {
        if self.paused {
            "Tiếp tục"
        } else {
            "Tạm dừng"
        }
    }
}

pub struct Clock {
    phase: Phase,
    remaining_ms: u64,
    last_ms: u64,
    paused: bool,
    suspended: bool,
    completed: u32,
}

impl Clock {
    pub fn new(now_ms: u64) -> Self {
        Self {
            phase: Phase::Working,
            remaining_ms: WORK_SECONDS * 1000,
            last_ms: now_ms,
            paused: false,
            suspended: false,
            completed: 0,
        }
    }

    pub fn update(&mut self, now_ms: u64) {
        let elapsed = now_ms.saturating_sub(self.last_ms);
        self.last_ms = now_ms;
        if self.paused || self.suspended || self.phase == Phase::Pending {
            return;
        }
        self.remaining_ms = self.remaining_ms.saturating_sub(elapsed);
        if self.remaining_ms == 0 {
            match self.phase {
                Phase::Working => self.request_break(),
                Phase::Resting => {
                    self.completed += 1;
                    self.skip_break();
                }
                Phase::Pending => {}
            }
        }
    }

    pub fn request_break(&mut self) {
        if self.phase == Phase::Working {
            self.paused = false;
            self.phase = Phase::Pending;
            self.remaining_ms = REST_SECONDS * 1000;
        }
    }

    pub fn start_break(&mut self) {
        if self.phase == Phase::Pending && !self.suspended {
            self.phase = Phase::Resting;
            self.paused = false;
        }
    }

    pub fn skip_break(&mut self) {
        if self.phase != Phase::Working {
            self.phase = Phase::Working;
            self.remaining_ms = WORK_SECONDS * 1000;
        }
    }

    pub fn toggle_pause(&mut self) {
        if self.phase == Phase::Working {
            self.paused = !self.paused;
        }
    }

    pub fn suspend(&mut self, value: bool, now_ms: u64) {
        self.last_ms = now_ms;
        self.suspended = value;
        if value && self.phase == Phase::Resting {
            self.phase = Phase::Pending;
            self.remaining_ms = REST_SECONDS * 1000;
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let total = if self.phase == Phase::Working {
            WORK_SECONDS
        } else {
            REST_SECONDS
        };
        Snapshot {
            remaining: self.remaining_ms.div_ceil(1000),
            fraction: self.remaining_ms as f32 / (total * 1000) as f32,
            phase: self.phase,
            paused: self.paused || self.suspended,
            completed: self.completed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_and_completion_do_not_require_a_window() {
        let mut clock = Clock::new(0);
        clock.update(1_199_001);
        assert_eq!(clock.snapshot().remaining, 1);
        clock.update(1_200_000);
        assert_eq!(clock.snapshot().phase, Phase::Pending);
        assert_eq!(clock.snapshot().remaining, 20);
        clock.start_break();
        clock.update(1_219_999);
        assert_eq!(clock.snapshot().remaining, 1);
        clock.update(1_220_000);
        assert_eq!(clock.snapshot().phase, Phase::Working);
        assert_eq!(clock.snapshot().completed, 1);
    }

    #[test]
    fn suspension_preserves_work_but_interrupts_a_break() {
        let mut clock = Clock::new(0);
        clock.update(10_000);
        clock.suspend(true, 10_000);
        clock.update(900_000);
        clock.suspend(false, 900_000);
        clock.update(901_000);
        assert_eq!(clock.snapshot().remaining, 1_189);
        clock.request_break();
        clock.start_break();
        clock.update(911_000);
        clock.suspend(true, 911_000);
        clock.suspend(false, 950_000);
        assert_eq!(clock.snapshot().phase, Phase::Pending);
        assert_eq!(clock.snapshot().remaining, 20);
        assert_eq!(clock.snapshot().completed, 0);
    }

    #[test]
    fn pause_and_resume_do_not_charge_paused_time() {
        let mut clock = Clock::new(0);
        clock.update(13_000);
        clock.toggle_pause();
        clock.update(100_000);
        clock.toggle_pause();
        clock.update(103_000);
        assert_eq!(clock.snapshot().remaining, 1_184);
    }
}
