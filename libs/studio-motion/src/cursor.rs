//! The drawn cursor: smoothed place, lean, bounce and opacity at a moment.

use crate::cursor_loop::way_back;
use crate::idle::IdleTimes;
use crate::replay::{Replay, Stepper};
use crate::spring::{Spring, SpringConfig};
use crate::track::{place_at, shape_at, visible_at};
use std::sync::Arc;
use sx_cursor_telemetry::{CursorShape, Press, Sample, presses};
use sx_studio_model::{Clip, CursorLook, Moment};

/// Most lean, in radians.
const MAX_LEAN: f64 = std::f64::consts::PI / 18.0;
/// Speed of the full lean, in pixels a second of a recording 1920 wide.
const LEAN_SPEED: f64 = 1400.0;
/// How much a vertical movement counts for the lean.
const LEAN_VERTICAL: f64 = 0.65;
/// Strength of the lean at a setting of 1.
const LEAN_SCALE: f64 = 3.0;
/// Width of the recording at which speeds are pixels.
const REFERENCE_WIDTH: f64 = 1920.0;
/// Shrinking of the cursor per unit of the bounce setting.
const BOUNCE_DEPTH: f64 = 0.08;
/// The cursor never gets smaller than this.
const MIN_BOUNCE: f64 = 0.72;
/// How many presses back are looked at; more buttons than these are not held at once.
const PRESSES_BACK: usize = 8;

/// The drawn cursor at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorPose {
    /// Horizontal place in the whole recording, 0 to 1.
    pub x: f64,
    /// Vertical place in the whole recording, 0 to 1.
    pub y: f64,
    /// Movement in recording widths a second.
    pub velocity: (f64, f64),
    /// Lean in radians, clockwise.
    pub lean: f64,
    /// Size during a click, 1 is the normal one.
    pub bounce: f64,
    /// 0 while the cursor is hidden during a pause.
    pub opacity: f64,
    /// The shape.
    pub shape: CursorShape,
}

/// The mouse press whose effect is on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    /// Horizontal place in the whole recording, 0 to 1.
    pub x: f64,
    /// Vertical place in the whole recording, 0 to 1.
    pub y: f64,
    /// Time since the button went down.
    pub age_ms: f64,
    /// Time since it went up; `None` while it is held.
    pub released_ms: Option<f64>,
}

/// State of the smoothing.
#[derive(Clone, Copy, Debug)]
struct Pose {
    x: Spring,
    y: Spring,
    lean: Spring,
}

/// Clips that follow each other in the recording as they do on the timeline; the cursor runs through them without a jump.
struct Run {
    /// On the timeline.
    timeline: (f64, f64),
    /// In the recording.
    source_start: f64,
    motion: Replay<Pose>,
}

/// The way of the drawn cursor through a video.
pub struct CursorPath {
    samples: Arc<[Sample]>,
    presses: Vec<Press>,
    idle: IdleTimes,
    look: CursorLook,
    /// Height of the recording for a width of 1.
    aspect: f64,
    /// The spring of the place.
    spring: Stepper,
    runs: Vec<Run>,
}

/// The joined parts of the clips: timeline start and end, recording start and end.
fn joined(clips: &[Clip], total_ms: f64) -> Vec<[f64; 4]> {
    let mut clips: Vec<&Clip> = clips.iter().collect();
    clips.sort_by_key(|clip| clip.start_ms);
    let mut runs: Vec<[f64; 4]> = Vec::new();
    // From left to right
    for clip in clips {
        let next = [
            clip.start_ms as f64,
            clip.end_ms as f64,
            clip.source_start() as f64,
            clip.source_end() as f64,
        ];
        // A split without a cut goes on; anything else begins anew
        match runs.last_mut() {
            Some(last) if last[1] == next[0] && last[3] == next[2] => {
                last[1] = next[1];
                last[3] = next[3];
            }
            _ => runs.push(next),
        }
    }
    // Without clips the timeline is the recording
    if runs.is_empty() {
        runs.push([0.0, total_ms, 0.0, total_ms]);
    }
    runs
}

