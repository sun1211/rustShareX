//! The repaint contract (plan v6 card C2): a frame is requested for a reason, with the reason in the name.
//!
//! Original: none. egui draws a frame on input and when asked; an app that asks on every frame to be safe draws 60 frames a
//! second for as long as the window lives, which costs a share of a core for nothing. A frame is wanted for: input (egui
//! does that by itself), an animation with its own period ([`animate`]), a state that this frame's work changed ([`for_change`]),
//! an intent a window queued for the shell to apply at the start of the next frame ([`for_intent`]), a result that arrived
//! from another thread ([`for_result`]), or a known moment ([`at`], a toast's fade starting). Nothing else may call
//! `request_repaint()`: this is the one file the `no-bare-repaint` check of `cargo xtask resource-rules` allows it in.

use std::time::Duration;

/// A toast fading: 30 frames a second is smooth for an opacity change.
pub const FADE_PERIOD: Duration = Duration::from_millis(33);
/// A progress bar: its fill moves visibly at 10 frames a second.
pub const PROGRESS_PERIOD: Duration = Duration::from_millis(100);
/// A spinning icon.
pub const SPINNER_PERIOD: Duration = Duration::from_millis(50);
/// A moving test pattern or a video preview: the display's own rate, about 60 frames a second.
pub const MOTION_PERIOD: Duration = Duration::from_millis(16);

/// A window queued an intent: the shell applies it at the start of its next frame, and an idle app has none coming.
pub fn for_intent(ctx: &egui::Context) {
    ctx.request_repaint();
}

/// What this frame's own work changed (a new size, a new visible range, a texture that was just made) is drawn once more.
pub fn for_change(ctx: &egui::Context) {
    ctx.request_repaint();
}

/// A result arrived from another thread (a job finished, a post came in): the UI shows it on the next frame.
pub fn for_result(ctx: &egui::Context) {
    ctx.request_repaint();
}

/// An animation with its own `period`: the next frame comes after it, not at once.
pub fn animate(ctx: &egui::Context, period: Duration) {
    ctx.request_repaint_after(period);
}

/// One frame after `delay`, for a moment that is known (the start of a fade).
pub fn at(ctx: &egui::Context, delay: Duration) {
    ctx.request_repaint_after(delay);
}
