//! A damped spring that follows a goal, solved exactly for each step.

/// Limits of a tuning multiplier.
const TUNING: (f64, f64) = (0.25, 3.0);
/// Makes every cursor spring a little stiffer.
const STIFFNESS_BOOST: f64 = 1.12;
/// Smoothing up to here changes the spring faster than above it.
const LIGHT_SMOOTHING: f64 = 0.5;
/// Most smoothing.
const MAX_SMOOTHING: f64 = 2.0;

/// The physical values of a spring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    /// Pull towards the goal.
    pub stiffness: f64,
    /// Brake.
    pub damping: f64,
    /// Inertia.
    pub mass: f64,
    /// Nearer than this and slower than `rest_speed` the spring has arrived.
    pub rest_delta: f64,
    /// See `rest_delta`.
    pub rest_speed: f64,
}

/// Place and speed of a spring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    /// Where it is.
    pub value: f64,
    /// Change per second.
    pub velocity: f64,
}

/// What one step of a fixed length does: the new distance and speed are linear in the old ones.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    /// distance = a x distance + b x speed
    distance: (f64, f64),
    /// speed = c x distance + d x speed
    speed: (f64, f64),
    /// The spring does not swing past a goal that stands still.
    stiff: bool,
    rest: (f64, f64),
}

impl SpringConfig {
    /// The spring of the cursor for the smoothing slider (0 to 2) and the multipliers of stiffness, damping and mass.
    pub fn cursor(smoothing: f64, tuning: (f64, f64, f64)) -> Self {
        // Without smoothing a stiff spring only takes the edges off
        let plain = if smoothing <= 0.0 {
            Self {
                stiffness: 1000.0,
                damping: 100.0,
                mass: 1.0,
                rest_delta: 0.0001,
                rest_speed: 0.001,
            }
        // The light part of the slider: n runs from 0 to 1 over it
        } else if smoothing <= LIGHT_SMOOTHING {
            let n = smoothing / LIGHT_SMOOTHING;
            Self {
                stiffness: (760.0 - 420.0 * n) * STIFFNESS_BOOST,
                damping: 34.0 + 24.0 * n,
                mass: 0.85 + 0.55 * n,
                rest_delta: 0.0002,
                rest_speed: 0.01,
            }
        // The heavy part of the slider
        } else {
            let n = (smoothing.min(MAX_SMOOTHING) - LIGHT_SMOOTHING) / (MAX_SMOOTHING - LIGHT_SMOOTHING);
            Self {
                stiffness: (340.0 - 180.0 * n) * STIFFNESS_BOOST,
                damping: 58.0 + 22.0 * n,
                mass: 1.35 + 0.45 * n,
                rest_delta: 0.0002,
                rest_speed: 0.01,
            }
        };
        let limited = |value: f64| value.clamp(TUNING.0, TUNING.1);
        Self {
            stiffness: plain.stiffness * limited(tuning.0),
            damping: plain.damping * limited(tuning.1),
            mass: plain.mass * limited(tuning.2),
            ..plain
        }
    }

    /// The spring of the camera (`$RL` `getZoomSpringConfig` at its smoothness of 0.5).
    pub fn camera() -> Self {
        Self {
            stiffness: 100.0,
            damping: 21.0,
            mass: 1.0,
            rest_delta: 0.0005,
            rest_speed: 0.015,
        }
    }

    /// The effect of a step of `ms`, from the closed solution of  m x'' + c x' + k x = 0  with x the distance to the goal.
    pub(crate) fn step(&self, ms: f64) -> Step {
        let t = ms / 1000.0;
        // Own frequency w = sqrt(k / m) and damping ratio z = c / (2 sqrt(k m))
        let w = (self.stiffness / self.mass).sqrt();
        let z = self.damping / (2.0 * (self.stiffness * self.mass).sqrt());
        let decay = z * w;
        let fade = (-decay * t).exp();
        // C and S are cosine and sine for a swinging spring, their hyperbolic forms for a slow one, and 1 and t in between
        let (c, s) = if z < 1.0 - 1e-6 {
            let own = w * (1.0 - z * z).sqrt();
            ((own * t).cos(), (own * t).sin() / own)
        } else if z > 1.0 + 1e-6 {
            let own = w * (z * z - 1.0).sqrt();
            ((own * t).cosh(), (own * t).sinh() / own)
        } else {
            (1.0, t)
        };
        // x(t) = e^(-zwt) (x0 C + (v0 + zw x0) S),  v(t) = e^(-zwt) (v0 C - (zw v0 + w^2 x0) S)
        Step {
            distance: (fade * (c + decay * s), fade * s),
            speed: (-fade * w * w * s, fade * (c - decay * s)),
            stiff: z >= 1.0,
            rest: (self.rest_delta, self.rest_speed),
        }
    }
}

impl Spring {
    /// A spring that rests at `value`.
    pub fn at(value: f64) -> Self {
        Self { value, velocity: 0.0 }
    }

    /// Goes on for `ms` towards `goal`.
    pub fn advance(&mut self, goal: f64, ms: f64, config: &SpringConfig) {
        self.follow(goal, &config.step(ms));
    }

    /// Goes on for one step towards `goal`.
    pub(crate) fn follow(&mut self, goal: f64, step: &Step) {
        let before = self.value - goal;
        let after = step.distance.0 * before + step.distance.1 * self.velocity;
        let speed = step.speed.0 * before + step.speed.1 * self.velocity;
        // A stiff spring must not run past its goal, which it can when the goal has moved towards it
        let passed = step.stiff && before * after < 0.0;
        // So near and slow that it counts as there
        let arrived = after.abs() <= step.rest.0 && speed.abs() <= step.rest.1;
        // Close enough counts as there, and so does the far side
        *self = if passed || arrived {
            Self::at(goal)
        } else {
            Self {
                value: goal + after,
                velocity: speed,
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// U-U21-1: two seconds of 60 frames bring the spring to its goal. The heaviest smoothing (2.0) is slower by its
    /// cited values: it is 0.9 % short after two seconds. Covers: [F-RL-LK-05]
    #[test]
    fn a_spring_settles_at_its_goal() {
        // No, light, the default and strong smoothing
        for smoothing in [0.0, 0.3, 0.67, 1.0] {
            let config = SpringConfig::cursor(smoothing, (1.0, 1.0, 1.0));
            let mut spring = Spring::default();
            // Two seconds
            for _ in 0..120 {
                spring.advance(1.0, 1000.0 / 60.0, &config);
            }
            assert!(
                (spring.value - 1.0).abs() < 0.001,
                "{smoothing}: {}",
                spring.value
            );
        }
    }

    /// The solution is exact: one long step ends where many short ones do. Covers: [F-RL-LK-05]
    #[test]
    fn the_length_of_the_steps_does_not_matter() {
        // A swinging spring, whose steps are never cut at the goal
        let config = SpringConfig {
            rest_delta: 0.0,
            rest_speed: 0.0,
            ..SpringConfig::cursor(0.67, (3.0, 0.25, 1.0))
        };
        let run = |steps: u32| {
            let mut spring = Spring::default();
            // The same time in more or fewer steps
            for _ in 0..steps {
                spring.advance(1.0, 200.0 / f64::from(steps), &config);
            }
            spring
        };
        let (one, many) = (run(1), run(50));
        assert!((one.value - many.value).abs() < 1e-9, "{one:?} {many:?}");
        assert!((one.velocity - many.velocity).abs() < 1e-9);
    }
}
