//! The camera: which part of the recording a zoom shows, how it follows the cursor and how it glides from one zoom to the next.

use crate::replay::{Replay, Stepper};
use crate::spring::{Spring, SpringConfig};
use crate::track::{place_at, visible_at};
use crate::zoom::{Envelope, Profiles, eased};
use std::sync::Arc;
use sx_cursor_telemetry::Sample;
use sx_studio_model::{
    Clip, Crop, FocusSpace, ZoomFocus, ZoomMode, ZoomMotion, ZoomRegion, clip_at, timeline_to_source,
};

/// The cursor may come this near to an edge, as a share of the view, before the camera moves (`$RL` `cursorFollowCamera.ts:18-20`).
const EDGE: f64 = 0.25;
/// Slower than this, in canvas widths or scales a second, nothing blurs.
const STILL: f64 = 1e-4;
/// The profiles of all projects.
static PROFILES: Profiles = Profiles::new();

/// Where the recording is on the canvas, in shares of the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// The camera at a moment: the scene is enlarged by `scale` and then moved by `x` and `y`, in shares of the canvas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// 1 is the whole scene.
    pub scale: f64,
    /// Shift to the right.
    pub x: f64,
    /// Shift down.
    pub y: f64,
    /// Movement of what is in the middle of the picture, in canvas widths and heights a second.
    pub pan: (f64, f64),
    /// Growth a second.
    pub growth: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            scale: 1.0,
            x: 0.0,
            y: 0.0,
            pan: (0.0, 0.0),
            growth: 0.0,
        }
    }
}

/// A focus of the whole recording as a focus of its visible part.
#[must_use]
pub fn viewport_focus(focus: ZoomFocus, crop: &Crop) -> ZoomFocus {
    ZoomFocus {
        cx: (focus.cx - crop.x) / crop.width.max(f64::MIN_POSITIVE),
        cy: (focus.cy - crop.y) / crop.height.max(f64::MIN_POSITIVE),
    }
}

/// The nearest focus whose view of the size 1 / `scale` is inside the recording.
fn inside(focus: ZoomFocus, scale: f64) -> ZoomFocus {
    let half = 0.5 / scale.max(1.0);
    ZoomFocus {
        cx: focus.cx.clamp(half, 1.0 - half),
        cy: focus.cy.clamp(half, 1.0 - half),
    }
}

/// The focus of a camera that follows the cursor: it stays while the cursor is in the inner part of the view and otherwise puts the
/// cursor in the middle, each direction on its own.
#[must_use]
pub fn recentered(focus: ZoomFocus, cursor: ZoomFocus, scale: f64) -> ZoomFocus {
    // Half of the view without the edge zone: (1/2 - 1/4) of its size
    let reach = (0.5 - EDGE) / scale.max(1.0);
    let one = |focus: f64, cursor: f64| {
        // Far from the middle
        if (cursor - focus).abs() > reach {
            cursor
        } else {
            focus
        }
    };
    inside(
        ZoomFocus {
            cx: one(focus.cx, cursor.cx),
            cy: one(focus.cy, cursor.cy),
        },
        scale,
    )
}

/// One zoom as the camera needs it.
#[derive(Clone, Copy, Debug)]
struct Goal {
    /// The camera starts to move here.
    leaves: f64,
    /// The glide to this zoom is over.
    arrives: f64,
    scale: f64,
    focus: ZoomFocus,
    follows: bool,
}

/// State of the camera inside a chain of zooms.
#[derive(Clone, Copy, Debug)]
struct Pose {
    /// The zoom it goes to.
    index: usize,
    /// Scale and focus when it left the one before.
    from: (f64, ZoomFocus),
    /// The focus it goes to.
    focus: ZoomFocus,
    scale: Spring,
    x: Spring,
    y: Spring,
    strength: f64,
    camera: Camera,
    begun: bool,
}

/// Zooms that follow each other without leaving.
struct Chain {
    start: f64,
    end: f64,
    goals: Vec<Goal>,
    motion: Option<Replay<Pose>>,
}

/// What does not change along the way.
struct Rules {
    samples: Arc<[Sample]>,
    clips: Vec<Clip>,
    crop: Crop,
    motion: ZoomMotion,
    place: Place,
    envelope: Envelope,
    spring: Stepper,
}

/// The camera of a whole video.
pub struct CameraPath {
    rules: Rules,
    chains: Vec<Chain>,
}

