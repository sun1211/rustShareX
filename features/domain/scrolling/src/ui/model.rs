//! What the scrolling capture window shows, computed from the hub's snapshot. Original: the window's state logic.
//! Ported from: `$TS packages/ui-dom/src/capture/scrolling/scrolling-capture-window.tsx`.

use crate::hub::ScrollSnapshot;
use sx_stitching::{ScrollMethod, ScrollingMessage, ScrollingState};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{ButtonVariant, StatusKind};

/// What leads the status text: the spinner of a capture that works, or a glyph in its tone (`None`: the neutral one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusLead {
    /// A capture in progress.
    Spinner,
    /// A status glyph and its tone.
    Glyph(Icon, Option<StatusKind>),
}

/// The tool bar and status bar of one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowView {
    /// Capture while ready, Stop otherwise.
    pub capture_key: &'static str,
    /// The glyph of that button: the scan frame while ready, a square while working.
    pub capture_icon: Icon,
    /// The look of that button: primary while ready, danger while working.
    pub capture_variant: ButtonVariant,
    /// Stopping cannot be stopped again.
    pub capture_enabled: bool,
    /// Upload and Copy need a finished capture.
    pub result_enabled: bool,
    /// Options open only while idle.
    pub options_enabled: bool,
    /// The status text key.
    pub status_key: &'static str,
    /// A capture in progress shows a spinner instead of a tone.
    pub busy: bool,
    /// The spinner or the glyph before the status text.
    pub lead: StatusLead,
    /// The line under the empty state's title: "Capturing..." while the capture works, none at rest.
    pub empty_hint: Option<&'static str>,
    /// The size of a finished capture, shown as `w × h`.
    pub size: Option<String>,
    /// A picture exists.
    pub has_preview: bool,
}

/// The status text of one message (one text per status of the original).
pub fn status_key(message: ScrollingMessage) -> &'static str {
    // One key per message
    match message {
        ScrollingMessage::Capturing => "scrolling-status-capturing",
        ScrollingMessage::Stopping => "scrolling-status-stopping",
        ScrollingMessage::Cancelled => "scrolling-status-cancelled",
        ScrollingMessage::Successful => "scrolling-status-successful",
        ScrollingMessage::Partial => "scrolling-status-partial",
        ScrollingMessage::Failed => "scrolling-status-failed",
        ScrollingMessage::Ready => "scrolling-status-ready",
    }
}

/// The glyph and tone of one message (`getStatusIcon`, `getStatusTone`); a capture that works shows the spinner.
pub fn status_lead(message: ScrollingMessage) -> StatusLead {
    // One glyph per message; the working ones have none
    match message {
        ScrollingMessage::Capturing | ScrollingMessage::Stopping => StatusLead::Spinner,
        ScrollingMessage::Failed => StatusLead::Glyph(Icon::CircleX, Some(StatusKind::Error)),
        ScrollingMessage::Successful => StatusLead::Glyph(Icon::CircleCheck, Some(StatusKind::Success)),
        ScrollingMessage::Partial => StatusLead::Glyph(Icon::TriangleAlert, Some(StatusKind::Warning)),
        ScrollingMessage::Cancelled | ScrollingMessage::Ready => StatusLead::Glyph(Icon::Info, None),
    }
}

/// The amount label follows the method (page presses vs. notches and keys).
pub fn amount_key(method: ScrollMethod) -> &'static str {
    // Only Page down counts presses
    match method {
        ScrollMethod::PageDown => "scrolling-amount-pages",
        ScrollMethod::MouseWheel | ScrollMethod::DownArrow | ScrollMethod::ScrollMessage => {
            "scrolling-amount"
        }
    }
}

/// The view of one frame.
pub fn build_view(snapshot: &ScrollSnapshot) -> WindowView {
    let ready = snapshot.state == ScrollingState::Ready;
    // A result is a finished capture that stitched something
    let finished = matches!(
        snapshot.message,
        ScrollingMessage::Successful | ScrollingMessage::Partial
    );
    let has_result = snapshot.size.is_some() && ready && finished;
    WindowView {
        // Branch taken only when `capture_key: if ready`
        capture_key: if ready {
            "scrolling-capture"
        } else {
            "scrolling-stop"
        },
        // Ready captures (primary, scan frame); anything else stops (danger, square)
        capture_icon: if ready { Icon::ScanLine } else { Icon::Square },
        capture_variant: if ready {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Danger
        },
        lead: status_lead(snapshot.message),
        // Only a window at rest has no word about the work
        empty_hint: (!ready).then_some("scrolling-status-capturing"),
        capture_enabled: snapshot.state != ScrollingState::Stopping,
        result_enabled: has_result,
        options_enabled: ready,
        status_key: status_key(snapshot.message),
        busy: matches!(
            snapshot.message,
            ScrollingMessage::Capturing | ScrollingMessage::Stopping
        ),
        size: snapshot
            .size
            .filter(|_| has_result)
            .map(|(w, h)| format!("{w} × {h}")),
        has_preview: snapshot.preview.is_some(),
    }
}

/// The stored name of a method.
pub fn method_values() -> [ScrollMethod; 4] {
    [
        ScrollMethod::MouseWheel,
        ScrollMethod::DownArrow,
        ScrollMethod::PageDown,
        ScrollMethod::ScrollMessage,
    ]
}

/// The label key of a method in the select.
pub fn method_key(method: ScrollMethod) -> &'static str {
    // One label per method
    match method {
        ScrollMethod::MouseWheel => "scrolling-method-wheel",
        ScrollMethod::DownArrow => "scrolling-method-down",
        ScrollMethod::PageDown => "scrolling-method-page",
        ScrollMethod::ScrollMessage => "scrolling-method-message",
    }
}
