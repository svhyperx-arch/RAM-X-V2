use std::time::{Duration, Instant};

use crate::config::normalize_threshold;

pub const COOLDOWN_SECS: u64 = 180;
pub const CPU_GUARD_LIMIT: f32 = 85.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutoCleanStatus {
    Disabled,
    Guarding,
    Cooldown(u64),
    PausedHighCpu(f32),
}

impl AutoCleanStatus {
    pub fn display_text(self) -> String {
        match self {
            AutoCleanStatus::Disabled => "Disabled".to_string(),
            AutoCleanStatus::Guarding => "Guarding • Safe Standby".to_string(),
            AutoCleanStatus::Cooldown(secs) => {
                let mins = secs / 60;
                let rem = secs % 60;
                format!("Cooldown {:02}:{:02}", mins, rem)
            }
            AutoCleanStatus::PausedHighCpu(_) => "Paused • High CPU".to_string(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutoCleanDecision {
    StatusOnly(AutoCleanStatus),
    TriggerSafeClean,
}

/// Zero-micro-stutter Auto-Clean Guard:
/// - Triggers ONLY safe Standby List cleaning (Step 4 + Step 5).
/// - Enforces a mandatory 180-second cooldown after each automatic clean.
/// - Defers automatically whenever live CPU usage exceeds 85%.
pub struct AutoCleanGuard {
    pub enabled: bool,
    pub threshold: u8,
    last_trigger: Option<Instant>,
    pub status: AutoCleanStatus,
    pub last_cpu_pct: f32,
}

impl AutoCleanGuard {
    pub fn new(enabled: bool, threshold: u8) -> Self {
        let status = if enabled {
            AutoCleanStatus::Guarding
        } else {
            AutoCleanStatus::Disabled
        };
        Self {
            enabled,
            threshold: normalize_threshold(threshold),
            last_trigger: None,
            status,
            last_cpu_pct: 0.0,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool, now: Instant) {
        self.enabled = enabled;
        self.status = self.current_status(now, self.last_cpu_pct);
    }

    pub fn set_threshold(&mut self, threshold: u8) {
        self.threshold = normalize_threshold(threshold);
    }

    pub fn cooldown_remaining(&self, now: Instant) -> u64 {
        let Some(last) = self.last_trigger else {
            return 0;
        };
        let elapsed = now.saturating_duration_since(last);
        let limit = Duration::from_secs(COOLDOWN_SECS);
        if elapsed >= limit {
            0
        } else {
            // Round up partial seconds so countdown starts cleanly at 03:00 -> 02:59 ... 00:01.
            let rem = limit - elapsed;
            rem.as_secs() + u64::from(rem.subsec_nanos() > 0)
        }
    }

    pub fn current_status(&self, now: Instant, cpu_pct: f32) -> AutoCleanStatus {
        if !self.enabled {
            return AutoCleanStatus::Disabled;
        }
        let rem = self.cooldown_remaining(now);
        if rem > 0 {
            return AutoCleanStatus::Cooldown(rem);
        }
        if cpu_pct > CPU_GUARD_LIMIT {
            return AutoCleanStatus::PausedHighCpu(cpu_pct);
        }
        AutoCleanStatus::Guarding
    }

    /// Evaluates one 1-second tick of the background guard.
    pub fn evaluate(
        &mut self,
        now: Instant,
        ram_pct: f32,
        cpu_pct: f32,
        manual_purging: bool,
    ) -> AutoCleanDecision {
        self.last_cpu_pct = cpu_pct;

        if !self.enabled {
            self.status = AutoCleanStatus::Disabled;
            return AutoCleanDecision::StatusOnly(self.status);
        }

        let rem = self.cooldown_remaining(now);
        if rem > 0 {
            self.status = AutoCleanStatus::Cooldown(rem);
            return AutoCleanDecision::StatusOnly(self.status);
        }

        if cpu_pct > CPU_GUARD_LIMIT {
            self.status = AutoCleanStatus::PausedHighCpu(cpu_pct);
            return AutoCleanDecision::StatusOnly(self.status);
        }

        if !manual_purging && ram_pct >= self.threshold as f32 {
            self.last_trigger = Some(now);
            self.status = AutoCleanStatus::Cooldown(COOLDOWN_SECS);
            return AutoCleanDecision::TriggerSafeClean;
        }

        self.status = AutoCleanStatus::Guarding;
        AutoCleanDecision::StatusOnly(self.status)
    }

    /// Starts the mandatory cooldown (e.g., if needed after an auto clean finishes).
    pub fn record_auto_clean(&mut self, now: Instant) {
        self.last_trigger = Some(now);
        self.status = if self.enabled {
            AutoCleanStatus::Cooldown(COOLDOWN_SECS)
        } else {
            AutoCleanStatus::Disabled
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_guard_never_triggers() {
        let mut guard = AutoCleanGuard::new(false, 80);
        let now = Instant::now();
        let d = guard.evaluate(now, 95.0, 10.0, false);
        assert_eq!(d, AutoCleanDecision::StatusOnly(AutoCleanStatus::Disabled));
    }

    #[test]
    fn high_cpu_defers_autoclean() {
        let mut guard = AutoCleanGuard::new(true, 80);
        let now = Instant::now();
        let d = guard.evaluate(now, 88.0, 91.5, false);
        assert_eq!(
            d,
            AutoCleanDecision::StatusOnly(AutoCleanStatus::PausedHighCpu(91.5))
        );
        assert_eq!(guard.status.display_text(), "Paused • High CPU");
    }

    #[test]
    fn triggers_and_enforces_180s_cooldown() {
        let mut guard = AutoCleanGuard::new(true, 80);
        let t0 = Instant::now();

        // Below threshold -> Guarding
        assert_eq!(
            guard.evaluate(t0, 79.4, 25.0, false),
            AutoCleanDecision::StatusOnly(AutoCleanStatus::Guarding)
        );

        // At threshold with low CPU -> Triggers safe clean
        assert_eq!(
            guard.evaluate(t0, 80.0, 25.0, false),
            AutoCleanDecision::TriggerSafeClean
        );

        // 15 seconds later -> still in 180s cooldown (165s = 02:45)
        let t1 = t0 + Duration::from_secs(15);
        assert_eq!(
            guard.evaluate(t1, 92.0, 10.0, false),
            AutoCleanDecision::StatusOnly(AutoCleanStatus::Cooldown(165))
        );
        assert_eq!(guard.status.display_text(), "Cooldown 02:45");

        // After 180 seconds -> cooldown expired, allowed to trigger again
        let t2 = t0 + Duration::from_secs(180);
        assert_eq!(
            guard.evaluate(t2, 85.0, 20.0, false),
            AutoCleanDecision::TriggerSafeClean
        );
    }

    #[test]
    fn manual_purge_in_progress_blocks_autoclean() {
        let mut guard = AutoCleanGuard::new(true, 75);
        let now = Instant::now();
        assert_eq!(
            guard.evaluate(now, 90.0, 15.0, true),
            AutoCleanDecision::StatusOnly(AutoCleanStatus::Guarding)
        );
    }
}