impl Rules {
    /// The place of the cursor in the visible part of the recording; `None` when nobody sees it there.
    fn cursor(&self, time: f64) -> Option<ZoomFocus> {
        // The same moment of the recording as the picture
        let source = match clip_at(time as i64, &self.clips) {
            Some(clip) => clip.source_start() as f64 + (time - clip.start_ms as f64) * clip.safe_speed(),
            None => timeline_to_source(time as i64, &self.clips) as f64,
        };
        // Hidden by the system
        if !visible_at(&self.samples, source) {
            return None;
        }
        let (cx, cy) = place_at(&self.samples, source)?;
        let seen = viewport_focus(ZoomFocus { cx, cy }, &self.crop);
        // Movements outside of the crop do not steer the camera
        ((0.0..=1.0).contains(&seen.cx) && (0.0..=1.0).contains(&seen.cy)).then_some(seen)
    }

    /// Where the camera looks when it starts towards `goal`: the cursor can be somewhere else than at the time of the click.
    fn first_focus(&self, goal: &Goal, time: f64) -> ZoomFocus {
        let cursor = goal.follows.then(|| self.cursor(time)).flatten();
        cursor.map_or(goal.focus, |cursor| recentered(goal.focus, cursor, goal.scale))
    }

    /// Keeps a following view off the empty canvas beside a recording that does not fill it in one direction.
    fn off_the_bars(&self, focus: ZoomFocus, goal: &Goal) -> ZoomFocus {
        let (across, down) = (self.place.width, self.place.height);
        // Only for a picture with bars
        if !goal.follows || (across - down).abs() < 0.001 {
            return focus;
        }
        // The view is 1 / (share x scale) of the recording in that direction
        let half = (0.5 / (across.min(down) * goal.scale)).min(0.5);
        let limited = |value: f64| value.clamp(half, 1.0 - half);
        // The direction with the bars
        if across < down {
            ZoomFocus {
                cx: limited(focus.cx),
                ..focus
            }
        } else {
            ZoomFocus {
                cy: limited(focus.cy),
                ..focus
            }
        }
    }

    /// Moves the camera on to `time`.
    fn step(&self, chain: &Chain, pose: &mut Pose, time: f64, ms: f64) {
        let before = pose.strength;
        pose.strength = self.envelope.strength(chain.start, chain.end, time);
        let zooming_out = pose.strength < before;
        // On to the next zoom
        while let Some(next) = chain.goals.get(pose.index + 1).filter(|next| next.leaves <= time) {
            pose.from = (pose.scale.value, pose.focus);
            pose.focus = self.first_focus(next, time);
            pose.index += 1;
        }
        // The way out has no goal of its own
        let Some(goal) = chain.goals.get(pose.index) else {
            // The camera goes home
            return;
        };
        // On the way out the camera holds still
        if goal.follows
            && !zooming_out
            && let Some(cursor) = self.cursor(time)
        {
            pose.focus = recentered(pose.focus, cursor, goal.scale);
        }
        // How far the glide from the zoom before is; the first zoom has none
        let glide = if pose.index == 0 || time >= goal.arrives {
            1.0
        } else {
            let share = (time - goal.leaves) / (goal.arrives - goal.leaves);
            eased(self.motion.connected_zoom_easing, share)
        };
        let between = |from: f64, to: f64| from + (to - from) * glide;
        let aim = self.off_the_bars(pose.focus, goal);
        let scale = between(pose.from.0, goal.scale);
        let (x, y) = (between(pose.from.1.cx, aim.cx), between(pose.from.1.cy, aim.cy));
        // The first frame of a chain starts at its goal, the others are pulled to it
        if pose.begun {
            let step = self.spring.step(ms);
            pose.scale.follow(scale, &step);
            pose.x.follow(x, &step);
            pose.y.follow(y, &step);
        } else {
            (pose.scale, pose.x, pose.y) = (Spring::at(scale), Spring::at(x), Spring::at(y));
            pose.begun = true;
        }
        let old = pose.camera;
        pose.camera = self.camera(pose);
        self.blur(&old, &mut pose.camera, ms);
    }

    /// The camera for the state `pose`.
    fn camera(&self, pose: &Pose) -> Camera {
        let zoom = pose.scale.value;
        let focus = inside(
            ZoomFocus {
                cx: pose.x.value,
                cy: pose.y.value,
            },
            zoom,
        );
        // The point of the canvas that comes to its middle: middle - point x zoom, both by the strength
        let shift = |start: f64, size: f64, focus: f64| (0.5 - (start + focus * size) * zoom) * pose.strength;
        Camera {
            scale: 1.0 + (zoom - 1.0) * pose.strength,
            x: shift(self.place.x, self.place.width, focus.cx),
            y: shift(self.place.y, self.place.height, focus.cy),
            ..Camera::default()
        }
    }

