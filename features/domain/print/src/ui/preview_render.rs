//! Drawing of the print preview window (S-COM-07a). Every branch is one `render_*` call (convention §8).

use super::preview_model::{PreviewAction, PreviewView};
use super::widgets::{Look, render_button, render_text};
use crate::device::PageOp;
use egui::{Color32, Mesh, Rect, Shape, TextureHandle, Ui, Vec2, pos2, vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, icon_button};

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a PreviewView,
    /// The decoded image.
    pub texture: Option<&'a TextureHandle>,
}

/// The state of the drawing while the operations run.
#[derive(Clone, Copy)]
struct Pen {
    clip: Rect,
    origin: Vec2,
    turned: bool,
}

/// The canvas with the page painted by its operations.
fn render_canvas(ui: &mut Ui, draw: &Draw<'_>) {
    let (w, h) = draw.view.canvas;
    // The page shrinks to fit the room, never grows
    let room = ui.available_size();
    let scale = ((room.x / w as f32).min(room.y / h as f32)).clamp(0.05, 1.0);
    let (rect, response) =
        ui.allocate_exact_size(vec2(w as f32 * scale, h as f32 * scale), egui::Sense::hover());
    a11y::annotate(ui.ctx(), &response, "s-pp-canvas");
    paint_ops(ui, rect, scale, &draw.view.ops, draw.texture);
}

/// Runs the operations over the canvas rectangle.
fn paint_ops(ui: &Ui, canvas: Rect, scale: f32, ops: &[PageOp], texture: Option<&TextureHandle>) {
    let mut pen = Pen {
        clip: canvas,
        origin: canvas.min.to_vec2(),
        turned: false,
    };
    let (mut stack, mut path) = (Vec::new(), canvas);
    // every paint op of the page
    for op in ops {
        // one paint call per op kind
        match op {
            PageOp::FillRect(x, y, w, h) => paint_fill(ui, canvas, scale, (*x, *y, *w, *h)),
            PageOp::Save => stack.push(pen),
            PageOp::Restore => pen = stack.pop().unwrap_or(pen),
            PageOp::BeginPath => path = canvas,
            PageOp::Rect(x, y, w, h) => path = page_rect(canvas, scale, (*x, *y, *w, *h)),
            PageOp::Clip => pen.clip = pen.clip.intersect(path),
            PageOp::Scale(_) => {}
            PageOp::Translate(x, y) => pen.origin += vec2(*x as f32 * scale, *y as f32 * scale),
            PageOp::Rotate(_) => pen.turned = true,
            PageOp::DrawImage(x, y, w, h) => paint_image(ui, &pen, scale, texture, (*x, *y, *w, *h)),
        }
    }
}

/// A rectangle of the page in canvas points.
fn page_rect(canvas: Rect, scale: f32, (x, y, w, h): (f64, f64, f64, f64)) -> Rect {
    Rect::from_min_size(
        canvas.min + vec2(x as f32, y as f32) * scale,
        vec2(w as f32, h as f32) * scale,
    )
}

/// White paper.
fn paint_fill(ui: &Ui, canvas: Rect, scale: f32, r: (f64, f64, f64, f64)) {
    ui.painter_at(canvas)
        .rect_filled(page_rect(canvas, scale, r), 0.0, Color32::WHITE);
}

/// The image into its rectangle, clipped, turned a quarter when the page says so.
fn paint_image(
    ui: &Ui,
    pen: &Pen,
    scale: f32,
    texture: Option<&TextureHandle>,
    (x, y, w, h): (f64, f64, f64, f64),
) {
    // Without a decoded picture only the paper shows
    let Some(tex) = texture else {
        return;
    };
    let min = (pen.origin + vec2(x as f32 * scale, y as f32 * scale)).to_pos2();
    let rect = Rect::from_min_size(min, vec2(w as f32 * scale, h as f32 * scale));
    let mut mesh = Mesh::with_texture(tex.id());
    mesh.add_rect_with_uv(
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    // The quarter turn is about the translated origin
    if pen.turned {
        mesh.rotate(
            egui::emath::Rot2::from_angle(std::f32::consts::FRAC_PI_2),
            pen.origin.to_pos2(),
        );
    }
    ui.painter().with_clip_rect(pen.clip).add(Shape::mesh(mesh));
}

/// A disabled arrow of the one-page pager.
fn render_arrow(ui: &mut Ui, draw: &Draw<'_>, id: &str, icon: Icon, label: &str) {
    let spec = IconButtonSpec {
        id,
        icon,
        label,
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: false,
    };
    icon_button(ui, draw.look.theme, &spec);
}

/// The footer: pager, Close and Print.
fn render_footer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<PreviewAction>) {
    // The paging arrows and the buttons
    ui.horizontal(|ui| {
        render_arrow(
            ui,
            draw,
            "s-pp-previous",
            Icon::ChevronLeft,
            &draw.look.i18n.tr("print-previous"),
        );
        render_text(ui, &draw.look, "s-pp-page", "1 / 1");
        render_arrow(
            ui,
            draw,
            "s-pp-next",
            Icon::ChevronRight,
            &draw.look.i18n.tr("print-next"),
        );
        let close = draw.look.i18n.tr("print-close");
        render_button(
            ui,
            &draw.look,
            out,
            "s-pp-close",
            &close,
            PreviewAction::Close,
            false,
            true,
        );
        let print = draw.look.i18n.tr("print-print");
        render_button(
            ui,
            &draw.look,
            out,
            "s-pp-print",
            &print,
            PreviewAction::Print,
            true,
            true,
        );
    });
}

/// The whole window; returns what the user asked for.
pub fn show_preview(ui: &mut Ui, draw: &Draw<'_>) -> Vec<PreviewAction> {
    let mut out = Vec::new();
    // The footer keeps its room, the page takes the rest
    ui.allocate_ui(
        vec2(ui.available_width(), (ui.available_height() - 40.0).max(60.0)),
        |ui| render_canvas(ui, draw),
    );
    render_footer(ui, draw, &mut out);
    out
}
