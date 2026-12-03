//! The toast as the shell's window content: reads the current toast, runs the countdown, reports clicks.
//!
//! Original: `NotificationWindow`. Ported from: `$TS` toast host in `apps/desktop/src/renderer`.

use super::events::{Action, apply_actions};
use super::logic::{ToastClock, ToastPhase};
use super::render::{Draw, show_toast};
use crate::state::{NotificationsState, Toast};
use sx_kernel::ReadView;
use sx_shell::windows::{WindowContent, WindowCx};

/// The window content registered for `ViewportKind::Toast`.
#[derive(Default)]
pub struct ToastWindow {
    shown: Option<(u64, ToastClock)>,
    hovered: bool,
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

impl WindowContent for ToastWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // Nothing on screen: nothing to draw
        let Some(toast) = current(cx.view) else {
            return;
        };
        let dt = f64::from(ui.input(|i| i.stable_dt));
        let hovered = ui.rect_contains_pointer(ui.max_rect());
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
}
