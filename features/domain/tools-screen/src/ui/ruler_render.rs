//! Drawing and input of the ruler window (S-TOOL-24). Every branch is one `render_*` call (convention §8); what to
//! show was decided in `ruler_model`.
//!
//! Original: `RulerOverlayControl.OnPaint`. Ported from `paintRuler` of `$TS ruler-window.tsx`.

use super::ruler_model::{AxisKey, RulerAction};
use egui::{
    Color32, Event, FontId, Key, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui, pos2, vec2,
};
use sx_tools_data::ruler::{
    MeasurementKind, PixelRect, RulerAxis, RulerMeasurement, RulerView, measurement_text,
};
use sx_ui_kit::a11y;

/// Original: `AccentColor` default (#3E83F2).
const ACCENT: Color32 = Color32::from_rgb(0x3E, 0x83, 0xF2);
/// Original: `EndCapSize`.
const END_CAP: f32 = 10.0;
/// Label font size.
const LABEL_FONT: f32 = 13.0;
/// Label padding on each side of the text.
const LABEL_PAD: f32 = 10.0;
/// Original: `KeepInside` margin.
const LABEL_MARGIN: f32 = 6.0;

/// Everything the ruler is drawn with.
pub struct Draw<'a> {
    /// What the overlay draws.
    pub view: Option<&'a RulerView>,
    /// The frozen screen.
    pub texture: Option<&'a TextureHandle>,
    /// Window points per picture pixel.
    pub unit: f32,
    /// The tolerance pill's text while it shows.
    pub pill: Option<&'a str>,
    /// The pointer in window points.
    pub pointer: Option<(f32, f32)>,
}

/// The actions the frame's input events ask for.
fn read_input(ui: &Ui) -> Vec<RulerAction> {
    let mut out = Vec::new();
    let pointer = ui.input(|i| i.pointer.latest_pos()).unwrap_or(pos2(0.0, 0.0));
    ui.input(|i| {
        // Each event maps to at most one action
        for event in &i.events {
            out.extend(map_event(event, pointer));
        }
    });
    out
}

/// One input event as an action.
fn map_event(event: &Event, pointer: Pos2) -> Option<RulerAction> {
    // The pointer moved
    if let Event::PointerMoved(pos) = event {
        return Some(RulerAction::Move(pos.x, pos.y));
    }
    // A button changed
    if let Event::PointerButton {
        pos, button, pressed, ..
    } = event
    {
        // Left measures, middle flips the axis, right removes; other buttons map to nothing
        return map_button(*pos, *button, *pressed);
    }
    // The wheel turned: up (positive) raises the tolerance
    if let Event::MouseWheel { delta, .. } = event {
        return map_wheel(delta.y, pointer);
    }
    // A key went down
    if let Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    {
        // Shift widens a nudge to ten pixels; Ctrl/Command turns C into Copy and stops V flipping the axis
        return map_key(*key, modifiers.shift, modifiers.command || modifiers.ctrl);
    }
    None
}

/// The wheel as +1 / -1 (a zero scroll is nothing).
fn map_wheel(dy: f32, pointer: Pos2) -> Option<RulerAction> {
    // No scroll, no change
    if dy == 0.0 {
        return None;
    }
    Some(RulerAction::Wheel(dy.signum(), pointer.x, pointer.y))
}

/// A button event: left measures, middle flips the axis, right removes.
fn map_button(pos: Pos2, button: egui::PointerButton, pressed: bool) -> Option<RulerAction> {
    // Each button has its own meaning
    match (button, pressed) {
        (egui::PointerButton::Primary, true) => Some(RulerAction::Down(pos.x, pos.y)),
        (egui::PointerButton::Primary, false) => Some(RulerAction::Up(pos.x, pos.y)),
        (egui::PointerButton::Middle, true) => Some(RulerAction::Middle(pos.x, pos.y)),
        (egui::PointerButton::Secondary, false) => Some(RulerAction::RightUp(pos.x, pos.y)),
        _ => None,
    }
}

