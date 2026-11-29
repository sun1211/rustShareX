//! What the mouse highlighter window (S-TOOL-25) shows and does: the toggle's wording follows the state, and the
//! overlay (S-TOOL-25a) is the latest drawing commands. Pure state over the highlighter service: no drawing here.
//!
//! Original: `MouseHighlighterWindow.UpdateToggle`. Ported from `$TS mouse-highlighter-windows.tsx`.

use crate::highlighter::HighlighterState;
use crate::host::ScreenToolsHost;
use sx_tools_data::mouse_highlighter::DrawCommand;

/// What the toggle button says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleKind {
    /// Not running: "Start highlighting".
    Start,
    /// Running by hand: "Stop highlighting".
    Stop,
    /// A recording holds it on and the user did not: "Keep highlighting after recording".
    Keep,
    /// A recording holds it on and the user did too: "Stop highlighting when recording stops".
    StopAfter,
}

/// The toggle's wording: a recording makes the button decide what happens when it ends.
pub fn toggle_kind(state: &HighlighterState) -> ToggleKind {
    // During a recording the button decides what happens afterwards
    if state.recording {
        return if state.manual {
            ToggleKind::StopAfter
        } else {
            ToggleKind::Keep
        };
    }
    // Outside a recording it starts or stops by hand
    if state.manual {
        ToggleKind::Stop
    } else {
        ToggleKind::Start
    }
}

impl ToggleKind {
    /// The i18n key of the label.
    pub fn key(self) -> &'static str {
        // One wording per kind
        match self {
            Self::Start => "mh-start",
            Self::Stop => "mh-stop",
            Self::Keep => "mh-keep",
            Self::StopAfter => "mh-stop-after",
        }
    }

    /// Start and Keep are the primary actions.
    pub fn primary(self) -> bool {
        matches!(self, Self::Start | Self::Keep)
    }
}

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlighterView {
    /// The toggle's wording.
    pub toggle: ToggleKind,
    /// Whether button presses cannot be seen.
    pub no_buttons: bool,
    /// Why the last start failed.
    pub error: Option<String>,
}

/// What the user did in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlighterAction {
    /// The Start / Stop button.
    Toggle,
}

/// The state of the window.
pub struct HighlighterWindowState {
    host: ScreenToolsHost,
}

impl HighlighterWindowState {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self { host }
    }

    /// Whether the window is open.
    pub fn is_open(&self) -> bool {
        self.host.hub().highlighter_window()
    }

    /// What to show; `None` until the highlighter state is known.
    pub fn view(&self) -> Option<HighlighterView> {
        let state = self.host.highlighter()?.state();
        Some(HighlighterView {
            toggle: toggle_kind(&state),
            no_buttons: !state.has_buttons,
            error: self.host.hub().highlighter_error(),
        })
    }

    /// The `on` the toggle asks for: it flips the manual state.
    pub fn toggle_target(&self) -> bool {
        self.host.highlighter().is_some_and(|h| !h.state().manual)
    }
}

/// The overlay: the latest frame and where the display sits.
pub struct OverlayState {
    host: ScreenToolsHost,
}

impl OverlayState {
    /// An overlay over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self { host }
    }

    /// Whether the highlighter runs (the overlay shows).
    pub fn is_active(&self) -> bool {
        self.host.highlighter().is_some_and(|h| h.state().active)
    }

    /// The commands to paint.
    pub fn commands(&self) -> Vec<DrawCommand> {
        self.host.hub().highlights()
    }

    /// The display's top-left and size in screen points.
    pub fn area(&self) -> (f32, f32, f32, f32) {
        self.host.hub().overlay_area()
    }
}

/// A CSS `rgba(r, g, b, a)` colour of a drawing command as four bytes; `None` when it is not that form.
pub fn css_to_rgba(css: &str) -> Option<[u8; 4]> {
    // Only the `rgba(...)` form is produced by the library
    let inner = css.trim().strip_prefix("rgba(")?.strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    // Red, green, blue and alpha
    let [r, g, b, a] = parts.as_slice() else {
        return None;
    };
    let byte = |s: &str| s.parse::<f64>().ok().map(|v| v.round().clamp(0.0, 255.0) as u8);
    let alpha = a
        .parse::<f64>()
        .ok()
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)?;
    Some([byte(r)?, byte(g)?, byte(b)?, alpha])
}
