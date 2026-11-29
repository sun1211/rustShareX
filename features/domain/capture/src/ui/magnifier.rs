//! The magnifier: the enlarged pixels as a nearest-neighbour texture (a disc or a square) with its grid on top.
//!
//! Original: `RegionCaptureForm.DrawMagnifier`. Ported from: `$TS` `draw.ts` `drawMagnifier` (`imageSmoothingEnabled = false`,
//! arc clip, grid 30 % black, black then white centre outline). The texture is made once per size and filled again.

use super::paint::Surface;
use crate::overlay::draw::LocalRect;
use egui::{
    Color32, ColorImage, Mesh, Pos2, Rect, Shape, TextureHandle, TextureOptions, epaint::Vertex, pos2,
};
use sx_capture_math::RgbaImage;
use sx_capture_math::magnifier::MagnifierGridLayout;

/// Segments of the disc's outline.
const DISC_SEGMENTS: usize = 64;

/// The magnifier's texture, kept between paints.
#[derive(Default)]
pub struct MagnifierTexture {
    handle: Option<TextureHandle>,
}

impl MagnifierTexture {
    /// Uploads `block` (replacing the previous pixels) and returns the texture.
    fn upload(&mut self, ctx: &egui::Context, block: &RgbaImage) -> TextureHandle {
        // Reuse the texture when it exists so a moving pointer does not allocate one per frame
        let image = ColorImage::from_rgba_unmultiplied([block.width, block.height], &block.data);
        // Replace the pixels of the existing texture or create it the first time
        let handle = match self.handle.take() {
            Some(h) => render_update(h, image),
            None => ctx.load_texture("sx-region-magnifier", image, TextureOptions::NEAREST),
        };
        self.handle = Some(handle.clone());
        handle
    }
}

/// Puts new pixels into an existing texture.
fn render_update(mut handle: TextureHandle, image: ColorImage) -> TextureHandle {
    handle.set(image, TextureOptions::NEAREST);
    handle
}

/// Paints the magnifier box and its grid.
pub fn render_magnifier(
    surface: &Surface<'_>,
    texture: &mut MagnifierTexture,
    rect: &LocalRect,
    circle: bool,
    block: &RgbaImage,
    grid: &MagnifierGridLayout,
) {
    let tex = texture.upload(surface.painter.ctx(), block);
    let boxed = surface.rect(rect);
    // A disc or the square box
    if circle {
        render_disc(surface, &tex, boxed);
    } else {
        render_square(surface, &tex, boxed);
    }
    // The grid of a disc stops at its edge
    let clip = circle.then(|| (boxed.center(), boxed.width() / 2.0));
    render_grid(surface, grid, clip);
}

/// The enlarged pixels in the whole box.
fn render_square(surface: &Surface<'_>, tex: &TextureHandle, boxed: Rect) {
    surface.painter.image(
        tex.id(),
        boxed,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// The enlarged pixels clipped to the box's inscribed disc: a triangle fan whose texture coordinates follow the corners.
fn render_disc(surface: &Surface<'_>, tex: &TextureHandle, boxed: Rect) {
    let center = boxed.center();
    let radius = boxed.width() / 2.0;
    let vertex = |p: Pos2| Vertex {
        pos: p,
        uv: pos2(
            (p.x - boxed.min.x) / boxed.width(),
            (p.y - boxed.min.y) / boxed.height(),
        ),
        color: Color32::WHITE,
    };
    let mut mesh = Mesh::with_texture(tex.id());
    mesh.vertices.push(vertex(center));
    // The rim, one vertex per step
    for step in 0..=DISC_SEGMENTS {
        let angle = std::f32::consts::TAU * step as f32 / DISC_SEGMENTS as f32;
        mesh.vertices
            .push(vertex(center + egui::vec2(angle.cos(), angle.sin()) * radius));
    }
    // One triangle per rim step
    for step in 0..DISC_SEGMENTS as u32 {
        mesh.indices.extend_from_slice(&[0, step + 1, step + 2]);
    }
    surface.painter.add(Shape::mesh(mesh));
}

/// Grid lines (30 % black), then the centre pixel's black and white outlines.
fn render_grid(surface: &Surface<'_>, grid: &MagnifierGridLayout, clip: Option<(Pos2, f32)>) {
    fill_all(surface, &grid.grid_lines, Color32::from_black_alpha(77), clip);
    fill_all(surface, &grid.black_outline, Color32::BLACK, None);
    fill_all(surface, &grid.white_outline, Color32::WHITE, None);
}

/// Fills every rectangle with one colour, cut to the disc `clip` (centre, radius) when there is one.
fn fill_all(
    surface: &Surface<'_>,
    rects: &[sx_geometry::Rect<sx_geometry::Image>],
    color: Color32,
    clip: Option<(Pos2, f32)>,
) {
    // Each rectangle is clipped and filled on its own
    for r in rects {
        let rect = surface.rect(r);
        // Without a disc the whole rectangle is drawn; with one only the part inside it
        let shown = clip.map_or(Some(rect), |(center, radius)| clip_to_disc(rect, center, radius));
        // Only the visible part is painted
        if let Some(rect) = shown {
            surface.painter.rect_filled(rect, 0.0, color);
        }
    }
}

/// The part of a thin grid line inside the disc, or `None` when the line misses it.
fn clip_to_disc(rect: Rect, center: Pos2, radius: f32) -> Option<Rect> {
    let mid = rect.center();
    // A wide line runs along x, a tall one along y; the chord at the line's own offset bounds its length
    let (offset, along) = if rect.width() >= rect.height() {
        ((mid.y - center.y).abs(), true)
    } else {
        ((mid.x - center.x).abs(), false)
    };
    // A line at or beyond the radius does not touch the disc
    if offset >= radius {
        return None;
    }
    let half = (radius * radius - offset * offset).sqrt();
    // A line at or beyond the radius does not touch the disc
    let (lo, hi) = if along {
        (
            (center.x - half).max(rect.min.x),
            (center.x + half).min(rect.max.x),
        )
    } else {
        (
            (center.y - half).max(rect.min.y),
            (center.y + half).min(rect.max.y),
        )
    };
    // A chord that ends before the line starts leaves nothing
    if lo >= hi {
        return None;
    }
    // A chord that ends before the line starts leaves nothing
    Some(if along {
        Rect::from_min_max(pos2(lo, rect.min.y), pos2(hi, rect.max.y))
    } else {
        Rect::from_min_max(pos2(rect.min.x, lo), pos2(rect.max.x, hi))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-RGN-09] the magnifier grid never leaves the disc
    #[test]
    fn grid_lines_are_cut_to_the_disc() {
        let center = pos2(50.0, 50.0);
        // A horizontal line through the centre is cut to the diameter
        let through = Rect::from_min_max(pos2(0.0, 50.0), pos2(100.0, 51.0));
        let cut = clip_to_disc(through, center, 25.0).unwrap();
        assert!((cut.min.x - 25.0).abs() < 0.01 && (cut.max.x - 75.0).abs() < 0.01);
        // A vertical line off to the side is shortened by its chord
        let side = Rect::from_min_max(pos2(70.0, 0.0), pos2(71.0, 100.0));
        let cut = clip_to_disc(side, center, 25.0).unwrap();
        assert!(cut.min.y > 30.0 && cut.max.y < 70.0);
        // A line outside the disc disappears
        let outside = Rect::from_min_max(pos2(80.0, 0.0), pos2(81.0, 100.0));
        assert!(clip_to_disc(outside, center, 25.0).is_none());
    }
}
