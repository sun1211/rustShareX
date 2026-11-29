//! What the ruler window (S-TOOL-24) shows and does: window points become picture pixels, each key becomes one input
//! of the ruler service and the answer is the view to draw. Pure state over the service: no drawing here.
//!
//! Original: `RulerOverlayControl`. Ported from `$TS packages/ui-dom/src/tools/ruler/ruler-window.tsx`.

use crate::ruler::{RulerFrame, RulerInput, RulerService};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_tools_data::ruler::{RulerAxis, RulerView};

/// The tolerance pill stays this long after the wheel stops (Original: `_statusTimer`).
pub const STATUS_MS: u64 = 1400;

/// What the user did on the ruler (points are window coordinates).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RulerAction {
    /// The pointer moved.
    Move(f32, f32),
    /// The left button went down.
    Down(f32, f32),
    /// The left button came up.
    Up(f32, f32),
    /// The middle button went down.
    Middle(f32, f32),
    /// The right button came up.
    RightUp(f32, f32),
    /// The wheel turned: +1 for up (more tolerance), -1 for down, then the pointer.
    Wheel(f32, f32, f32),
    /// An arrow key: (dx, dy) in picture pixels.
    Nudge(i32, i32),
    /// H, V or Space.
    Axis(AxisKey),
    /// Delete.
    Clear,
    /// Ctrl or Cmd + C.
    Copy,
    /// Esc.
    Escape,
}

/// The keys that set the axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisKey {
    /// H.
    Horizontal,
    /// V.
    Vertical,
    /// Space.
    Toggle,
}

/// What the window does after an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followup {
    /// Stay open.
    Stay,
    /// End the session and close the window.
    Close,
}

/// The state of the window.
pub struct RulerState {
    service: RulerService,
    frame: Option<RulerFrame>,
    view: Option<RulerView>,
    window: (f32, f32),
    pointer: Option<(f32, f32)>,
    pill_since: Option<Instant>,
}

impl RulerState {
    /// A closed window over `service`.
    pub fn new(service: RulerService) -> Self {
        Self {
            service,
            frame: None,
            view: None,
            window: (1.0, 1.0),
            pointer: None,
            pill_since: None,
        }
    }

    /// Whether a session is open (the window shows).
    pub fn is_active(&self) -> bool {
        self.service.active()
    }

    /// The frozen picture, once a session runs.
    pub fn frame(&self) -> Option<&RulerFrame> {
        self.frame.as_ref()
    }

    /// What to draw now.
    pub fn view(&self) -> Option<&RulerView> {
        self.view.as_ref()
    }

    /// The pointer in window points.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        self.pointer
    }

    /// Ends the session (the window closes).
    pub fn close(&self) {
        self.service.close();
    }

    /// Takes over a new session: its frozen picture replaces the old one and the view starts again.
    pub fn sync(&mut self, window: (f32, f32)) {
        self.window = window;
        // No session: the window holds nothing
        if !self.service.active() {
            self.frame = None;
            self.view = None;
            // Nothing else to sync without a session
            return;
        }
        // No frame yet means nothing to show
        let Some(next) = self.service.frame() else {
            return;
        };
        let same = self
            .frame
            .as_ref()
            .is_some_and(|f| Arc::ptr_eq(&f.rgba, &next.rgba));
        // The same freeze keeps its view
        if same {
            return;
        }
        self.frame = Some(next);
        self.view = self.service.view();
        self.pointer = None;
        self.pill_since = None;
    }

    /// Picture pixels per point: the frame is the whole display, the window covers it.
    pub fn scale(&self) -> f32 {
        self.frame
            .as_ref()
            .map_or(1.0, |f| f.width as f32 / self.window.0.max(1.0))
    }

    /// The picture pixel under a window point.
    fn to_picture(&self, x: f32, y: f32) -> (i32, i32) {
        let scale = self.scale();
        ((x * scale).floor() as i32, (y * scale).floor() as i32)
    }

    /// Sends one input and keeps the view of the answer; true when a right click removed something.
    fn send(&mut self, input: RulerInput) -> bool {
        // The service may have ended the session
        let Some(reply) = self.service.input(input) else {
            return false;
        };
        self.view = Some(reply.view);
        reply.removed
    }

    /// The tolerance pill's text while it shows.
    pub fn pill(&self, now: Instant, text: impl FnOnce(i32) -> String) -> Option<String> {
        let since = self.pill_since?;
        // The pill hides again after the last notch
        if now.duration_since(since) >= Duration::from_millis(STATUS_MS) {
            return None;
        }
        self.view.as_ref().map(|v| text(v.tolerance))
    }

    /// Whether the pill is still due to show (the window repaints until it is gone).
    pub fn pill_pending(&self, now: Instant) -> bool {
        self.pill_since
            .is_some_and(|s| now.duration_since(s) < Duration::from_millis(STATUS_MS))
    }

    /// Applies one action.
    pub fn apply(&mut self, action: RulerAction, now: Instant) -> Followup {
        // Each action maps to one input; Esc and an empty right click close
        match action {
            RulerAction::Move(x, y) => {
                self.pointer = Some((x, y));
                let (px, py) = self.to_picture(x, y);
                self.send(RulerInput::Move(px, py));
            }
            RulerAction::Down(x, y) => {
                let (px, py) = self.to_picture(x, y);
                self.send(RulerInput::Down(px, py));
            }
            RulerAction::Up(x, y) => {
                let (px, py) = self.to_picture(x, y);
                self.send(RulerInput::Up(px, py));
            }
            RulerAction::Middle(x, y) => {
                let (px, py) = self.to_picture(x, y);
                self.send(RulerInput::Middle(px, py));
            }
            RulerAction::RightUp(x, y) => {
                let (px, py) = self.to_picture(x, y);
                // Nothing under the cursor: the right click closes the window
                if !self.send(RulerInput::Remove(px, py)) {
                    return Followup::Close;
                }
            }
            RulerAction::Wheel(d, x, y) => {
                self.pointer = Some((x, y));
                let (px, py) = self.to_picture(x, y);
                self.send(RulerInput::Wheel(f64::from(d), px, py));
                self.pill_since = Some(now);
            }
            RulerAction::Nudge(dx, dy) => {
                self.send(RulerInput::Nudge(dx, dy));
            }
            RulerAction::Axis(key) => {
                // H and V set the axis, Space flips it
                self.send(match key {
                    AxisKey::Horizontal => RulerInput::Axis(RulerAxis::Horizontal),
                    AxisKey::Vertical => RulerInput::Axis(RulerAxis::Vertical),
                    AxisKey::Toggle => RulerInput::ToggleAxis,
                });
            }
            RulerAction::Clear => {
                self.send(RulerInput::Clear);
            }
            RulerAction::Copy => {
                self.send(RulerInput::Copy);
            }
            // Escape ends the session
            RulerAction::Escape => return Followup::Close,
        }
        Followup::Stay
    }
}
