//! Paints the overlay's operation list with egui. Every `Op` is one `render_*` call (convention §8); the picture itself was
//! decided by `overlay::draw::build_scene`.
//!
//! Original: `RegionCaptureForm.Draw` (GDI+). Ported from: `$TS` `region-overlay/draw.ts` canvas calls.

use super::magnifier::{MagnifierTexture, render_magnifier};
use crate::overlay::draw::{Color, LocalRect, Op};
use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, TextureHandle, Vec2, pos2, vec2};

/// Where and how big the overlay paints.
pub struct Surface<'a> {
    /// The window's painter.
    pub painter: &'a Painter,
    /// Top-left of the window's content, in points.
    pub origin: Pos2,
    /// Overlay pixels per point (the display's own scale factor).
    pub scale: f32,
    /// The frozen frame of this display.
    pub frame: Option<&'a TextureHandle>,
}

impl Surface<'_> {
    /// An overlay-pixel rectangle in window points.
    pub fn rect(&self, r: &LocalRect) -> Rect {
        Rect::from_min_size(
            self.origin + vec2(r.x as f32, r.y as f32) / self.scale,
            vec2(r.width as f32, r.height as f32) / self.scale,
        )
    }

    /// An overlay-pixel length in points.
    pub fn len(&self, v: f64) -> f32 {
        v as f32 / self.scale
    }
}

/// A drawing colour as egui's.
pub fn color32(c: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, (c.a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Paints every operation in order.
pub fn render_ops(surface: &Surface<'_>, magnifier: &mut MagnifierTexture, ops: &[Op]) {
    // One call per operation kind
    for op in ops {
        // One render helper per drawing operation
        match op {
            Op::Frame => render_frame(surface),
            Op::Fill { rect, color } => render_fill(surface, rect, *color),
            Op::Clear { rect } => render_clear(surface, rect),
            Op::CutOut { src, dst } => render_cut_out(surface, src, dst),
            Op::Stroke { rect, color, width } => render_stroke(surface, rect, *color, *width),
            Op::Lines {
                segments,
                color,
                width,
            } => render_lines(surface, segments, *color, *width),
            Op::Text {
                text,
                x,
                y,
                size,
                color,
            } => render_text(surface, text, (*x, *y), *size, *color),
            Op::Magnifier {
                rect,
                circle,
                block,
                grid,
            } => {
                render_magnifier(surface, magnifier, rect, *circle, block, grid);
            }
        }
    }
}

/// The frozen frame over the whole window.
fn render_frame(surface: &Surface<'_>) {
    // No frame decoded yet: the window stays dark
    let Some(tex) = surface.frame else {
        return;
    };
    let full = Rect::from_min_size(surface.origin, tex_points(surface, tex));
    surface.painter.image(
        tex.id(),
        full,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// The frame's size in points: its pixels over the display's factor.
fn tex_points(surface: &Surface<'_>, tex: &TextureHandle) -> Vec2 {
    let [w, h] = tex.size();
    vec2(w as f32, h as f32) / surface.scale
}

/// A filled rectangle (alpha blends over what is below).
fn render_fill(surface: &Surface<'_>, rect: &LocalRect, color: Color) {
    surface
        .painter
        .rect_filled(surface.rect(rect), 0.0, color32(color));
}

/// Live selection cut-outs need a transparent hole; the live overlay is Windows only (TODO(windows): live mode), so a frozen
/// overlay never emits one.
fn render_clear(_surface: &Surface<'_>, _rect: &LocalRect) {}

/// The part `src` of the frame (frame pixels) drawn un-dimmed at `dst`.
fn render_cut_out(surface: &Surface<'_>, src: &LocalRect, dst: &LocalRect) {
    // Copy the selected part of the frame texture, so the selection shows undimmed
    // Without a frame texture there is nothing to cut out
    let Some(tex) = surface.frame else {
        // Nothing to draw
        return;
    };
    let [w, h] = tex.size();
    let (w, h) = (w as f32, h as f32);
    let uv = Rect::from_min_max(
        pos2(src.x as f32 / w, src.y as f32 / h),
        pos2((src.x + src.width) as f32 / w, (src.y + src.height) as f32 / h),
    );
    surface
        .painter
        .image(tex.id(), surface.rect(dst), uv, Color32::WHITE);
}

/// A rectangle outline centred on its edge.
fn render_stroke(surface: &Surface<'_>, rect: &LocalRect, color: Color, width: f64) {
    surface.painter.rect_stroke(
        surface.rect(rect),
        0.0,
        Stroke::new(surface.len(width), color32(color)),
        StrokeKind::Middle,
    );
}

/// Line segments `[x0, y0, x1, y1]`.
fn render_lines(surface: &Surface<'_>, segments: &[[f64; 4]], color: Color, width: f64) {
    // Pixel coordinates become points by the display scale
    let stroke = Stroke::new(surface.len(width), color32(color));
    // Each segment is one line
    for s in segments {
        let a = surface.origin + vec2(s[0] as f32, s[1] as f32) / surface.scale;
        let b = surface.origin + vec2(s[2] as f32, s[3] as f32) / surface.scale;
        surface.painter.line_segment([a, b], stroke);
    }
}

/// One line of HUD text with its baseline at `at.1`, in the monospace face the old overlay names (`HUD_FAMILY`).
fn render_text(surface: &Surface<'_>, text: &str, at: (f64, f64), size: f64, color: Color) {
    let pos = surface.origin + vec2(at.0 as f32, at.1 as f32) / surface.scale;
    let font = FontId::monospace(surface.len(size));
    let galley = surface
        .painter
        .layout_no_wrap(text.to_owned(), font, color32(color));
    // The old canvas `fillText` takes the baseline, egui the top of the line
    let top = pos2(pos.x, pos.y - get_baseline(&galley));
    surface.painter.galley(top, galley, color32(color));
}

/// How far below its top the letters of a one-line text stand.
fn get_baseline(galley: &egui::Galley) -> f32 {
    // An empty text has no letter to stand
    galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first().map(|glyph| row.pos.y + glyph.pos.y))
        .unwrap_or(0.0)
}
