use std::time::{Duration, Instant};

/// A fade envelope — 0.0 at start, 1.0 at end, applied to the volume.
#[derive(Clone, Copy, Debug)]
pub enum FadeDirection {
    /// Volume goes from 1.0 → 0.0
    Out,
    /// Volume goes from 0.0 → 1.0
    In,
}

/// Compute the volume multiplier at a given fraction of the fade (0.0–1.0).
/// Uses an equal-power curve so the sum of outgoing + incoming stays roughly
/// constant — avoids the perceived volume dip that a linear fade gives.
pub fn fade_multiplier(direction: FadeDirection, fraction: f64) -> f32 {
    let f = fraction.clamp(0.0, 1.0);
    let angle = f * std::f64::consts::FRAC_PI_2;
    match direction {
        FadeDirection::Out => (angle.cos()) as f32,
        FadeDirection::In => (angle.sin()) as f32,
    }
}

/// Crossfade session state — tracks timing of an in-progress fade.
#[derive(Clone, Debug)]
pub struct CrossfadeSession {
    pub started_at: Instant,
    pub duration: Duration,
}

impl CrossfadeSession {
    pub fn new(duration: Duration) -> Self {
        Self { started_at: Instant::now(), duration }
    }

    /// Fraction of the fade that has elapsed, clamped to [0, 1].
    pub fn fraction(&self) -> f64 {
        if self.duration.is_zero() {
            return 1.0;
        }
        let elapsed = self.started_at.elapsed();
        (elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.0)
    }

    pub fn is_complete(&self) -> bool {
        self.fraction() >= 1.0
    }

    /// The volume multiplier for the outgoing sink at the current time.
    pub fn outgoing_multiplier(&self) -> f32 {
        fade_multiplier(FadeDirection::Out, self.fraction())
    }

    /// The volume multiplier for the incoming sink at the current time.
    pub fn incoming_multiplier(&self) -> f32 {
        fade_multiplier(FadeDirection::In, self.fraction())
    }
}