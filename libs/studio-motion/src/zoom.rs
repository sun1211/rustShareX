//! How a zoom comes and goes: curves, their finished profiles, and the strength of a zoom at a moment.

use crate::spring::{Spring, SpringConfig};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};
use sx_studio_model::Easing;

/// Samples of a profile a second (`$RL` `zoomTransition.ts:4`).
const SAMPLES_PER_SECOND: f64 = 240.0;
/// Time between two samples.
const SAMPLE_MS: f64 = 1000.0 / SAMPLES_PER_SECOND;
/// The curve ends here (`:5`).
const SETTLED: f64 = 0.999;
/// Longest time the spring gets after the curve (`:26`).
const LONGEST_TAIL_MS: f64 = 3000.0;
/// Most profiles that are kept (`:6`).
pub const MAX_PROFILES: usize = 32;

/// The height at `t` of the curve from (0, 0) to (1, 1) with the control points (x1, y1) and (x2, y2).
fn bezier([x1, y1, x2, y2]: [f64; 4], t: f64) -> f64 {
    // One coordinate at s: 3 a (1-s)^2 s + 3 b (1-s) s^2 + s^3
    let along = |a: f64, b: f64, s: f64| {
        let r = 1.0 - s;
        3.0 * a * r * r * s + 3.0 * b * r * s * s + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    // Halve the interval until the horizontal place is found
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        // The curve goes to the right only
        if along(x1, x2, middle) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    along(y1, y2, (low + high) / 2.0)
}

/// How far a movement is after the share `t` of its time.
pub fn eased(easing: Easing, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    // One curve per name of the project files
    match easing {
        Easing::Recordly => bezier([0.16, 1.0, 0.3, 1.0], t),
        // Slow at both ends: cubic
        Easing::Glide if t < 0.5 => 4.0 * t * t * t,
        Easing::Glide => 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0,
        // Slow at both ends, but less
        Easing::Smooth => t * t * (3.0 - 2.0 * t),
        // Fast at once
        Easing::Snappy => 1.0 - (1.0 - t).powi(3),
        Easing::Linear => t,
    }
}

/// A finished transition: the curve with the spring of the camera behind it. Read by time, so the frame rate does not matter.
#[derive(Debug, PartialEq)]
pub struct Profile {
    /// 0 to 1, one value per sample.
    samples: Vec<f64>,
}

impl Profile {
    /// The transition of `duration` milliseconds plus the time the spring needs to arrive.
    pub fn new(easing: Easing, duration: f64) -> Self {
        let step = SpringConfig::camera().step(SAMPLE_MS);
        let mut spring = Spring::default();
        let mut samples = vec![0.0];
        let most = ((duration + LONGEST_TAIL_MS) / SAMPLE_MS).ceil() as u32;
        // Until the curve is over and the spring has arrived
        for number in 1..=most {
            let time = f64::from(number) * SAMPLE_MS;
            spring.follow(eased(easing, time / duration.max(1.0)), &step);
            samples.push(spring.value);
            // Arrived
            if time >= duration && spring.value >= SETTLED {
                break;
            }
        }
        // The last value becomes exactly 1
        let last = samples.last().copied().unwrap_or(1.0).max(f64::MIN_POSITIVE);
        // Each value relative to the last
        for value in &mut samples {
            *value = (*value / last).clamp(0.0, 1.0);
        }
        Self { samples }
    }

    /// Length in milliseconds.
    pub fn duration_ms(&self) -> f64 {
        self.samples.len().saturating_sub(1) as f64 * SAMPLE_MS
    }

    /// How far the transition is `time` milliseconds after its start.
    pub fn at(&self, time: f64) -> f64 {
        let place = (time / SAMPLE_MS).max(0.0);
        let index = place as usize;
        // Between two samples, or over
        match (self.samples.get(index), self.samples.get(index + 1)) {
            (Some(before), Some(after)) => before + (after - before) * (place - index as f64),
            _ => 1.0,
        }
    }
}

/// A curve and the bits of its duration.
type ProfileKey = (Easing, u64);

/// The profiles used last.
pub struct Profiles {
    /// The oldest first.
    known: Mutex<VecDeque<(ProfileKey, Arc<Profile>)>>,
}

impl Default for Profiles {
    fn default() -> Self {
        Self::new()
    }
}

impl Profiles {
    /// None yet.
    pub const fn new() -> Self {
        Self {
            known: Mutex::new(VecDeque::new()),
        }
    }

    /// The profile of a transition, made when it is asked for the first time.
    pub fn get(&self, easing: Easing, duration: f64) -> Arc<Profile> {
        let key = (easing, duration.to_bits());
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        // Made before
        if let Some((_, profile)) = known.iter().find(|(other, _)| *other == key) {
            return Arc::clone(profile);
        }
        let profile = Arc::new(Profile::new(easing, duration));
        // The oldest one makes room
        if known.len() >= MAX_PROFILES {
            known.pop_front();
        }
        known.push_back((key, Arc::clone(&profile)));
        profile
    }

    /// How many profiles are kept.
    pub fn len(&self) -> usize {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Whether none is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The transitions of a project: in and out.
#[derive(Clone)]
pub struct Envelope {
    /// Into a zoom.
    pub enter: Arc<Profile>,
    /// Out of it.
    pub leave: Arc<Profile>,
}

impl Envelope {
    /// The strength at `time` of a zoom from `start` to `end`: 0 outside, 1 when it is complete. A zoom too short for both
    /// transitions turns around before it is complete.
    pub fn strength(&self, start: f64, end: f64, time: f64) -> f64 {
        // Outside of it
        if time <= start || time >= end {
            return 0.0;
        }
        let leaves_at = end - self.leave.duration_ms();
        // Before it leaves the second factor is 1
        let left = if time > leaves_at {
            self.leave.at(time - leaves_at)
        } else {
            0.0
        };
        self.enter.at(time - start) * (1.0 - left)
    }
}
