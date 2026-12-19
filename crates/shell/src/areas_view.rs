//! Draws the toast area (S-SHELL-08) and the progress area (S-SHELL-09) over the main window (plan R5-06).
//!
//! Original: `NotificationForm` balloons and the task list's progress column. Ported from: `$TS` toast stack and
//! progress strip. Decision-free (convention §8): pure helpers pick looks, `render_*` functions draw one thing.

use crate::progress::ProgressInfo;
use crate::toasts::{Toast, ToastId, ToastKind};
use eframe::egui::{self, Align2, Color32, Ui, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, icon_button};

/// Width of a toast in points.
const TOAST_WIDTH: f32 = 320.0;

/// The glyph and colour of a toast kind.
pub fn get_toast_look(theme: &Theme, kind: ToastKind) -> (Icon, Color32) {
    let p = theme.palette();
    // One look per kind
    match kind {
        ToastKind::Info => (Icon::Info, p.info),
        ToastKind::Warning => (Icon::TriangleAlert, p.warning),
        ToastKind::Error => (Icon::CircleX, p.error),
    }
}

/// The stable id of a control of toast `id` (`s-shell-08-3`, `s-shell-08-3-dismiss`).
pub fn get_toast_control_id(id: ToastId, part: Option<&str>) -> String {
    // The toast itself has no suffix
    part.map_or_else(
        || format!("s-shell-08-{}", id.0),
        |p| format!("s-shell-08-{}-{p}", id.0),
    )
}

/// One toast; returns its id when its dismiss button was clicked.
fn render_toast(ui: &mut Ui, theme: &Theme, i18n: &I18n, toast: &Toast) -> Option<ToastId> {
    let (icon, color) = get_toast_look(theme, toast.kind);
    let text = i18n.message(&toast.message);
    let mut dismissed = None;
    egui::Frame::new()
        .fill(theme.palette().bg_elevated)
        .inner_margin(egui::Margin::same(8))
        .corner_radius(egui::CornerRadius::same(6))
        .show(ui, |ui| {
            ui.set_width(TOAST_WIDTH);
            ui.horizontal(|ui| {
                icons::show(ui, icon, 16.0, color);
                // The row's name is the message, so a script reads it from the tree
                let label = ui.label(&text);
                a11y::annotate(ui.ctx(), &label, &get_toast_control_id(toast.id, None));
                let spec = IconButtonSpec {
                    id: &get_toast_control_id(toast.id, Some("dismiss")),
                    icon: Icon::X,
                    label: &i18n.tr("common.dismiss"),
                    shortcut: None,
                    variant: ButtonVariant::Default,
                    active: false,
                    enabled: true,
                };
                dismissed = icon_button(ui, theme, &spec).clicked().then_some(toast.id);
            });
        });
    dismissed
}

/// The toast stack in the bottom-right corner; returns the toast the user dismissed.
pub fn render_toast_area(ui: &mut Ui, theme: &Theme, i18n: &I18n, toasts: &[Toast]) -> Option<ToastId> {
    // An empty area would still ask egui for repaints, so nothing is drawn without toasts
    if toasts.is_empty() {
        return None;
    }
    let mut dismissed = None;
    egui::Area::new(egui::Id::unique("sx-toast-area"))
        .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-12.0, -12.0))
        .show(ui.ctx(), |ui| {
            a11y::describe_ui(
                ui,
                accesskit::Role::Group,
                &i18n.tr("common.notifications"),
                "s-shell-08",
            );
            // One row per toast, oldest first
            for toast in toasts {
                dismissed = dismissed.or(render_toast(ui, theme, i18n, toast));
            }
        });
    dismissed
}

/// The fill of a task's bar: the theme's selection colour as it is for a known fraction, and for an unknown one the same colour
/// pulsing between 70 % and 100 % of its brightness with the time (what egui's animated bar draws).
pub fn get_progress_fill(base: Color32, fraction: Option<f32>, time: f64) -> Color32 {
    // A known fraction is not animated
    if fraction.is_some() {
        return base;
    }
    let factor = egui::lerp(0.7..=1.0, time.cos().abs());
    Color32::from(egui::Rgba::from(base) * factor as f32)
}

/// One running task's bar.
fn render_progress_row(ui: &mut Ui, info: &ProgressInfo) {
    ui.label(&info.label);
    // An unknown fraction shows a pulsing bar; egui's own `animate` would ask for a frame on every frame, so the pulse is
    // drawn from the time and the shell's 100 ms progress period (plan v6 card C2) brings the frames
    let time = ui.input(|input| input.time);
    let fill = get_progress_fill(ui.style().visuals.selection.bg_fill, info.fraction, time);
    let bar = egui::ProgressBar::new(info.fraction.unwrap_or(0.0)).fill(fill);
    let response = ui.add(bar);
    a11y::annotate(ui.ctx(), &response, &format!("s-shell-09-{}", info.id));
}

/// The progress strip in the bottom-left corner.
pub fn render_progress_area(ui: &mut Ui, tasks: &[ProgressInfo]) {
    // An empty area would still ask egui for repaints, so nothing is drawn without tasks
    if tasks.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("sx-progress-area"))
        .anchor(Align2::LEFT_BOTTOM, egui::vec2(12.0, -12.0))
        .show(ui.ctx(), |ui| {
            // One bar per running task
            for info in tasks {
                render_progress_row(ui, info);
            }
        });
}
