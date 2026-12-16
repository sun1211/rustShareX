//! The toast as the shell's window content: reads the current toast, runs the countdown, reports clicks.
//!
//! Original: `NotificationWindow`. Ported from: `$TS` toast host in `apps/desktop/src/renderer`.

use super::events::{Action, apply_actions};
use super::logic::{ToastClock, ToastPhase, toast_height, toast_position};
use super::render::{Draw, show_toast};
use crate::state::{NotificationsState, Toast};
use sx_kernel::ReadView;
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};

/// The window content registered for `ViewportKind::Toast`.
#[derive(Default)]
pub struct ToastWindow {
    shown: Option<(u64, ToastClock)>,
    hovered: bool,
    /// The toast and the window height the OS window was last placed for (a toast is placed once, so a drag by the user
    /// stays; a change of height places it again, so a bottom placement keeps the card's bottom edge).
    placed: Option<(u64, f32)>,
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

impl WindowContent for ToastWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // Nothing on screen: nothing to draw
        let Some(toast) = current(cx.view) else {
            return;
        };
        let dt = f64::from(ui.input(|i| i.stable_dt));
        let hovered = ui.rect_contains_pointer(ui.max_rect());
        // A new toast, or a change of the window's height, moves the window to its place
        self.place(ui.ctx(), &toast, toast_height(!toast.buttons.is_empty(), hovered));
        let was_hovered = self.hovered;
        self.hovered = hovered;
        let clock = self.clock_of(&toast);
        clock.set_hovered(hovered);
        clock.advance(dt);
        let (phase, opacity) = (clock.phase(), clock.opacity());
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
        // The countdown needs frames while the toast lives
        if phase != ToastPhase::Closed {
            ui.ctx().request_repaint();
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(current(view).is_some())
    }

    /// The window `$TS` `notifications.ts:25` opens: no frame (a title bar would also make the OS keep the window below
    /// the menu bar, so a top placement would miss its place), fixed size, above other windows, no taskbar entry, no shadow.
    fn configure(&self, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        builder
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_has_shadow(false)
    }
}
