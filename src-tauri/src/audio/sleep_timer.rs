use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub enum SleepTimerKind {
    /// Trigger when the current track ends (don't advance to the next).
    EndOfTrack,
    /// Trigger at a fixed deadline from now.
    Minutes(u64),
}

#[derive(Clone, Debug)]
pub struct SleepTimerState {
    pub kind: SleepTimerKind,
    /// Deadline for `Minutes` timers. None for `EndOfTrack`.
    pub deadline: Option<Instant>,
}

impl SleepTimerState {
    pub fn end_of_track() -> Self {
        Self { kind: SleepTimerKind::EndOfTrack, deadline: None }
    }

    pub fn minutes(mins: u64) -> Self {
        Self {
            kind: SleepTimerKind::Minutes(mins),
            deadline: Some(Instant::now() + Duration::from_secs(mins * 60)),
        }
    }

    pub fn remaining_secs(&self) -> Option<u64> {
        self.deadline.map(|d| {
            let now = Instant::now();
            if d > now { (d - now).as_secs() } else { 0 }
        })
    }

    pub fn is_expired(&self) -> bool {
        match self.deadline {
            Some(d) => Instant::now() >= d,
            None => false,
        }
    }

    pub fn info(&self) -> SleepTimerInfo {
        match &self.kind {
            SleepTimerKind::EndOfTrack => SleepTimerInfo::EndOfTrack,
            SleepTimerKind::Minutes(_) => SleepTimerInfo::Minutes {
                remaining_secs: self.remaining_secs().unwrap_or(0),
            },
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SleepTimerInfo {
    EndOfTrack,
    Minutes { remaining_secs: u64 },
}