//! The image canvas surface: a picture over a transparency checkerboard at a pan and zoom, filling the space it is given.
//!
//! Original: the `EditorCanvas` element of the editor (`$TS packages/ui-dom/src/editor/canvas/editor-canvas.tsx`).
//! It only paints and reports pointer input; the viewport math and the editing decisions live with the caller.

use crate::a11y;
use crate::theme::Theme;
use egui::{Color32, Pos2, Rect, Response, Sense, TextureHandle, Ui, Vec2, WidgetInfo, accesskit};

/// Side of a marker square in logical pixels.
pub const MARKER_SIZE: f32 = 10.0;

/// Side of one checkerboard cell in logical pixels.
pub const CHECKER_CELL: f32 = 8.0;

/// What the canvas shows.
pub struct ImageCanvasSpec<'a> {
    /// The picture's texture; `None` draws only the background.
    pub texture: Option<&'a TextureHandle>,
    /// The picture's size in image pixels.
    pub image_size: Vec2,
    /// Logical pixels per image pixel.
    pub zoom: f32,
    /// Where the picture's top-left corner is, relative to the canvas's top-left corner.
    pub offset: Vec2,
    /// Square markers (selection handles) at canvas-relative positions, drawn at a constant on-screen size.
    pub markers: &'a [Pos2],
    /// The accessible name.
    pub label: &'a str,
}

/// What the canvas reports.
pub struct ImageCanvasOut {
    /// Click, drag and hover of the canvas.
    pub response: Response,
    /// The canvas rectangle on screen.
    pub rect: Rect,
}

/// Where the picture lies on screen.
#[must_use]
pub fn image_screen_rect(origin: Pos2, offset: Vec2, zoom: f32, image_size: Vec2) -> Rect {
    Rect::from_min_size(origin + offset, image_size * zoom)
}

/// `rect` with its corner and its size on whole device pixels. A half-pixel position or size (centring on a 150 % display)
/// would make the GPU resample the picture and blur it (`$TS editor-canvas.tsx`: `snap`).
#[must_use]
pub fn snap_to_device(rect: Rect, pixels_per_point: f32) -> Rect {
    // One value on the device grid
    let snap = |value: f32| (value * pixels_per_point).round() / pixels_per_point;
    Rect::from_min_size(
        Pos2::new(snap(rect.min.x), snap(rect.min.y)),
        Vec2::new(snap(rect.width()), snap(rect.height())),
    )
}

/// The checkerboard cells inside `area`, each with whether it takes the second colour; edge cells are clipped.
#[must_use]
pub fn checker_cells(area: Rect) -> Vec<(Rect, bool)> {
    let mut cells = Vec::new();
    // An empty or inverted area has no cells
    if area.width() <= 0.0 || area.height() <= 0.0 {
        return cells;
    }
    let columns = (area.width() / CHECKER_CELL).ceil() as u32;
    let rows = (area.height() / CHECKER_CELL).ceil() as u32;
    // Row by row, columns alternate and each row starts on the other colour
    for row in 0..rows {
        for column in 0..columns {
            let min = area.min + Vec2::new(column as f32, row as f32) * CHECKER_CELL;
            let cell = Rect::from_min_size(min, Vec2::splat(CHECKER_CELL)).intersect(area);
            cells.push((cell, (row + column) % 2 == 1));
        }
    }
    cells
}

/// The colour of a checkerboard cell.
fn get_checker_color(theme: &Theme, second: bool) -> Color32 {
    let palette = theme.palette();
    // The second colour alternates with the first
    if second {
        palette.checker_b
    } else {
        palette.checker_a
    }
}

/// Paints the whole texture into `target`.
fn render_picture(painter: &egui::Painter, texture: &TextureHandle, target: Rect) {
    painter.image(
        texture.id(),
        target,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// Side of one grid cell of the dotted surface in logical pixels.
pub const DOT_CELL: f32 = 20.0;

/// Paints one small dot in the middle of each grid cell of `area`.
fn render_dots(painter: &egui::Painter, area: Rect, color: Color32) {
    let columns = (area.width() / DOT_CELL).floor() as u32;
    let rows = (area.height() / DOT_CELL).floor() as u32;
    // Row by row, one dot per column
    for row in 0..=rows {
        for column in 0..=columns {
            let at = area.min + Vec2::new(column as f32, row as f32) * DOT_CELL;
            painter.circle_filled(at, 0.8, color);
        }
    }
}

/// Draws the canvas over all the space left and returns its response.
pub fn image_canvas(ui: &mut Ui, theme: &Theme, id: &str, spec: &ImageCanvasSpec<'_>) -> ImageCanvasOut {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Canvas, true, spec.label));
    let painter = ui.painter_at(rect);
    let palette = theme.palette();
    // 1. The surface around the picture
    painter.rect_filled(rect, 0.0, palette.bg_inset);
    // A dotted grid on the surface, one dot per cell
    render_dots(&painter, rect, palette.border);
    let image = image_screen_rect(rect.min, spec.offset, spec.zoom, spec.image_size).intersect(rect);
    // 2. The checkerboard under the visible part of the picture
    for (cell, second) in checker_cells(image) {
        painter.rect_filled(cell, 0.0, get_checker_color(theme, second));
    }
    // 3. The picture itself
    if let Some(texture) = spec.texture {
        render_picture(
            &painter,
            texture,
            snap_to_device(
                image_screen_rect(rect.min, spec.offset, spec.zoom, spec.image_size),
                ui.ctx().pixels_per_point(),
            ),
        );
    }
    // 4. Handles on top, white with an accent outline
    for marker in spec.markers {
        let square = Rect::from_center_size(rect.min + marker.to_vec2(), Vec2::splat(MARKER_SIZE));
        painter.rect_filled(square, 0.0, Color32::WHITE);
        painter.rect_stroke(
            square,
            0.0,
            egui::Stroke::new(1.0, theme.accent.start),
            egui::StrokeKind::Inside,
        );
    }
    a11y::annotate(ui.ctx(), &response, id);
    ImageCanvasOut { response, rect }
}
