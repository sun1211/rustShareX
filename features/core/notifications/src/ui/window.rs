//! The toast as the shell's window content: reads the current toast, runs the countdown, reports clicks.
//!
//! Original: `NotificationWindow`. Ported from: `$TS` toast host in `apps/desktop/src/renderer`.

use super::events::{Action, apply_actions};
use super::logic::{ToastClock, ToastPhase, toast_height, toast_position};
use super::render::{Draw, get_lines_height, show_toast};
use crate::state::{NotificationsState, Toast};
use sx_kernel::ReadView;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::repaint;

/// The window content registered for `ViewportKind::Toast`.
#[derive(Default)]
pub struct ToastWindow {
    shown: Option<(u64, ToastClock)>,
    hovered: bool,
    /// The toast and the window height the OS window was last placed for (a toast is placed once, so a drag by the user
    /// stays; a change of height places it again, so a bottom placement keeps the card's bottom edge).
    placed: Option<(u64, f32)>,
    /// The time (egui's clock, seconds) of the last frame of this toast: the clock ages by the real time between frames, which is
    /// long while the toast only waits for its fade.
    last_frame: Option<f64>,
}

/// The toast on screen, if any.
fn current(view: &ReadView) -> Option<Toast> {
    view.get::<NotificationsState>().and_then(|s| s.current.clone())
}

impl ToastWindow {
    /// The clock of toast `toast`, restarted when a different toast replaced the last one.
    fn clock_of(&mut self, toast: &Toast) -> &mut ToastClock {
        let fresh = self.shown.as_ref().is_none_or(|(id, _)| *id != toast.id);
        // A new toast starts a new cycle
        if fresh {
            self.shown = Some((
                toast.id,
                ToastClock::new(toast.duration_seconds, toast.fade_seconds),
            ));
            // The time of an earlier toast's last frame says nothing about this one
            self.last_frame = None;
        }
        &mut self.shown.get_or_insert_with(|| (0, ToastClock::new(0.0, 0.0))).1
    }
}

impl ToastWindow {
    /// Sizes the OS window to `height` and moves it to the place the toast's placement names, once per toast and again when
    /// the height changes (`$TS` `toastPosition`).
    fn place(&mut self, ctx: &egui::Context, toast: &Toast, height: f32) {
        // A toast is placed once at one height; its later frames leave the window where it is
        if self.placed == Some((toast.id, height)) {
            return;
        }
        self.placed = Some((toast.id, height));
        // The width is the kind's, the height the card's (with the button row while it shows)
        let width = ViewportKind::Toast.default_size().0 as f32;
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(width, height)));
        // Without a known display the window stays where the shell opened it
        let Some(area) = toast.work_area else {
            return;
        };
        let (x, y) = toast_position(toast.placement, area, (width, height));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
    }
}

/// Asks for the next frame only where something changes: at the start of the fade, then every fade frame; a toast that only
/// waits, and a closed one, ask for nothing (plan v6 card C2).
fn render_next_frame(ctx: &egui::Context, phase: ToastPhase, until_fade: Option<f64>) {
    match phase {
        ToastPhase::Shown => render_wait_for_fade(ctx, until_fade),
        ToastPhase::Fading => repaint::animate(ctx, repaint::FADE_PERIOD),
        ToastPhase::Closed => {}
    }
}

/// One frame when the fade starts; none while the pointer holds the toast.
fn render_wait_for_fade(ctx: &egui::Context, until_fade: Option<f64>) {
    // Only a toast that is waiting has a moment to wake at
    if let Some(left) = until_fade {
        repaint::at(ctx, std::time::Duration::from_secs_f64(left));
    }
}

impl WindowContent for ToastWindow {
    /// The toast pictures are forgotten (the cache and egui drop their bytes and textures).
    fn on_release(&mut self, ctx: &egui::Context) {
        sx_ui_kit::thumb::forget_owner(ctx, "toast");
    }

    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // Nothing on screen: nothing to draw
        let Some(toast) = current(cx.view) else {
            return;
        };
        let now = ui.input(|i| i.time);
        let hovered = ui.rect_contains_pointer(ui.max_rect());
        // A new toast, or a change of the window's height, moves the window to its place
        let width = ViewportKind::Toast.default_size().0 as f32;
        let lines = get_lines_height(ui, cx.theme, &toast, width);
        self.place(
            ui.ctx(),
            &toast,
            toast_height(lines, !toast.buttons.is_empty(), hovered),
        );
        let was_hovered = self.hovered;
        self.hovered = hovered;
        // A new toast starts its clock, and its first frame has no earlier frame to measure from
        self.clock_of(&toast);
        // The real time since the last frame: frames are far apart while the toast only waits
        let dt = self.last_frame.map_or(0.0, |last| (now - last).max(0.0));
        self.last_frame = Some(now);
        let clock = self.clock_of(&toast);
        clock.set_hovered(hovered);
        clock.advance(dt);
        let (phase, opacity, until_fade) = (clock.phase(), clock.opacity(), clock.until_fade());
        let draw = Draw {
            theme: cx.theme,
            i18n: cx.i18n,
            toast: &toast,
            hovered,
            opacity,
        };
        let mut actions = show_toast(ui, &draw);
        // A change of hover is reported to the feature, which pauses or restarts its own timer
        if hovered != was_hovered {
            actions.push(Action::Hover(hovered));
        }
        apply_actions(&toast, &actions, cx.intents, cx.i18n);
        render_next_frame(ui.ctx(), phase, until_fade);
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(current(view).is_some())
    }

    /// The window `$TS` `notifications.ts:25` opens: no frame (a title bar would also make the OS keep the window below
    /// the menu bar, so a top placement would miss its place), fixed size, above other windows, no taskbar entry, no shadow.
    /// It is see-through, so only the card with its round corners shows and nothing opaque stays behind it while it fades.
    fn configure(&self, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        builder
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_has_shadow(false)
            .with_transparent(true)
    }
}
