//! The mouse highlighter service: while active, the mouse is polled about 60 times a second; button presses and releases
//! (found by comparing polls) start and end highlights, which become drawing commands for the overlay windows.
//!
//! Original: `MouseHighlighterService`, `MouseHighlighterManager`. Ported from
//! `$TS packages/core/src/services/mouse-highlighter-service.ts`. The clock is passed to [`MouseHighlighterService::tick`]
//! so tests drive time by hand; the host owns the timer.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_tools_data::mouse_highlighter::{
    DrawCommand, HIGHLIGHT_BUTTONS, HighlightButton, HighlightMode, HighlighterOptions, MouseHighlight,
    ResolvedHighlighterOptions, highlight_commands, resolve_highlighter_options,
};

/// Original: 60 frames a second, in milliseconds.
pub const HIGHLIGHT_FRAME_MS: f64 = 1000.0 / 60.0;
/// Original: bounded retained effects under very high click rates.
const MAX_HIGHLIGHTS: usize = 64;

/// One poll of the mouse: the position in screen pixels and the pressed buttons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseSample {
    /// Screen x.
    pub x: f64,
    /// Screen y.
    pub y: f64,
    /// Pressed buttons: left, right, middle.
    pub buttons: [bool; 3],
}

/// What the service needs from the outside.
pub trait HighlighterEnv: Send + Sync {
    /// The stored options.
    fn options(&self) -> HighlighterOptions;
    /// The mouse now; `None` when it cannot be read this frame.
    fn read_mouse(&self) -> Option<MouseSample>;
    /// Whether button state is available (without it only the "always" circle can follow the cursor).
    fn has_buttons(&self) -> bool;
    /// Starts the repeating poll; the reason when the OS refuses.
    fn start_poll(&self) -> Result<(), String>;
    /// Stops the poll.
    fn stop_poll(&self);
    /// Shows these commands on the overlay windows; an empty list hides them.
    fn render(&self, commands: &[DrawCommand]);
    /// Tells the user a start failed.
    fn on_error(&self, message: &str);
    /// The state changed.
    fn on_change(&self);
}

/// What the window shows of the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlighterState {
    /// On while either the user or a recording wants it.
    pub active: bool,
    /// Turned on by the user.
    pub manual: bool,
    /// Held on by a running recording.
    pub recording: bool,
    /// Whether buttons can be seen.
    pub has_buttons: bool,
}

struct Inner {
    running: bool,
    options: ResolvedHighlighterOptions,
    highlights: Vec<MouseHighlight>,
    held: [Option<usize>; 3],
    down: [bool; 3],
    cursor: (f64, f64),
    manual: bool,
    leases: HashSet<u64>,
    next_lease: u64,
}

/// The index of a button in the per-button arrays.
fn slot(button: HighlightButton) -> usize {
    // One slot per button, in `HIGHLIGHT_BUTTONS` order
    match button {
        HighlightButton::Primary => 0,
        HighlightButton::Secondary => 1,
        HighlightButton::Middle => 2,
    }
}

/// The service; clones share one state.
#[derive(Clone)]
pub struct MouseHighlighterService {
    env: Arc<dyn HighlighterEnv>,
    inner: Arc<Mutex<Inner>>,
}

