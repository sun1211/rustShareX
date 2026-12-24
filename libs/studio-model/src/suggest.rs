//! Zooms suggested from the clicks of the recording (`Recordly-analysis.md` §6.1; the numbers are cited from `$RL`
//! `timeline/zoomSuggestionUtils.ts` and `cursorInteractionCandidates.ts`).
//!
//! Original: none (deviation X19, plan v8 U-14).

use crate::mapping::sorted;
use crate::placing::usual_length;
use crate::regions::Clip;
use crate::zoom::{ZoomFocus, ZoomMotion, ZoomRegion};
use sx_cursor_telemetry::{Interaction, Press, Sample, presses};

/// Presses with a longer pause between them get a zoom each.
const MERGE_GAP_MS: f64 = 2500.0;
/// Time before the first and after the last press of a zoom, and between two zooms.
const PAD_MS: f64 = 500.0;
/// What the pointer does this long after a press tells what was pressed.
const AFTER_MS: std::ops::RangeInclusive<f64> = 100.0..=2000.0;
/// The pointer rests when it moves less than this part of the picture.
const RESTING: f64 = 0.02;
/// A move of this part of the picture is meant.
const MEANT: f64 = 0.03;
/// A drag over a text takes at least this long.
const SELECTION_MS: f64 = 200.0;

/// How a search for zooms ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestStatus {
    /// There are suggestions.
    Ok,
    /// The recording has no telemetry.
    NoTelemetry,
    /// Nothing was clicked in the footage that is left.
    NoInteractions,
    /// Zooms are there already, wherever something was clicked.
    NoSlots,
}

/// A suggested zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Suggested {
    /// Start on the timeline.
    pub start_ms: i64,
    /// End on the timeline.
    pub end_ms: i64,
    /// The place in the recording.
    pub focus: ZoomFocus,
}

/// Something the user did, first in the time of the recording, then in that of the timeline.
#[derive(Clone, Copy)]
struct Action {
    start: f64,
    end: f64,
    focus: ZoomFocus,
    strength: u32,
    /// Marked with the hotkey; it has its own zoom.
    marked: bool,
}

/// A stretch that should be zoomed, inside the clip `lower..upper`.
struct Window {
    start: f64,
    end: f64,
    anchor: f64,
    focus: ZoomFocus,
    lower: f64,
    upper: f64,
}

/// How much a press says about what matters: selecting a text most, then a menu, a text field, and any other press.
fn strength_of(press: &Press, samples: &[Sample]) -> u32 {
    let down = &press.down;
    // A drag along a line, ended by the release of this button
    if let Some(up) = &press.up {
        let (dx, dy) = ((up.cx - down.cx).abs(), (up.cy - down.cy).abs());
        // Text was selected along a line
        if up.time_ms - down.time_ms >= SELECTION_MS && dx > MEANT && dx > dy * 1.8 {
            // Long enough to read it
            return 1300;
        }
    }
    let after: Vec<(f64, f64)> = samples
        .iter()
        .filter(|sample| matches!(sample.interaction, None | Some(Interaction::Move)))
        .filter(|sample| AFTER_MS.contains(&(sample.time_ms - down.time_ms)))
        .map(|sample| (sample.cx - down.cx, sample.cy - down.cy))
        .collect();
    let farthest = after.iter().map(|(x, y)| x.hypot(*y)).fold(0.0, f64::max);
    // The pointer stays: the user types or reads
    if after.len() < 3 || farthest < RESTING {
        return 1100;
    }
    let across: f64 = after.iter().map(|(x, _)| x.abs()).sum();
    let along: f64 = after.iter().map(|(_, y)| y.abs()).sum();
    let lower = after.last().map_or(0.0, |(_, y)| *y);
    // Down a menu, along a line, or anywhere
    if lower > MEANT && along > across * 1.5 {
        1200
    } else if across > MEANT && across > along * 1.8 {
        1300
    } else {
        900
    }
}

