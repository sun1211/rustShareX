//! Drawing of the mouse highlighter window (S-TOOL-25) and its click-through overlay (S-TOOL-25a). Every branch is
//! one `render_*` call (convention §8); what to show was decided in `highlighter_model`.
//!
//! Original: `MouseHighlighterWindow`, `MouseHighlighterOverlay`. Ported from `$TS mouse-highlighter-windows.tsx`.

use super::highlighter_model::{HighlighterAction, HighlighterView, css_to_rgba};
use super::widgets::{Look, render_button, render_error, render_primary, render_text};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, pos2};
use sx_tools_data::mouse_highlighter::DrawCommand;
use sx_ui_kit::a11y;

/// The failure's prefix is the original's text; the reason follows.
fn failure_text(look: &Look<'_>, reason: &str) -> String {
    format!("{} {reason}", look.i18n.tr("mh-start-failed"))
}

/// The line that says buttons cannot be seen.
fn render_no_buttons(ui: &mut Ui, look: &Look<'_>, view: &HighlighterView) {
    // Only a system without button state shows it
    if view.no_buttons {
        render_text(ui, look, "mh-no-buttons", &look.i18n.tr("mh-no-buttons"));
    }
}

/// The failure line of the last start.
fn render_failure(ui: &mut Ui, look: &Look<'_>, view: &HighlighterView) {
    // Only a refused start shows it
    if let Some(reason) = &view.error {
        render_error(ui, look, "mh-error", &failure_text(look, reason));
    }
}

/// The Start / Stop button; Start and Keep are the primary ones.
fn render_toggle(ui: &mut Ui, look: &Look<'_>, view: &HighlighterView, out: &mut Vec<HighlighterAction>) {
    let target = ("mh-toggle", view.toggle.key());
    // The primary actions carry the accent
    if view.toggle.primary() {
        render_primary(ui, look, out, target, HighlighterAction::Toggle, true);
    } else {
        render_button(ui, look, out, target, HighlighterAction::Toggle, true);
    }
}

/// The settings block: the options live in Task settings, so the window points there.
fn render_settings(ui: &mut Ui, look: &Look<'_>) {
    render_text(ui, look, "mh-settings", &look.i18n.tr("mh-settings"));
}

/// Draws the window and returns what the user did.
pub fn show_highlighter(
    ui: &mut Ui,
    look: &Look<'_>,
    view: Option<&HighlighterView>,
) -> Vec<HighlighterAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-25"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-25");
    // Nothing to toggle until the state is known
    let Some(view) = view else {
        return out;
    };
    render_text(ui, look, "mh-title", &look.i18n.tr("mh-title"));
    render_settings(ui, look);
    render_no_buttons(ui, look, view);
    render_failure(ui, look, view);
    render_toggle(ui, look, view, &mut out);
    render_text(ui, look, "mh-tip", &look.i18n.tr("mh-tip"));
    out
}

/// An egui colour from a command's CSS colour; unreadable colours are transparent.
fn paint_color(css: &str) -> Color32 {
    let [r, g, b, a] = css_to_rgba(css).unwrap_or([0, 0, 0, 0]);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A point of the command in window points (the screen point minus the display's top-left).
fn at(origin: Pos2, x: f64, y: f64) -> Pos2 {
    pos2(x as f32 - origin.x, y as f32 - origin.y)
}

/// A glow: three discs, the outer ones fainter, stand in for the blur; `size` is (radius, blur).
fn render_glow(painter: &egui::Painter, centre: Pos2, size: (f32, f32), colour: Color32) {
    // Each step grows the disc by a share of the blur
    for step in 0..3 {
        let grow = size.1 * step as f32 / 2.0;
        painter.circle_filled(centre, size.0 + grow, colour.gamma_multiply(0.35));
    }
}

/// A ring outline; `size` is (radius, stroke width).
fn render_ring(painter: &egui::Painter, centre: Pos2, size: (f32, f32), colour: Color32) {
    painter.circle_stroke(centre, size.0, Stroke::new(size.1, colour));
}

/// A straight line between two points.
fn render_line(painter: &egui::Painter, line: [Pos2; 2], width: f32, colour: Color32) {
    painter.line_segment(line, Stroke::new(width, colour));
}

/// One drawing command. A glow is a few fading discs (egui cannot blur).
fn render_command(ui: &mut Ui, origin: Pos2, command: &DrawCommand) {
    let painter = ui.painter();
    // Each kind has its own shape
    match command {
        DrawCommand::Circle { x, y, radius, fill } => {
            painter.circle_filled(at(origin, *x, *y), *radius as f32, paint_color(fill));
        }
        DrawCommand::Glow {
            x,
            y,
            radius,
            fill,
            blur,
        } => {
            render_glow(
                painter,
                at(origin, *x, *y),
                (*radius as f32, *blur as f32),
                paint_color(fill),
            );
        }
        DrawCommand::Ring {
            x,
            y,
            radius,
            stroke,
            width,
        } => {
            render_ring(
                painter,
                at(origin, *x, *y),
                (*radius as f32, *width as f32),
                paint_color(stroke),
            );
        }
        DrawCommand::Line {
            x1,
            y1,
            x2,
            y2,
            stroke,
            width,
        } => {
            render_line(
                painter,
                [at(origin, *x1, *y1), at(origin, *x2, *y2)],
                *width as f32,
                paint_color(stroke),
            );
        }
    }
}

/// Paints every command in order over a cleared window.
pub fn show_overlay(ui: &mut Ui, origin: Pos2, commands: &[DrawCommand]) {
    let rect: Rect = ui.ctx().content_rect();
    ui.set_clip_rect(rect);
    let node = ui.interact(rect, ui.scope_id().with("mouse-overlay"), Sense::hover());
    a11y::annotate(ui.ctx(), &node, "mouse-overlay");
    // One command at a time, in order
    for command in commands {
        render_command(ui, origin, command);
    }
}