impl MouseHighlighterService {
    /// A service over the outside; it starts off.
    pub fn new(env: Arc<dyn HighlighterEnv>) -> Self {
        let options = resolve_highlighter_options(&env.options());
        let inner = Inner {
            running: false,
            options,
            highlights: Vec::new(),
            held: [None; 3],
            down: [false; 3],
            cursor: (0.0, 0.0),
            manual: false,
            leases: HashSet::new(),
            next_lease: 0,
        };
        Self {
            env,
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    /// Locks, treating a poisoned lock as still usable (the data is plain state).
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the window shows.
    pub fn state(&self) -> HighlighterState {
        let inner = self.lock();
        HighlighterState {
            active: inner.running,
            manual: inner.manual,
            recording: !inner.leases.is_empty(),
            has_buttons: self.env.has_buttons(),
        }
    }

    /// Original: `SetManualActive`. Returns the reason when starting failed.
    pub fn set_active(&self, on: bool) -> Option<String> {
        let (before, recording) = {
            let mut inner = self.lock();
            let before = inner.manual;
            inner.manual = on;
            (before, !inner.leases.is_empty())
        };
        let failed = self.sync();
        // A start that failed leaves the manual state as it was
        if failed.is_some() {
            self.lock().manual = before;
            return failed;
        }
        let running = self.lock().running;
        // The labels change with the manual state even when the poll was already running for a recording
        if before != on && running && recording {
            self.env.on_change();
        }
        None
    }

    /// A recording that highlights the mouse holds it on until [`Self::end_recording`] (Original: `BeginRecordingAsync`).
    pub fn begin_recording(&self) -> u64 {
        // Hand out a fresh lease id under the lock
        let id = {
            let mut inner = self.lock();
            inner.next_lease += 1;
            let id = inner.next_lease;
            inner.leases.insert(id);
            id
        };
        // The new hold may turn the highlighting on
        self.sync();
        id
    }

    /// Ends a recording's hold; ending twice must not end another recording's hold.
    pub fn end_recording(&self, lease: u64) {
        // An unknown or already ended lease changes nothing
        if !self.lock().leases.remove(&lease) {
            return;
        }
        // Without a manual hold the highlighting stops with the recording
        self.sync();
        let (running, none_left) = {
            let inner = self.lock();
            (inner.running, inner.leases.is_empty())
        };
        // The labels go back to the manual wording when it keeps running
        if running && none_left {
            self.env.on_change();
        }
    }

    /// The settings changed: options are re-read; running highlights are dropped only when the options themselves changed.
    pub fn refresh(&self) {
        let next = resolve_highlighter_options(&self.env.options());
        let mut inner = self.lock();
        // Every settings change calls this, so equal options must keep a click that is fading out
        if next == inner.options {
            return;
        }
        inner.options = next;
        Self::reset(&mut inner);
    }

    /// Original: `ActivateOnStartup`: only `AutoActivate` turns it on.
    pub fn activate_on_startup(&self) {
        // Otherwise it stays off until toggled
        if self.env.options().auto_activate {
            self.set_active(true);
        }
    }

    /// Forgets every highlight and held button.
    fn reset(inner: &mut Inner) {
        inner.highlights.clear();
        inner.held = [None; 3];
        inner.down = [false; 3];
    }

    /// Runs the poll while the user or a recording wants it; the failure reason when starting failed.
    fn sync(&self) -> Option<String> {
        let (wanted, running) = {
            let inner = self.lock();
            (inner.manual || !inner.leases.is_empty(), inner.running)
        };
        // Already in the wanted state
        if wanted == running {
            return None;
        }
        // Turning on starts the poll, turning off stops it
        if wanted {
            let options = resolve_highlighter_options(&self.env.options());
            {
                let mut inner = self.lock();
                inner.options = options;
                Self::reset(&mut inner);
            }
            // Starting can fail (the OS may refuse mouse access); the user is told and the state stays off
            if let Err(message) = self.env.start_poll() {
                self.env.on_error(&message);
                return Some(message);
            }
            self.lock().running = true;
        } else {
            self.env.stop_poll();
            {
                let mut inner = self.lock();
                inner.running = false;
                Self::reset(&mut inner);
            }
            self.env.render(&[]);
        }
        self.env.on_change();
        None
    }

    /// A press starts a highlight.
    fn press(inner: &mut Inner, button: HighlightButton, at: (f64, f64), time: f64) {
        // Disabled buttons are not highlighted
        if !inner.options.enabled.get(button) {
            return;
        }
        // A second press of the same button ends the earlier highlight
        if let Some(previous) = inner.held[slot(button)] {
            inner.highlights[previous].released = Some(time);
        }
        inner.highlights.push(MouseHighlight {
            button,
            x: at.0,
            y: at.1,
            started: time,
            released: None,
            crosshairs: false,
        });
        inner.held[slot(button)] = Some(inner.highlights.len() - 1);
    }

    /// A release ends a highlight.
    fn release(inner: &mut Inner, button: HighlightButton, at: (f64, f64), time: f64) {
        // A release of a button that was not highlighted does nothing
        let Some(index) = inner.held[slot(button)].take() else {
            return;
        };
        inner.highlights[index].released = Some(time);
        // Ripple mode can add a crosshair effect at the release point
        if inner.options.mode == HighlightMode::Ripple && inner.options.crosshairs.get(button) {
            inner.highlights.push(MouseHighlight {
                button,
                x: at.0,
                y: at.1,
                started: time,
                released: Some(time),
                crosshairs: true,
            });
        }
    }

    /// Applies one mouse sample: changed buttons start or end highlights, held ones follow the cursor.
    fn apply_sample(inner: &mut Inner, sample: MouseSample, time: f64) {
        inner.cursor = (sample.x, sample.y);
        // 1. Buttons that changed since the last poll start or end a highlight
        for button in HIGHLIGHT_BUTTONS {
            let (now, before) = (sample.buttons[slot(button)], inner.down[slot(button)]);
            // Down now but not before: a press; up now but down before: a release
            if now && !before {
                Self::press(inner, button, (sample.x, sample.y), time);
            } else if !now && before {
                Self::release(inner, button, (sample.x, sample.y), time);
            }
        }
        inner.down = sample.buttons;
        // 2. Held highlights follow the cursor (always in Circle mode, optionally in Ripple mode)
        if inner.options.mode != HighlightMode::Ripple || inner.options.follow_cursor_while_held {
            // Every held button moves its highlight to the sample
            for held in inner.held.into_iter().flatten() {
                inner.highlights[held].x = sample.x;
                inner.highlights[held].y = sample.y;
            }
        }
    }

    /// Drops finished highlights and keeps the held indexes pointing at the same highlights.
    fn prune(inner: &mut Inner, time: f64) {
        // Ripple fades by its duration, Circle by delay plus fade
        let lifetime = if inner.options.mode == HighlightMode::Ripple {
            inner.options.ripple_duration
        } else {
            inner.options.fade_delay + inner.options.fade_duration
        };
        // The held highlights are tracked by identity across the removals below
        let mut held: Vec<Option<MouseHighlight>> = inner
            .held
            .iter()
            .map(|h| h.map(|i| inner.highlights[i].clone()))
            .collect();
        // 3. Finished highlights go away: Ripple after its duration, Circle after delay plus fade
        inner
            .highlights
            .retain(|h| h.released.is_none_or(|released| time - released < lifetime));
        // 4. Bound the retained effects: drop the oldest released ones first
        while inner.highlights.len() > MAX_HIGHLIGHTS {
            // Find the oldest released highlight to drop
            let Some(index) = inner.highlights.iter().position(|h| h.released.is_some()) else {
                // Only held highlights are left: keep them
                break;
            };
            inner.highlights.remove(index);
        }
        // Held highlights are never released, so each is found again by being the unreleased one of its button
        for (n, entry) in held.iter_mut().enumerate() {
            inner.held[n] = entry.as_ref().and_then(|h| {
                inner
                    .highlights
                    .iter()
                    .rposition(|x| x.button == h.button && x.released.is_none() && !x.crosshairs)
            });
        }
    }

    /// One poll at `time` (ms on a monotonic clock); the host's timer calls it.
    pub fn tick(&self, time: f64) {
        let sample = self.env.read_mouse();
        let commands = {
            let mut inner = self.lock();
            // The platform may fail to read the mouse for a frame
            if let Some(sample) = sample {
                Self::apply_sample(&mut inner, sample, time);
            }
            Self::prune(&mut inner, time);
            highlight_commands(&inner.options, inner.cursor, &inner.highlights, time)
        };
        self.env.render(&commands);
    }
}