/// The presses and the marks of the recording.
fn actions_of(samples: &[Sample], end_ms: f64) -> Vec<Action> {
    let focus = |sample: &Sample| ZoomFocus {
        cx: sample.cx,
        cy: sample.cy,
    };
    let clicks = presses(samples, end_ms).into_iter().map(|press| Action {
        start: press.down.time_ms,
        end: press.end_ms,
        focus: focus(&press.down),
        strength: strength_of(&press, samples),
        marked: false,
    });
    let marks = samples
        .iter()
        .filter(|sample| sample.interaction == Some(Interaction::ManualZoom))
        .map(|sample| Action {
            start: sample.time_ms,
            end: sample.time_ms,
            focus: focus(sample),
            strength: 0,
            marked: true,
        });
    clicks.chain(marks).collect()
}

/// The actions in the footage of `clip`, in timeline time.
fn project(actions: &[Action], clip: &Clip) -> Vec<Action> {
    let (from, to) = (clip.source_start() as f64, clip.source_end() as f64);
    let timeline = |source: f64| clip.start_ms as f64 + (source.clamp(from, to) - from) / clip.safe_speed();
    actions
        .iter()
        // An action that was cut away must not move onto the cut; one that goes on into the footage stays
        .filter(|action| action.start < to && (action.start >= from || action.end > from))
        .map(|action| Action {
            start: timeline(action.start),
            end: timeline(action.end),
            ..*action
        })
        .collect()
}

/// The stretches of one clip: clicks close to each other share one around the strongest, a mark has its own or takes over the one it is
/// in.
fn windows_of(actions: &[Action], (lower, upper): (f64, f64)) -> Vec<Window> {
    let mut clusters: Vec<(Action, Action)> = Vec::new();
    // The first value is the stretch, the second the action it is about
    for click in actions.iter().filter(|action| !action.marked) {
        // Clicks that are close together share a zoom
        match clusters.last_mut() {
            Some((all, best)) if click.start - all.end <= MERGE_GAP_MS => {
                all.end = all.end.max(click.end);
                // The first of equals stays
                if click.strength > best.strength {
                    *best = *click;
                }
            }
            _ => clusters.push((*click, *click)),
        }
    }
    // The user said what matters
    for mark in actions.iter().filter(|action| action.marked) {
        let inside =
            |(all, _): &&mut (Action, Action)| (all.start - PAD_MS..=all.end + PAD_MS).contains(&mark.start);
        // Part of what was clicked, or something of its own
        if let Some((all, best)) = clusters.iter_mut().find(inside) {
            all.start = all.start.min(mark.start);
            all.end = all.end.max(mark.end);
            *best = *mark;
        } else {
            clusters.push((*mark, *mark));
        }
    }
    clusters
        .into_iter()
        .map(|(all, best)| Window {
            start: (all.start - PAD_MS).max(lower),
            end: (all.end + PAD_MS).min(upper),
            anchor: best.start,
            focus: best.focus,
            lower,
            upper,
        })
        .collect()
}

/// The zoom of a window: at least `usual` long with the anchor in its middle. Near an edge or another block it is moved; with too
/// little room it is the window alone.
fn fit(window: &Window, blocks: &[(f64, f64)], usual: f64) -> (f64, f64) {
    let half = (usual / 2.0)
        .max(window.anchor - window.start)
        .max(window.end - window.anchor);
    let centred = (window.anchor - half, window.anchor + half);
    let is_free = blocks
        .iter()
        .all(|(start, end)| centred.1 + PAD_MS <= *start || centred.0 - PAD_MS >= *end);
    // The usual case
    if centred.0 >= window.lower && centred.1 <= window.upper && is_free {
        return centred;
    }
    let before = blocks.iter().filter(|(_, end)| *end <= window.start);
    let after = blocks.iter().filter(|(start, _)| *start >= window.end);
    let lower = before.map(|(_, end)| end + PAD_MS).fold(window.lower, f64::max);
    let upper = after
        .map(|(start, _)| start - PAD_MS)
        .fold(window.upper, f64::min);
    let length = usual.max(window.end - window.start).min(upper - lower);
    let first = lower.max(window.end - length);
    let last = window.start.min(upper - length);
    // Not even the window fits with a pause around it
    if length < window.end - window.start || first > last {
        return (window.start, window.end);
    }
    let start = (window.anchor - length / 2.0).min(last).max(first);
    (start, start + length)
}