/// A key: Esc closes, arrows nudge (Shift ten pixels), H/V/Space the axis, Delete clears, Ctrl+C copies.
fn map_key(key: Key, shift: bool, command: bool) -> Option<RulerAction> {
    // Shift nudges ten pixels instead of one
    let step = if shift { 10 } else { 1 };
    // Each key the ruler reacts to, in order; the table avoids a wildcard over a foreign enum
    let table = [
        (Key::Escape, true, Some(RulerAction::Escape)),
        (Key::ArrowLeft, true, Some(RulerAction::Nudge(-step, 0))),
        (Key::ArrowRight, true, Some(RulerAction::Nudge(step, 0))),
        (Key::ArrowUp, true, Some(RulerAction::Nudge(0, -step))),
        (Key::ArrowDown, true, Some(RulerAction::Nudge(0, step))),
        (Key::H, true, Some(RulerAction::Axis(AxisKey::Horizontal))),
        (Key::V, !command, Some(RulerAction::Axis(AxisKey::Vertical))),
        (Key::Space, true, Some(RulerAction::Axis(AxisKey::Toggle))),
        (Key::Delete, true, Some(RulerAction::Clear)),
        (Key::C, command, Some(RulerAction::Copy)),
    ];
    // The first row for this key whose condition holds
    table
        .into_iter()
        .find(|(k, when, _)| *k == key && *when)
        .and_then(|(_, _, action)| action)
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
    let probe = ui.interact(rect, ui.scope_id().with("ruler-frame"), Sense::hover());
    a11y::annotate(ui.ctx(), &probe, "ruler-frame");
}

/// A capsule label centred on a point, kept inside the window; the text is also a node for tests.
fn render_label(ui: &mut Ui, id: &str, text: &str, centre: Pos2, window: Rect) {
    let font = FontId::proportional(LABEL_FONT);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, Color32::WHITE);
    let size = galley.size() + vec2(LABEL_PAD * 2.0, LABEL_PAD);
    // Keep the capsule inside the window (Original: `KeepInside`, margin 6)
    let margin = vec2(LABEL_MARGIN, LABEL_MARGIN);
    let max = (window.max - margin - size).max(window.min + margin);
    let min = (centre - size / 2.0).max(window.min + margin).min(max);
    let rect = Rect::from_min_size(min, size);
    ui.painter().rect_filled(rect, size.y / 2.0, ACCENT);
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, Color32::WHITE);
    let node = ui.interact(rect, ui.scope_id().with(id), Sense::hover());
    a11y::annotate(ui.ctx(), &node, id);
    a11y::set_label(ui.ctx(), &node, text);
}

/// The end points of a line measurement in picture pixels.
fn line_ends(m: &RulerMeasurement) -> (Pos2, Pos2) {
    let (b, s) = (m.bounds, m.sample);
    // A horizontal line runs along x at the sample's row; a vertical one along y at its column
    match m.axis {
        RulerAxis::Horizontal => (
            pos2(b.x as f32, s.y as f32 + 0.5),
            pos2((b.x + b.width) as f32, s.y as f32 + 0.5),
        ),
        RulerAxis::Vertical => (
            pos2(s.x as f32 + 0.5, b.y as f32),
            pos2(s.x as f32 + 0.5, (b.y + b.height) as f32),
        ),
    }
}

/// A line: a shadow, the line and a cap on each end; the label sits at the middle.
fn render_line(ui: &mut Ui, m: &RulerMeasurement, id: &str, unit: f32, window: Rect) {
    let (a, b) = line_ends(m);
    let (a, b) = (a * unit, b * unit);
    ui.painter()
        .line_segment([a, b], Stroke::new(4.0, Color32::from_black_alpha(128)));
    ui.painter().line_segment([a, b], Stroke::new(2.0, ACCENT));
    // The caps are perpendicular ticks
    let tick = if m.axis == RulerAxis::Horizontal {
        vec2(0.0, END_CAP / 2.0)
    } else {
        vec2(END_CAP / 2.0, 0.0)
    };
    // Both ends get a cap
    for end in [a, b] {
        ui.painter()
            .line_segment([end - tick, end + tick], Stroke::new(2.0, ACCENT));
    }
    render_label(ui, id, &measurement_text(m), a.lerp(b, 0.5), window);
}

/// The rectangle of picture pixels in window points.
fn scaled(r: &PixelRect, unit: f32) -> Rect {
    Rect::from_min_size(
        pos2(r.x as f32, r.y as f32) * unit,
        vec2(r.width as f32, r.height as f32) * unit,
    )
}