    /// Sets the speeds the motion blur uses. They follow the real ones with a little delay.
    fn blur(&self, old: &Camera, new: &mut Camera, ms: f64) {
        let tuning = &self.motion.zoom_motion_blur_tuning;
        let seconds = (ms / 1000.0).max(f64::MIN_POSITIVE);
        let change = (new.scale - old.scale) / seconds;
        // The scene point in the middle of the picture is p = (1/2 - shift) / scale; it moves by shift' + p x scale'
        let speed = |now: f64, before: f64| (now - before) / seconds + (0.5 - now) / new.scale * change;
        let (across, down) = (speed(new.x, old.x), speed(new.y, old.y));
        let growth = change / new.scale;
        // Share of the way to the real speed: 1 - e^(-response x time)
        let share = |response: f64| 1.0 - (-response * seconds).exp();
        let (pan, zoom) = (
            share(tuning.pan_response_per_second),
            share(tuning.zoom_response_per_second),
        );
        // What is too slow to see does not count
        let near = |before: f64, goal: f64, share: f64| {
            let value = before + (goal - before) * share;
            // Too little to be seen
            if value.abs() < STILL { 0.0 } else { value }
        };
        new.pan = (near(old.pan.0, across, pan), near(old.pan.1, down, pan));
        new.growth = near(old.growth, growth, zoom);
    }
}

/// The zooms in chains: each next one starts within the longest gap after the one before.
fn chained(zooms: &[ZoomRegion], motion: &ZoomMotion, crop: &Crop) -> Vec<Chain> {
    let mut zooms: Vec<&ZoomRegion> = zooms.iter().filter(|zoom| zoom.end_ms > zoom.start_ms).collect();
    zooms.sort_by_key(|zoom| zoom.start_ms);
    let mut chains: Vec<Chain> = Vec::new();
    // From left to right
    for zoom in zooms {
        let (start, end, scale) = (zoom.start_ms as f64, zoom.end_ms as f64, zoom.scale());
        let manual = zoom.mode == Some(ZoomMode::Manual);
        // Old files have no unit: picked by hand is in the view, from the telemetry is in the recording
        let picked = match zoom.focus_space {
            Some(space) => space == FocusSpace::Viewport,
            None => manual,
        };
        // The user's place, or the cursor's
        let focus = if picked {
            zoom.focus
        } else {
            viewport_focus(zoom.focus, crop)
        };
        let mut goal = Goal {
            leaves: start,
            arrives: start,
            scale,
            focus: inside(focus, scale),
            follows: !manual,
        };
        let near =
            |chain: &&mut Chain| motion.connect_zooms && start - chain.end <= motion.connected_zoom_gap_ms;
        // The gap belongs to the glide
        if let Some(chain) = chains.last_mut().filter(near) {
            goal.leaves = chain.end;
            goal.arrives = start.min(chain.end + motion.connected_zoom_duration_ms);
            chain.goals.push(goal);
            chain.end = end;
        } else {
            chains.push(Chain {
                start,
                end,
                goals: vec![goal],
                motion: None,
            });
        }
    }
    chains
}

impl CameraPath {
    /// The camera for `zooms`; `place` is where the recording with the visible part `crop` is on the canvas.
    pub fn new(
        zooms: &[ZoomRegion],
        motion: &ZoomMotion,
        samples: Arc<[Sample]>,
        clips: &[Clip],
        crop: Crop,
        place: Place,
    ) -> Self {
        let rules = Rules {
            samples,
            clips: clips.to_vec(),
            crop,
            motion: motion.clone(),
            place,
            envelope: Envelope {
                enter: PROFILES.get(motion.zoom_in_easing, motion.zoom_in_duration_ms),
                leave: PROFILES.get(motion.zoom_out_easing, motion.zoom_out_duration_ms),
            },
            spring: Stepper::new(SpringConfig::camera()),
        };
        let mut chains = chained(zooms, motion, &crop);
        // Follow the camera through each chain
        for chain in &mut chains {
            // A chain always has a goal
            let Some(goal) = chain.goals.first() else {
                continue;
            };
            let focus = rules.first_focus(goal, chain.start);
            let first = Pose {
                index: 0,
                from: (goal.scale, focus),
                focus,
                scale: Spring::at(goal.scale),
                x: Spring::at(focus.cx),
                y: Spring::at(focus.cy),
                strength: 0.0,
                camera: Camera::default(),
                begun: false,
            };
            let motion = Replay::new(chain.start, chain.end, first, |pose, time, ms| {
                rules.step(chain, pose, time, ms);
            });
            chain.motion = Some(motion);
        }
        Self { rules, chains }
    }

    /// The camera at timeline time `time`.
    pub fn at(&self, time: f64) -> Camera {
        let chain = self
            .chains
            .iter()
            .find(|chain| chain.start < time && time < chain.end);
        chain
            .and_then(|chain| {
                let motion = chain.motion.as_ref()?;
                motion.at(time, |pose, time, ms| self.rules.step(chain, pose, time, ms))
            })
            .map_or_else(Camera::default, |pose| pose.camera)
    }
}
