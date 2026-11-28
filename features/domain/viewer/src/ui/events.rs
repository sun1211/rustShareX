//! Turns egui input into viewer inputs. Pure: no drawing here.

use egui::{Event, Key, Modifiers};

/// What the user did to the viewer this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewerInput {
    /// Go back one picture.
    Previous,
    /// Go on one picture.
    Next,
    /// Close the viewer.
    Close,
    /// Zoom by notches around the pointer.
    Zoom(f64),
}

/// Whether the modifiers ask for zoom (Ctrl, Command on macOS).
fn is_zoom(m: Modifiers) -> bool {
    m.command
}

/// The inputs of a frame's events.
#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "egui's event enum grows; the viewer reads two kinds"
)]
pub fn viewer_inputs(events: &[Event]) -> Vec<ViewerInput> {
    let mut out = Vec::new();
    // One input per key press or wheel turn
    for event in events {
        // Each egui event maps to at most one viewer input; the rest are ignored
        match event {
            Event::Key {
                key, pressed: true, ..
            } => out.extend(key_input(*key)),
            Event::MouseWheel { delta, modifiers, .. } => {
                out.extend(wheel_input(f64::from(delta.y), *modifiers))
            }
            // Everything else is the window's own
            _ => {}
        }
    }
    out
}

/// Arrows step, Escape / Enter / Space close.
#[allow(clippy::wildcard_enum_match_arm, reason = "only five keys mean something")]
fn key_input(key: Key) -> Option<ViewerInput> {
    match key {
        Key::ArrowLeft => Some(ViewerInput::Previous),
        Key::ArrowRight => Some(ViewerInput::Next),
        Key::Escape | Key::Enter | Key::Space => Some(ViewerInput::Close),
        _ => None,
    }
}

/// Ctrl + wheel zooms (up zooms in); the plain wheel steps (up goes back).
fn wheel_input(delta_y: f64, m: Modifiers) -> Option<ViewerInput> {
    // No turn
    if delta_y == 0.0 {
        return None;
    }
    // Zoom: one notch per event, towards the sign
    if is_zoom(m) {
        return Some(ViewerInput::Zoom(delta_y.signum()));
    }
    // Wheel up goes to the previous picture, down to the next
    Some(if delta_y > 0.0 {
        ViewerInput::Previous
    } else {
        ViewerInput::Next
    })
}