/// A rectangle: a tinted fill, the outline and a cross; the label below (above when there is no room).
fn render_rectangle(ui: &mut Ui, m: &RulerMeasurement, id: &str, unit: f32, window: Rect) {
    let rect = scaled(&m.bounds, unit);
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(62, 131, 242, 28));
    ui.painter()
        .rect_stroke(rect, 0.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    let c = rect.center();
    ui.painter().line_segment(
        [c - vec2(10.0, 0.0), c + vec2(10.0, 0.0)],
        Stroke::new(2.0, ACCENT),
    );
    ui.painter().line_segment(
        [c - vec2(0.0, 10.0), c + vec2(0.0, 10.0)],
        Stroke::new(2.0, ACCENT),
    );
    // Below the rectangle when the capsule fits, else above it
    // Capsule height plus its gap must fit under the rectangle
    let room = rect.bottom() + 10.0 + 23.0 <= window.bottom();
    // Pick the side that has room
    let y = if room {
        rect.bottom() + 21.5
    } else {
        rect.top() - 21.5
    };
    render_label(ui, id, &measurement_text(m), pos2(c.x, y), window);
}

/// One measurement of either kind.
fn render_measurement(ui: &mut Ui, m: &RulerMeasurement, id: &str, unit: f32, window: Rect) {
    // A rectangle and a line look different
    match m.kind {
        MeasurementKind::Rectangle => render_rectangle(ui, m, id, unit, window),
        MeasurementKind::Line => render_line(ui, m, id, unit, window),
    }
}

/// The rectangle being dragged: a dashed outline over a faint tint.
fn render_drag(ui: &mut Ui, drag: &PixelRect, unit: f32) {
    // The drag rectangle is tinted, dashed and exposed to accessibility
    let rect = scaled(drag, unit);
    ui.painter()
        .rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(62, 131, 242, 23));
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    ui.painter()
        .extend(Shape::dashed_line(&corners, Stroke::new(1.0, ACCENT), 5.0, 4.0));
    let node = ui.interact(rect, ui.scope_id().with("ruler-drag"), Sense::hover());
    a11y::annotate(ui.ctx(), &node, "ruler-drag");
}

/// The drag rectangle, when one runs; otherwise the hover line.
fn render_live(ui: &mut Ui, view: &RulerView, unit: f32, window: Rect) {
    // A drag shows its rectangle, otherwise the hover line shows
    if let Some(drag) = &view.drag {
        render_drag(ui, drag, unit);
    } else if let Some(hover) = &view.hover {
        render_measurement(ui, hover, "ruler-hover", unit, window);
    }
}

/// Where the pill sits: next to the pointer, flipped to the other side near the edges (Original: `DrawStatus`).
fn pill_centre(p: (f32, f32), window: Rect) -> Pos2 {
    // Flip horizontally near the right edge
    let x = if p.0 + 76.0 > window.right() {
        p.0 - 76.0
    } else {
        p.0 + 76.0
    };
    // Flip vertically near the bottom edge
    let y = if p.1 + 39.0 > window.bottom() {
        p.1 - 27.5
    } else {
        p.1 + 27.5
    };
    pos2(x, y)
}

/// The tolerance pill, while there is one.
fn render_pill(ui: &mut Ui, draw: &Draw<'_>, window: Rect) {
    // The pill needs both text and a pointer
    let (Some(text), Some(p)) = (draw.pill, draw.pointer) else {
        return;
    };
    render_label(ui, "ruler-pill", text, pill_centre(p, window), window);
}

/// The measurements, the live one and the pill.
fn render_view(ui: &mut Ui, draw: &Draw<'_>, view: &RulerView, window: Rect) {
    // Placed measurements first, oldest first
    for (n, m) in view.measurements.iter().enumerate() {
        render_measurement(ui, m, &format!("ruler-m-{n}"), draw.unit, window);
    }
    render_live(ui, view, draw.unit, window);
    render_pill(ui, draw, window);
}

/// The view, once there is one.
fn render_view_part(ui: &mut Ui, draw: &Draw<'_>, window: Rect) {
    // Nothing is drawn before the first view
    if let Some(view) = draw.view {
        render_view(ui, draw, view, window);
    }
}

/// Draws the window and returns what the user did.
pub fn show_ruler(ui: &mut Ui, draw: &Draw<'_>) -> Vec<RulerAction> {
    // The whole window, not the margin-inset area of the panel
    let rect = ui.ctx().content_rect();
    ui.set_clip_rect(rect);
    let root = ui.interact(rect, ui.scope_id().with("s-tool-24"), Sense::click_and_drag());
    a11y::annotate(ui.ctx(), &root, "s-tool-24");
    let canvas = ui.interact(rect, ui.scope_id().with("ruler-canvas"), Sense::hover());
    a11y::annotate(ui.ctx(), &canvas, "ruler-canvas");
    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    render_frame(ui, draw, rect);
    render_view_part(ui, draw, rect);
    read_input(ui)
}