/// Suggests zooms on a timeline of `total_ms` for what was clicked, long enough for the ways of `motion`. `existing` zooms are
/// never touched.
pub fn suggest_zooms(
    samples: &[Sample],
    clips: &[Clip],
    existing: &[ZoomRegion],
    motion: &ZoomMotion,
    total_ms: i64,
) -> (SuggestStatus, Vec<Suggested>) {
    // A single position says nothing
    let is_action = |sample: &Sample| {
        sample
            .interaction
            .is_some_and(|what| what.is_press() || what == Interaction::ManualZoom)
    };
    // There is nothing to learn from one movement
    if samples.len() < 2 && !samples.iter().any(is_action) {
        // The window says so
        return (SuggestStatus::NoTelemetry, Vec::new());
    }
    let whole = [Clip {
        end_ms: total_ms,
        ..Clip::default()
    }];
    // Without clips the timeline is the recording
    let clips = if clips.is_empty() { &whole } else { clips };
    let ends = clips.iter().map(|clip| clip.source_end() as f64);
    let end_ms = ends
        .chain(samples.last().map(|last| last.time_ms))
        .fold(0.0, f64::max);
    let actions = actions_of(samples, end_ms);
    let mut windows: Vec<Window> = sorted(clips)
        .into_iter()
        .flat_map(|clip| {
            let bounds = (clip.start_ms as f64, clip.end_ms as f64);
            windows_of(&project(&actions, clip), bounds)
        })
        .collect();
    // Nothing was clicked, or all of it was cut away
    if windows.is_empty() {
        return (SuggestStatus::NoInteractions, Vec::new());
    }
    windows.sort_by(|one, other| one.start.total_cmp(&other.start));
    let mut taken: Vec<(f64, f64)> = existing
        .iter()
        .map(|zoom| (zoom.start_ms as f64, zoom.end_ms as f64))
        .collect();
    let overlaps = |one: (f64, f64), blocks: &[(f64, f64)]| {
        blocks.iter().any(|(start, end)| one.1 > *start && one.0 < *end)
    };
    windows.retain(|window| window.end > window.start && !overlaps((window.start, window.end), &taken));
    // A shorter one would leave before it has arrived, and the click would show no zoom (measured: 1.03 of 1.8). The reference has
    // the shorter ones; longer is the owner's choice of 2026-12-25 (row N-03).
    let usual = (usual_length(total_ms) as f64).max(motion.zoom_in_duration_ms + motion.zoom_out_duration_ms);
    let mut suggested = Vec::new();
    // Each window leaves room for the ones after it
    for (index, window) in windows.iter().enumerate() {
        let later = windows.iter().skip(index + 1).map(|next| (next.start, next.end));
        let blocks: Vec<(f64, f64)> = taken.iter().copied().chain(later).collect();
        let (start, end) = fit(window, &blocks, usual);
        // The zoom before it took the place
        if overlaps((start, end), &taken) {
            continue;
        }
        taken.push((start, end));
        suggested.push(Suggested {
            start_ms: start.round() as i64,
            end_ms: end.round() as i64,
            focus: window.focus,
        });
    }
    // Every place was taken
    if suggested.is_empty() {
        return (SuggestStatus::NoSlots, suggested);
    }
    (SuggestStatus::Ok, suggested)
}
