//! Drawing and input of the screen colour picker overlay (S-CAP-02). Every branch is one `render_*` call
//! (convention §8); what to show was decided in `screen_model`.

use super::screen_model::{
    MAGNIFIER_PIXELS, MAGNIFIER_ZOOM, PREVIEW_HEIGHT, PREVIEW_WIDTH, PreviewView, ScreenAction,
};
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

/// The magnified pixels around the pointer, unsmoothed, with the centre pixel outlined.
fn render_magnifier(ui: &mut Ui, preview: &PreviewView, origin: Pos2) {
    let side = MAGNIFIER_PIXELS as f32 * MAGNIFIER_ZOOM;
    let rect = Rect::from_min_size(origin, Vec2::splat(side));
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
    let middle = MAGNIFIER_PIXELS / 2;
    let centre = Rect::from_min_size(
        pos2(
            origin.x + middle as f32 * MAGNIFIER_ZOOM,
            origin.y + middle as f32 * MAGNIFIER_ZOOM,
        ),
        Vec2::splat(MAGNIFIER_ZOOM),
    );
    ui.painter()
        .rect_stroke(centre, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Outside);
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Outside);
    render_node(ui, "scp-magnifier", rect, "magnifier");
}

/// The swatch of the colour under the pointer.
fn render_swatch(ui: &mut Ui, preview: &PreviewView, rect: Rect) {
    ui.painter().rect_filled(rect, 3.0, paint_color(preview.color));
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Inside);
    let c = preview.color;
    render_node(ui, "scp-swatch", rect, &format!("rgb({}, {}, {})", c.r, c.g, c.b));
}

/// The info text under the swatch.
fn render_info(ui: &mut Ui, preview: &PreviewView, rect: Rect) {
    let font = egui::FontId::proportional(12.0);
    ui.painter().text(
        rect.left_top(),
        egui::Align2::LEFT_TOP,
        &preview.info_text,
        font,
        Color32::WHITE,
    );
    render_node(ui, "scp-info", rect, &preview.info_text);
}

/// The magnifier of the preview, when it is on.
fn render_magnifier_part(ui: &mut Ui, preview: &PreviewView, origin: Pos2) {
    // The option leaves the magnifier out
    if preview.show_magnifier {
        render_magnifier(ui, preview, origin);
    }
}

/// The preview box that follows the pointer.
fn render_preview(ui: &mut Ui, preview: &PreviewView) {
    // The box, its frame and the three parts inside it
    let (x, y) = preview.position;
    let rect = Rect::from_min_size(pos2(x, y), vec2(PREVIEW_WIDTH, PREVIEW_HEIGHT));
    ui.painter()
        .rect_filled(rect, 6.0, Color32::from_black_alpha(235));
    ui.painter()
        .rect_stroke(rect, 6.0, Stroke::new(1.0, Color32::GRAY), StrokeKind::Inside);
    render_node(ui, "scp-preview", rect, "preview");
    let inner = rect.shrink(6.0);
    let side = MAGNIFIER_PIXELS as f32 * MAGNIFIER_ZOOM;
    render_magnifier_part(ui, preview, inner.left_top());
    render_swatch(
        ui,
        preview,
        Rect::from_min_size(inner.left_top() + vec2(0.0, side + 6.0), vec2(side, 20.0)),
    );
    render_info(
        ui,
        preview,
        Rect::from_min_size(inner.left_top() + vec2(0.0, side + 32.0), vec2(side, 20.0)),
    );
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
