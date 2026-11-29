//! What the scrolling capture window shows, computed from the hub's snapshot. Original: the window's state logic.
//! Ported from: `$TS packages/ui-dom/src/capture/scrolling/scrolling-capture-window.tsx`.

use crate::hub::ScrollSnapshot;
use sx_stitching::{ScrollMethod, ScrollingMessage, ScrollingState};

/// The tool bar and status bar of one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowView {
    /// Capture while ready, Stop otherwise.
    pub capture_key: &'static str,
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
