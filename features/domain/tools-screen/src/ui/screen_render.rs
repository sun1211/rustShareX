//! Drawing and input of the screen colour picker overlay (S-CAP-02). Every branch is one `render_*` call
//! (convention §8); what to show was decided in `screen_model`.

use super::screen_model::{MAGNIFIER_PIXELS, MAGNIFIER_ZOOM, PREVIEW_WIDTH, PreviewView, ScreenAction};
use egui::{Color32, Event, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};
use sx_color::Rgba;
use sx_ui_kit::a11y;

/// Everything the overlay is drawn with.
pub struct Draw<'a> {
    /// What the preview shows.
    pub preview: Option<&'a PreviewView>,
    /// The frozen screen.
    pub texture: Option<&'a TextureHandle>,
}

/// The egui colour of a picker colour.
fn paint_color(c: Rgba) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

/// The actions the frame's input events ask for.
fn read_input(ui: &Ui) -> Vec<ScreenAction> {
    let mut out = Vec::new();
    ui.input(|i| {
        // Each event maps to at most one action
        for event in &i.events {
            out.extend(map_event(event));
        }
    });
    out
}

/// One input event as an action.
fn map_event(event: &Event) -> Option<ScreenAction> {
    // The pointer moved
    if let Event::PointerMoved(pos) = event {
        return Some(ScreenAction::Move(pos.x, pos.y));
    }
    // A button changed
    if let Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    } = event
    {
        // The left button picks (Ctrl/Command keeps the picker open), the right one cancels
        return map_button(*pos, *button, *pressed, modifiers.command || modifiers.ctrl);
    }
    // A key went down
    if let Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    {
        // Esc cancels; the arrows move the sampled pixel, Shift by a larger step
        return map_key(*key, modifiers.shift);
    }
    None
}

/// A button event: the left button picks, the right one cancels.
fn map_button(pos: Pos2, button: egui::PointerButton, pressed: bool, ctrl: bool) -> Option<ScreenAction> {
    // The left button: down remembers, up picks
    if button == egui::PointerButton::Primary {
        return Some(if pressed {
            ScreenAction::Press(pos.x, pos.y)
        } else {
            ScreenAction::Release(pos.x, pos.y, ctrl)
        });
    }
    // The right button cancels on release
    if button == egui::PointerButton::Secondary && !pressed {
        return Some(ScreenAction::RightRelease);
    }
    None
}

/// A key: Esc cancels, arrows move the sampled pixel.
fn map_key(key: Key, shift: bool) -> Option<ScreenAction> {
    // Each key the picker reacts to; the table avoids a wildcard over a foreign enum
    let table = [
        (Key::Escape, ScreenAction::Cancel),
        (Key::ArrowLeft, ScreenAction::Arrow(-1, 0, shift)),
        (Key::ArrowRight, ScreenAction::Arrow(1, 0, shift)),
        (Key::ArrowUp, ScreenAction::Arrow(0, -1, shift)),
        (Key::ArrowDown, ScreenAction::Arrow(0, 1, shift)),
    ];
    // The row of this key, when it has one
    table
        .into_iter()
        .find(|(k, _)| *k == key)
        .map(|(_, action)| action)
}

/// The frozen screen, filling the window.
fn render_frame(ui: &mut Ui, draw: &Draw<'_>, rect: Rect) {
    // Without a texture the window stays black
    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    // Without a texture there is nothing more to draw
    let Some(texture) = draw.texture else {
        return;
    };
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
    let probe = ui.interact(rect, ui.scope_id().with("scp-frame"), Sense::hover());
    a11y::annotate(ui.ctx(), &probe, "scp-frame");
}

/// A node at `rect` so tests and the accessibility tree can find it.
fn render_node(ui: &mut Ui, id: &str, rect: Rect, label: &str) {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, label);
}

/// The card's frame and padding (`border: 1px`, `padding: 6`).
const EDGE: f32 = 1.0 + 6.0;
/// Room above and below the swatch (`margin: 6px 0`).
const PART_GAP: f32 = 6.0;
/// The height of the swatch, its frame included.
const SWATCH_HEIGHT: f32 = 22.0;
/// The card's ground (`rgba(24, 24, 24, 0.92)`), its frame (`#666`) and the frame of the parts (`#888`).
const CARD: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 235);
const CARD_LINE: Color32 = Color32::from_gray(0x66);
const PART_LINE: Color32 = Color32::from_gray(0x88);

