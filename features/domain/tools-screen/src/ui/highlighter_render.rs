//! Drawing of the mouse highlighter window (S-TOOL-25) and its click-through overlay (S-TOOL-25a). Every branch is
//! one `render_*` call (convention §8); what to show was decided in `highlighter_model`.
//!
//! Original: `MouseHighlighterWindow`, `MouseHighlighterOverlay`. Ported from `$TS mouse-highlighter-windows.tsx`.

use super::highlighter_model::{HighlighterAction, HighlighterView, ToggleKind, css_to_rgba};
use super::widgets::{Look, render_card_heading, render_error, render_glyph_button, render_text};
use egui::{Align, Color32, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2};
use sx_tools_data::mouse_highlighter::DrawCommand;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::card;

/// The padding of the window body (`.p20`).
const BODY_PADDING: i8 = 20;
/// The space between the blocks of the body (`.g12`).
const BODY_GAP: f32 = 12.0;
/// The space between the glyph and the text of the tip (`.hint.h.g8`).
const TIP_GAP: f32 = 8.0;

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

/// The glyph of the toggle: Start and Keep play, Stop (by hand, outside a recording) and Stop-after stop.
fn get_toggle_icon(toggle: ToggleKind) -> Icon {
    // A running highlighter offers a square
    if matches!(toggle, ToggleKind::Stop) {
        Icon::Square
    } else {
        Icon::Play
    }
}

/// The Start / Stop button with its glyph; Start and Keep are the primary ones.
fn render_toggle(ui: &mut Ui, look: &Look<'_>, view: &HighlighterView, out: &mut Vec<HighlighterAction>) {
    render_glyph_button(
        ui,
        look,
        out,
        ("mh-toggle", view.toggle.key()),
        ((get_toggle_icon(view.toggle), view.toggle.primary()), H_MD),
        (HighlighterAction::Toggle, true),
    );
}

/// The settings block: the form of the Task settings page `tools-mouse-highlighter` the host draws, in its container.
fn render_settings(ui: &mut Ui, form: &mut dyn FnMut(&mut Ui)) {
    let block = ui.scope(|ui| form(ui));
    // The container carries the id the old window gave its settings
    let node = ui.interact(
        block.response.rect,
        ui.scope_id().with("mh-settings"),
        Sense::hover(),
    );
    a11y::annotate(ui.ctx(), &node, "mh-settings");
}

/// The card of the window: its heading, the settings form and the line that says buttons cannot be seen.
fn render_form_card(ui: &mut Ui, look: &Look<'_>, view: &HighlighterView, form: &mut dyn FnMut(&mut Ui)) {
    card(ui, look.theme, |ui| {
        // The card spans the window
        ui.set_width(ui.available_width());
        render_card_heading(ui, look, Icon::MousePointerClick, ("mh-title", "mh-title"));
        render_settings(ui, form);
        render_no_buttons(ui, look, view);
    });
}

/// The size of the tip's glyph (`<Icon size={16}>`) and its line (`.hint`: 12 px on a 16 px line).
const TIP_GLYPH: f32 = 16.0;
const TIP_LINE: f32 = 16.0;

/// The tip's words: 12 px on a 16 px line in the secondary colour.
fn get_tip_words(look: &Look<'_>, text: &str) -> RichText {
    RichText::new(text)
        .size(12.0)
        .line_height(Some(TIP_LINE))
        .color(look.theme.palette().text_secondary)
}

/// How high the tip's text is when it wraps in `width`: one line or two.
fn measure_tip(ui: &Ui, look: &Look<'_>, text: &str, width: f32) -> f32 {
    let words = egui::WidgetText::from(get_tip_words(look, text));
    words
        .into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body)
        .size()
        .y
}

/// The sentence of the tip, wrapping in the room the glyph leaves.
fn render_tip_text(ui: &mut Ui, look: &Look<'_>, text: &str) {
    let label = ui.add(egui::Label::new(get_tip_words(look, text)).wrap());
    a11y::annotate(ui.ctx(), &label, "mh-tip");
    a11y::set_label(ui.ctx(), &label, text);
}

/// The tip under the button: an info glyph and the sentence, in the secondary colour, the glyph on the middle line of the text.
fn render_tip(ui: &mut Ui, look: &Look<'_>) {
    let text = look.i18n.tr("mh-tip");
    // The row is as high as the sentence is once wrapped in what the glyph and the gap before it leave
    let room = (ui.available_width() - TIP_GLYPH - TIP_GAP).max(0.0);
    let height = measure_tip(ui, look, &text, room).max(TIP_GLYPH);
    let size = Vec2::new(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        // The glyph first, then the sentence wrapping beside it
        ui.spacing_mut().item_spacing.x = TIP_GAP;
        ui.add(
            Icon::Info
                .image(TIP_GLYPH)
                .tint(look.theme.palette().text_secondary),
        );
        render_tip_text(ui, look, &text);
    });
}

/// The body: the card, the failure line, the button and the tip, 12 px apart in a 20 px padding; it scrolls when they do
/// not fit.
fn render_body(
    ui: &mut Ui,
    look: &Look<'_>,
    view: &HighlighterView,
    out: &mut Vec<HighlighterAction>,
    form: &mut dyn FnMut(&mut Ui),
) {
    // The blocks scroll together when the window is too small for them
    egui::ScrollArea::vertical()
        .id_salt("mh-body")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(Margin::same(BODY_PADDING))
                .show(ui, |ui| {
                    // The blocks sit a body gap apart: card, failure line, button, tip
                    ui.spacing_mut().item_spacing.y = BODY_GAP;
                    render_form_card(ui, look, view, form);
                    render_failure(ui, look, view);
                    render_toggle(ui, look, view, out);
                    render_tip(ui, look);
                });
        });
}

/// Draws the window and returns what the user did; `form` draws the settings form inside the card.
pub fn show_highlighter(
    ui: &mut Ui,
    look: &Look<'_>,
    view: Option<&HighlighterView>,
    form: &mut dyn FnMut(&mut Ui),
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
    render_body(ui, look, view, &mut out, form);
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
