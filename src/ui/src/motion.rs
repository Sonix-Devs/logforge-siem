//! Motion durations (120..=240 ms), ease-out / ease-in curves, and reduced-motion bypass.

/// Standard UI animation duration for page transitions and rail expand/collapse (180 ms).
pub const MOTION_STANDARD_MS: f32 = 180.0;
/// Fast micro-interaction duration (120 ms).
pub const MOTION_FAST_MS: f32 = 120.0;
/// Maximum allowed animation duration (240 ms).
pub const MOTION_MAX_MS: f32 = 240.0;
/// Stagger delay between navigation rail labels (25 ms).
pub const RAIL_LABEL_STAGGER_MS: f32 = 25.0;

/// Ease-out cubic curve (`1 - (1 - t)^3`) used for entering elements and sliding selection tiles.
pub fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    let inv = 1.0 - clamped;
    1.0 - inv * inv * inv
}

/// Ease-in cubic curve (`t^3`) used for leaving elements.
pub fn ease_in_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    clamped * clamped * clamped
}

/// Interpolated scalar value that switches instantaneously when `reduced_motion` is enabled.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub elapsed_ms: f32,
    pub duration_ms: f32,
    pub entering: bool,
}

impl Tween {
    pub fn new(from: f32, to: f32, duration_ms: f32, entering: bool) -> Self {
        Self {
            from,
            to,
            elapsed_ms: duration_ms,
            duration_ms: duration_ms.clamp(MOTION_FAST_MS, MOTION_MAX_MS),
            entering,
        }
    }

    pub fn retarget(&mut self, next_to: f32, reduced_motion: bool, entering: bool) {
        if (self.to - next_to).abs() < f32::EPSILON {
            return;
        }
        self.from = self.value(reduced_motion);
        self.to = next_to;
        self.entering = entering;
        self.elapsed_ms = if reduced_motion {
            self.duration_ms
        } else {
            0.0
        };
    }

    pub fn tick(&mut self, dt_ms: f32, reduced_motion: bool) {
        if reduced_motion {
            self.elapsed_ms = self.duration_ms;
        } else {
            self.elapsed_ms = (self.elapsed_ms + dt_ms.max(0.0)).min(self.duration_ms);
        }
    }

    pub fn is_animating(&self, reduced_motion: bool) -> bool {
        !reduced_motion && self.elapsed_ms < self.duration_ms
    }

    pub fn value(&self, reduced_motion: bool) -> f32 {
        if reduced_motion || self.duration_ms <= 0.0 || self.elapsed_ms >= self.duration_ms {
            return self.to;
        }
        let raw = (self.elapsed_ms / self.duration_ms).clamp(0.0, 1.0);
        let eased = if self.entering {
            ease_out_cubic(raw)
        } else {
            ease_in_cubic(raw)
        };
        self.from + (self.to - self.from) * eased
    }
}