/// How the springs move on: to where the cursor was at `time`.
fn step(pose: &mut Pose, time: f64, ms: f64, samples: &[Sample], spring: &Stepper, sway: f64, aspect: f64) {
    let step = spring.step(ms);
    // Nothing was recorded yet
    let Some((x, y)) = place_at(samples, time) else {
        // The pose stays
        return;
    };
    pose.x.follow(x, &step);
    pose.y.follow(y, &step);
    let goal = lean_of((pose.x.velocity, pose.y.velocity * aspect), sway);
    pose.lean.follow(goal, &step);
}

/// The lean of a cursor that moves with `velocity` in recording widths a second: to the side it goes to, stronger when faster.
fn lean_of(velocity: (f64, f64), sway: f64) -> f64 {
    let speed = velocity.0.hypot(velocity.1);
    // A cursor at rest stands straight
    if speed <= f64::EPSILON {
        return 0.0;
    }
    // Side = (dx + 0.65 dy) / distance, limited to -1..1
    let side = ((velocity.0 + velocity.1 * LEAN_VERTICAL) / speed).clamp(-1.0, 1.0);
    let share = (speed * REFERENCE_WIDTH / LEAN_SPEED).clamp(0.0, 1.0);
    (side * share * MAX_LEAN * sway * LEAN_SCALE).clamp(-MAX_LEAN, MAX_LEAN)
}

/// How far a bounce is, 0 or 1 at rest and 0.5 at its deepest. A press that lasts longer than the bounce stays at the deepest
/// point until the button goes up.
fn bounce_progress(click: &Click, press: &Press, duration: f64) -> f64 {
    let long = press.end_ms - press.down.time_ms > duration;
    // Held long: down, wait, and up again after the release
    match (long, click.released_ms) {
        (true, None) => (click.age_ms / duration).min(0.5),
        (true, Some(age)) => (0.5 - age / duration).max(0.0),
        (false, _) => (1.0 - click.age_ms / duration).max(0.0),
    }
}

impl CursorPath {
    /// The way of the cursor of `samples` over `clips`, for a recording of `source` pixels and `total_ms`.
    pub fn new(
        samples: Arc<[Sample]>,
        look: &CursorLook,
        source: (u32, u32),
        clips: &[Clip],
        total_ms: f64,
    ) -> Self {
        let aspect = f64::from(source.1) / f64::from(source.0.max(1));
        let spring = Stepper::new(SpringConfig::cursor(
            look.cursor_smoothing,
            (
                look.cursor_spring_stiffness_multiplier,
                look.cursor_spring_damping_multiplier,
                look.cursor_spring_mass_multiplier,
            ),
        ));
        // Every run starts with the cursor in its place
        let run = |[from, to, source_start, source_end]: [f64; 4]| {
            let (x, y) = place_at(&samples, source_start).unwrap_or_default();
            let first = Pose {
                x: Spring::at(x),
                y: Spring::at(y),
                lean: Spring::default(),
            };
            Run {
                timeline: (from, to),
                source_start,
                motion: Replay::new(source_start, source_end, first, |pose, time, ms| {
                    step(pose, time, ms, &samples, &spring, look.cursor_sway, aspect);
                }),
            }
        };
        let runs = joined(clips, total_ms).into_iter().map(run).collect();
        Self {
            presses: presses(&samples, total_ms),
            idle: IdleTimes::new(&samples, &look.cursor_idle_hide, aspect),
            look: look.clone(),
            aspect,
            spring,
            runs,
            samples,
        }
    }

    /// The run shown at `at`; at the very end it is the last one.
    fn run_at(&self, at: &Moment) -> Option<&Run> {
        self.runs
            .iter()
            .rev()
            .find(|run| run.timeline.0 <= at.timeline_ms)
            .or(self.runs.first())
    }

