//! The main window's remembered position and size (R-07).
//!
//! Original: `MainForm` restores `MainFormPosition` / `MainFormSize` when it opens and stores them when it moves or resizes,
//! as `RememberMainFormPosition` / `RememberMainFormSize` say. Ported from: `$TS apps/desktop/src/main/main-window.ts`
//! (`mainWindowOptions` and the `moved` / `resized` handler) over `restoredMainBounds` and `boundsToRemember`, which live in
//! `sx_menu_model`. This file reads the saved values before the window exists, drops a position that is on no display
//! (owner question Q4), and decides when a moved window has settled so that a drag stores once and not once per frame.

use serde_json::json;
use std::path::Path;
use std::time::{Duration, Instant};
use sx_menu_model::{Bounds, MainBounds, RememberedBounds, SavedBounds, restored_main_bounds};
use sx_platform::displays::DisplayInfo;
use sx_platform::fs::FileSystem;
use sx_sharex_json::Value;

/// How long the window must stay where it is before its rectangle is stored.
pub const SETTLE: Duration = Duration::from_millis(500);

/// The smallest the main window can be (flow 19: minimum width 760).
pub const MIN_SIZE: [f32; 2] = [760.0, 480.0];

/// Two numbers stored as an object: `X` and `Y` for a position, `Width` and `Height` for a size. The original writes capitals;
/// a hand-written file may use lower case.
fn pair(value: Option<&Value>, first: &str, second: &str) -> Option<(f64, f64)> {
    let object = value?.as_object()?;
    let number = |name: &str| {
        object
            .get(name)
            .or_else(|| object.get(&name.to_lowercase()))
            .and_then(Value::as_f64)
    };
    Some((number(first)?, number(second)?))
}

/// What a settings document holds about the main window. A missing or odd member counts as "not remembered".
pub fn saved_bounds(application: &Value) -> SavedBounds {
    let object = application.as_object();
    let member = |key: &str| object.and_then(|o| o.get(key));
    // A flag that is missing or not a boolean is off, like the schema's default
    let flag = |key: &str| member(key).and_then(Value::as_bool).unwrap_or(false);
    SavedBounds {
        remember_position: flag("RememberMainFormPosition"),
        position: pair(member("MainFormPosition"), "X", "Y"),
        remember_size: flag("RememberMainFormSize"),
        size: pair(member("MainFormSize"), "Width", "Height"),
    }
}

/// The saved bounds read from `ApplicationConfig.json` in `personal`. The window is built before the settings feature loads
/// the document, so start-up reads the file itself; a missing, unreadable or broken file means the defaults.
pub fn saved_bounds_of_file(fs: &dyn FileSystem, personal: &Path) -> SavedBounds {
    let path = personal.join(sx_feature_settings::store::APPLICATION_FILE);
    let text = fs
        .read(&path)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok());
    // Nothing readable: nothing remembered
    match text.and_then(|text| sx_sharex_json::read_json(&text).ok()) {
        Some(document) => saved_bounds(&document),
        None => SavedBounds {
            remember_position: false,
            position: None,
            remember_size: false,
            size: None,
        },
    }
}

/// Whether the point (egui points) lies on one of `displays`. The displays are in physical pixels, so each is divided by its
/// own scale factor first (a Retina panel of 2880 pixels is 1440 points wide). A list that is empty (the displays could not be
/// read) holds no point.
pub fn point_on_display(displays: &[DisplayInfo], x: f64, y: f64) -> bool {
    displays.iter().any(|display| {
        // A scale of zero would divide by zero; such a display counts as unscaled
        let scale = if display.scale_factor > 0.0 {
            display.scale_factor
        } else {
            1.0
        };
        let (left, top) = (display.bounds.x / scale, display.bounds.y / scale);
        let (width, height) = (display.bounds.width / scale, display.bounds.height / scale);
        x >= left && x < left + width && y >= top && y < top + height
    })
}

/// The rectangle the window starts with: the remembered one over the defaults (900 x 720, minimum width 760), except that a
/// remembered position on no display is dropped, so the window opens where the system places it (owner question Q4).
pub fn start_bounds(saved: &SavedBounds, on_display: &dyn Fn(f64, f64) -> bool) -> MainBounds {
    let mut bounds = restored_main_bounds(saved);
    let placed = bounds.x.zip(bounds.y);
    // A display that is gone leaves the saved position pointing at nothing
    if placed.is_some_and(|(x, y)| !on_display(x, y)) {
        bounds.x = None;
        bounds.y = None;
    }
    bounds
}

/// The `settings.set` edits for the bounds to remember: the member name and the value, in the original's `Point` and `Size`
/// spelling with whole pixels.
pub fn bounds_writes(remembered: &RememberedBounds) -> Vec<(&'static str, serde_json::Value)> {
    let mut writes = Vec::new();
    // Only the parts the user asked to remember are present
    if let Some((x, y)) = remembered.position {
        writes.push((
            "MainFormPosition",
            json!({ "X": x.round() as i64, "Y": y.round() as i64 }),
        ));
    }
    // The size is its own edit, next to the position
    if let Some((width, height)) = remembered.size {
        writes.push((
            "MainFormSize",
            json!({ "Width": width.round() as i64, "Height": height.round() as i64 }),
        ));
    }
    writes
}

/// What the watcher wants after looking at the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Watch {
    /// Nothing to do.
    Idle,
    /// The window moved lately: look again after this long.
    Wait(Duration),
    /// The window settled on a new rectangle: store it.
    Store(Bounds),
}

/// Watches the main window's rectangle and says when it has settled somewhere new. The first rectangle that holds still is the
/// baseline (where the window opened); only a later, different one is stored.
#[derive(Debug, Default)]
pub struct BoundsWatcher {
    // The rectangle seen last, and since when it has not changed
    seen: Option<(Bounds, Instant)>,
    // The rectangle that was stored last, or the baseline
    stored: Option<Bounds>,
}

impl BoundsWatcher {
    /// Looks at the window at `now`. `current` is its rectangle, or `None` while it is minimised, maximised, full screen or
    /// hidden: such a rectangle is not where the user put the window, so it is neither remembered nor allowed to count as a move.
    pub fn observe(&mut self, now: Instant, current: Option<Bounds>) -> Watch {
        // A window that has no usable rectangle forgets what it was waiting for
        let Some(current) = current else {
            self.seen = None;
            return Watch::Idle;
        };
        // A change restarts the quiet period
        let since = match self.seen {
            Some((bounds, since)) if bounds == current => since,
            _ => {
                self.seen = Some((current, now));
                now
            }
        };
        let quiet = now.saturating_duration_since(since);
        // Still moving: look again when the quiet period would be over
        if quiet < SETTLE {
            return Watch::Wait(SETTLE - quiet);
        }
        // The first rectangle that holds still is the starting point, not a move
        if self.stored.is_none() {
            self.stored = Some(current);
            return Watch::Idle;
        }
        // Settled where it already was stored
        if self.stored == Some(current) {
            return Watch::Idle;
        }
        self.stored = Some(current);
        Watch::Store(current)
    }
}