/// The magnified pixels around the pointer, unsmoothed, in their frame.
fn render_magnifier(ui: &mut Ui, preview: &PreviewView, rect: Rect) {
    // The frame takes one point on every side
    let origin = rect.min + Vec2::splat(1.0);
    // One square per source pixel; pixels outside the picture stay black
    for (n, cell) in preview.cells.iter().enumerate() {
        let (col, row) = (n as i32 % MAGNIFIER_PIXELS, n as i32 / MAGNIFIER_PIXELS);
        let at = pos2(
            origin.x + col as f32 * MAGNIFIER_ZOOM,
            origin.y + row as f32 * MAGNIFIER_ZOOM,
        );
        let color = cell.map_or(Color32::BLACK, paint_color);
        ui.painter()
            .rect_filled(Rect::from_min_size(at, Vec2::splat(MAGNIFIER_ZOOM)), 0.0, color);
    }
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(1.0, PART_LINE), StrokeKind::Inside);
    render_node(ui, "scp-magnifier", rect, "magnifier");
}

/// The swatch of the colour under the pointer.
fn render_swatch(ui: &mut Ui, preview: &PreviewView, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, paint_color(preview.color));
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(1.0, PART_LINE), StrokeKind::Inside);
    let c = preview.color;
    render_node(ui, "scp-swatch", rect, &format!("rgb({}, {}, {})", c.r, c.g, c.b));
}

/// The info text under the swatch, wrapped to the card.
fn render_info(ui: &mut Ui, preview: &PreviewView, galley: std::sync::Arc<egui::Galley>, at: Pos2) {
    let rect = Rect::from_min_size(at, galley.size());
    ui.painter().galley(at, galley, Color32::WHITE);
    render_node(ui, "scp-info", rect, &preview.info_text);
}

/// How high the magnifier is in the card: nothing when the option leaves it out.
fn get_magnifier_height(preview: &PreviewView) -> f32 {
    // Its pixels and the frame around them
    if preview.show_magnifier {
        MAGNIFIER_PIXELS as f32 * MAGNIFIER_ZOOM + 2.0
    } else {
        0.0
    }
}

/// The magnifier of the preview, when it is on.
fn render_magnifier_part(ui: &mut Ui, preview: &PreviewView, at: Pos2) {
    // The option leaves the magnifier out
    if preview.show_magnifier {
        render_magnifier_square(ui, preview, at);
    }
}

/// The magnifier square whose top left corner is `at`.
fn render_magnifier_square(ui: &mut Ui, preview: &PreviewView, at: Pos2) {
    // A square as high as the magnifier is
    let side = get_magnifier_height(preview);
    render_magnifier(ui, preview, Rect::from_min_size(at, Vec2::splat(side)));
}

/// The preview box that follows the pointer, as high as its parts.
fn render_preview(ui: &mut Ui, preview: &PreviewView) {
    let (x, y) = preview.position;
    let inner = PREVIEW_WIDTH - 2.0 * EDGE;
    let galley = ui.painter().layout(
        preview.info_text.clone(),
        egui::FontId::proportional(12.0),
        Color32::WHITE,
        inner,
    );
    // Magnifier, swatch with its margins, then the text
    let left = x + EDGE;
    let swatch_top = y + EDGE + get_magnifier_height(preview) + PART_GAP;
    let info_top = swatch_top + SWATCH_HEIGHT + PART_GAP;
    let height = info_top + galley.size().y + EDGE - y;
    // The card is painted first, its parts over it
    let card = Rect::from_min_size(pos2(x, y), vec2(PREVIEW_WIDTH, height));
    ui.painter().rect_filled(card, 6.0, CARD);
    ui.painter()
        .rect_stroke(card, 6.0, Stroke::new(1.0, CARD_LINE), StrokeKind::Inside);
    render_node(ui, "scp-preview", card, "preview");
    render_magnifier_part(ui, preview, pos2(left, y + EDGE));
    let swatch = Rect::from_min_size(pos2(left, swatch_top), vec2(inner, SWATCH_HEIGHT));
    render_swatch(ui, preview, swatch);
    render_info(ui, preview, galley, pos2(left, info_top));
}

/// The preview, once there is one.
fn render_preview_part(ui: &mut Ui, draw: &Draw<'_>) {
    // Nothing is shown before the first pointer position
    if let Some(preview) = draw.preview {
        render_preview(ui, preview);
    }
}

/// Draws the overlay and returns what the user did.
pub fn show_screen(ui: &mut Ui, draw: &Draw<'_>) -> Vec<ScreenAction> {
    // The whole window, not the margin-inset area of the panel
    let rect = ui.ctx().content_rect();
    ui.set_clip_rect(rect);
    let root = ui.interact(rect, ui.scope_id().with("s-cap-02"), Sense::click_and_drag());
    a11y::annotate(ui.ctx(), &root, "s-cap-02");
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    render_frame(ui, draw, rect);
    render_preview_part(ui, draw);
    read_input(ui)
}