    /// The cursor at `at`; `None` when the system hid it or nothing was recorded.
    pub fn at(&self, at: &Moment) -> Option<CursorPose> {
        let pose = self.recorded(at)?;
        // Only a looping cursor goes back
        if !self.look.loop_cursor {
            return Some(pose);
        }
        let length = self.runs.last()?.timeline.1;
        let share = way_back(at.timeline_ms, length);
        // Nothing to lead back yet, or no first place to lead to
        let Some(home) = self.home().filter(|_| share > 0.0) else {
            return Some(pose);
        };
        // Written so that a share of 1 gives `to` exactly
        let between = |from: f64, to: f64| from * (1.0 - share) + to * share;
        Some(CursorPose {
            x: between(pose.x, home.x),
            y: between(pose.y, home.y),
            velocity: (between(pose.velocity.0, 0.0), between(pose.velocity.1, 0.0)),
            lean: between(pose.lean, home.lean),
            opacity: between(pose.opacity, home.opacity),
            // It has arrived
            shape: if share >= 1.0 { home.shape } else { pose.shape },
            ..pose
        })
    }

    /// The cursor of the first frame.
    fn home(&self) -> Option<CursorPose> {
        let first = self.runs.first()?;
        self.recorded(&Moment {
            output_ms: 0.0,
            timeline_ms: first.timeline.0,
            source_ms: first.source_start,
        })
    }

    /// The cursor at `at` as it was recorded, smoothed.
    fn recorded(&self, at: &Moment) -> Option<CursorPose> {
        let time = at.source_ms;
        // Nothing to draw
        if self.samples.is_empty() || !visible_at(&self.samples, time) {
            return None;
        }
        let sway = self.look.cursor_sway;
        let pose = self.run_at(at)?.motion.at(time, |pose, time, ms| {
            step(pose, time, ms, &self.samples, &self.spring, sway, self.aspect);
        })?;
        Some(CursorPose {
            x: pose.x.value,
            y: pose.y.value,
            velocity: (pose.x.velocity, pose.y.velocity * self.aspect),
            lean: pose.lean.value.clamp(-MAX_LEAN, MAX_LEAN),
            bounce: self.bounce(at),
            opacity: self.idle.opacity(time),
            shape: shape_at(&self.samples, time),
        })
    }

    /// The press that counts at `at`: the one still held, or else the last one of the run.
    fn press_at(&self, at: &Moment) -> Option<(Click, &Press)> {
        // The last press before this moment that belongs to this clip
        let time = at.source_ms;
        let from = self.run_at(at)?.source_start;
        let count = self.presses.partition_point(|press| press.down.time_ms <= time);
        let recent = self.presses.get(..count)?.iter().rev().take(PRESSES_BACK);
        let mut known = recent.filter(|press| press.down.time_ms >= from);
        let last = known.clone().next();
        let press = known.find(|press| press.end_ms > time).or(last)?;
        let released_ms = (press.end_ms <= time).then_some(time - press.end_ms);
        let click = Click {
            x: press.down.cx,
            y: press.down.cy,
            age_ms: time - press.down.time_ms,
            released_ms,
        };
        Some((click, press))
    }

    /// The press whose effect can be on the screen at `at`.
    pub fn click_at(&self, at: &Moment) -> Option<Click> {
        self.press_at(at).map(|(click, _)| click)
    }

    /// The size of the cursor during a click: 1 - sin(pi x progress) x depth.
    fn bounce(&self, at: &Moment) -> f64 {
        let progress = self.press_at(at).map_or(0.0, |(click, press)| {
            bounce_progress(&click, press, self.look.cursor_click_bounce_duration.max(1.0))
        });
        let depth = BOUNCE_DEPTH * self.look.cursor_click_bounce;
        (1.0 - (progress * std::f64::consts::PI).sin() * depth).max(MIN_BOUNCE)
    }
}
