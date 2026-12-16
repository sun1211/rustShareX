//! The accent gradient of the design: `--sx-accent-gradient: linear-gradient(135deg, var(--sx-accent), var(--sx-accent-end))`
//! (`docs/design/v2/sharex-design.html:46`), used by primary buttons, checked boxes, switches, slider fills, progress fills,
//! capsules, accent badges and the hovered menu row.
//!
//! egui fills shapes with one colour. The shape is tessellated here (so its edge keeps egui's anti-aliasing) and every vertex
//! is given the colour CSS would compute at that point. CSS interpolates the two colours linearly in sRGB along the gradient
//! line, and the colour is constant across lines perpendicular to it, so a per-vertex colour is exact for a triangle mesh.

use egui::epaint::{Mesh, RectShape, Tessellator};
use egui::{Color32, Context, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind};

/// Where along the 135° gradient line of `rect` the point `p` lies, 0 at the top-left corner and 1 at the bottom-right.
///
/// For a box of `w` x `h` the CSS gradient line of 135° has length `(w + h) * sin 45°`; projecting `p` onto it gives
/// `((x - left) + (y - top)) / (w + h)`.
pub fn get_gradient_t(rect: Rect, p: Pos2) -> f32 {
    let span = rect.width() + rect.height();
    // A zero-size box has no line: show the start colour
    if span <= 0.0 {
        return 0.0;
    }
    (((p.x - rect.left()) + (p.y - rect.top())) / span).clamp(0.0, 1.0)
}

/// The colour at `t` between `start` and `end` (per-channel linear interpolation in sRGB, like CSS).
pub fn get_gradient_color(start: Color32, end: Color32, t: f32) -> Color32 {
    // `lerp_to_gamma` interpolates the gamma-encoded bytes, which is CSS's default
    start.lerp_to_gamma(end, t)
}

/// The shape of `rect` with the corner `radius`, filled with the accent gradient from `start` (top-left) to `end`
/// (bottom-right).
pub fn gradient_rect(ctx: &Context, rect: Rect, radius: f32, start: Color32, end: Color32) -> Shape {
    // Tessellate a white rectangle exactly as egui would paint it, feathered edge included
    let options = ctx.tessellation_options(Clone::clone);
    let mut tessellator = Tessellator::new(ctx.pixels_per_point(), options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    let fill = RectShape::new(
        rect,
        CornerRadius::same(radius.round().clamp(0.0, 255.0) as u8),
        Color32::WHITE,
        Stroke::NONE,
        StrokeKind::Inside,
    );
    tessellator.tessellate_rect(&fill, &mut mesh);
    // Recolour every vertex; the feathered edge vertices keep their transparency
    for vertex in &mut mesh.vertices {
        let ink = get_gradient_color(start, end, get_gradient_t(rect, vertex.pos));
        vertex.color = ink.gamma_multiply(f32::from(vertex.color.a()) / 255.0);
    }
    Shape::mesh(mesh)
}

/// Paints the background of a control: the accent gradient when the look has one, else the flat `fill`. The border is drawn
/// by the caller.
pub fn render_fill(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    gradient: Option<(Color32, Color32)>,
) {
    // One call per case: a gradient mesh, or a flat rounded rectangle
    match gradient {
        Some((start, end)) => {
            painter.add(gradient_rect(painter.ctx(), rect, radius, start, end));
        }
        None => {
            painter.rect_filled(rect, radius, fill);
        }
    }
}

/// The cells per side of the glow's mesh: the gradient is smooth, so a coarse grid shows no steps.
const GLOW_CELLS: usize = 24;

/// The opacity of a radial glow at the point `p` of `rect`: `strength` at the top-left corner, falling in a straight line to
/// nothing where the distance, measured in ellipse radii (`rx` of the width, `ry` of the height) reaches `reach` (CSS
/// `radial-gradient(rx ry at 0% 0%, colour strength, transparent reach)`).
pub fn get_glow_alpha(rect: Rect, p: Pos2, radii: (f32, f32), reach: f32, strength: f32) -> f32 {
    // The distance in units of the ellipse's radii
    let dx = (p.x - rect.left()) / (rect.width() * radii.0).max(1.0);
    let dy = (p.y - rect.top()) / (rect.height() * radii.1).max(1.0);
    let t = (dx * dx + dy * dy).sqrt();
    // Linear fall-off to nothing at `reach`
    (strength * (1.0 - t / reach)).clamp(0.0, strength)
}

/// A mesh that paints `color` over `rect` as a glow from its top-left corner (see [`get_glow_alpha`]).
pub fn glow_mesh(rect: Rect, color: Color32, radii: (f32, f32), reach: f32, strength: f32) -> Shape {
    let mut mesh = Mesh::default();
    // One vertex per grid point, its alpha from the glow
    for row in 0..=GLOW_CELLS {
        for column in 0..=GLOW_CELLS {
            let pos = Pos2::new(
                rect.left() + rect.width() * column as f32 / GLOW_CELLS as f32,
                rect.top() + rect.height() * row as f32 / GLOW_CELLS as f32,
            );
            let alpha = get_glow_alpha(rect, pos, radii, reach, strength);
            mesh.colored_vertex(pos, color.gamma_multiply(alpha));
        }
    }
    // Two triangles per cell
    let stride = GLOW_CELLS as u32 + 1;
    // One round per row of cells, then one per cell in it
    for row in 0..GLOW_CELLS as u32 {
        for column in 0..GLOW_CELLS as u32 {
            let i = row * stride + column;
            mesh.add_triangle(i, i + 1, i + stride);
            mesh.add_triangle(i + 1, i + stride + 1, i + stride);
        }
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    /// Covers: [F-GRADIENT] the 135° line runs from the top-left corner (0) to the bottom-right corner (1), and a point on
    /// the other diagonal is in the middle, as in CSS.
    #[test]
    fn t_runs_along_the_135_degree_line() {
        let rect = Rect::from_min_max(Pos2::new(10.0, 20.0), Pos2::new(110.0, 60.0));
        assert_eq!(get_gradient_t(rect, rect.left_top()), 0.0);
        assert_eq!(get_gradient_t(rect, rect.right_bottom()), 1.0);
        // The top-right and bottom-left corners are on the same perpendicular, so they share a colour
        let top_right = get_gradient_t(rect, rect.right_top());
        let bottom_left = get_gradient_t(rect, rect.left_bottom());
        assert!((top_right - 100.0 / 140.0).abs() < 1e-6, "{top_right}");
        assert!((bottom_left - 40.0 / 140.0).abs() < 1e-6, "{bottom_left}");
        // A box without area has no gradient line
        assert_eq!(
            get_gradient_t(Rect::from_min_size(Pos2::ZERO, egui::Vec2::ZERO), Pos2::ZERO),
            0.0
        );
    }

    /// Covers: [F-GRADIENT] the ends of the gradient are the two colours and the middle is the per-channel mean.
    #[test]
    fn colours_interpolate_in_srgb() {
        let (a, b) = (Color32::from_rgb(9, 170, 255), Color32::from_rgb(8, 153, 230));
        assert_eq!(get_gradient_color(a, b, 0.0), a);
        assert_eq!(get_gradient_color(a, b, 1.0), b);
        let mid = get_gradient_color(a, b, 0.5);
        // 9→8, 170→153, 255→230 at one half (rounded)
        assert!((i16::from(mid.r()) - 9).abs() <= 1, "{mid:?}");
        assert!((i16::from(mid.g()) - 162).abs() <= 1, "{mid:?}");
        assert!((i16::from(mid.b()) - 243).abs() <= 1, "{mid:?}");
    }

    /// Covers: [F-GRADIENT] the painted mesh really is a gradient: the opaque vertex nearest the top-left corner has the start
    /// colour, the one nearest the bottom-right the end colour, and the feathered edge is transparent, not coloured.
    #[test]
    fn the_mesh_runs_from_start_to_end_with_a_soft_edge() {
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::new(5.0, 5.0), egui::Vec2::new(120.0, 34.0));
        let (start, end) = (Color32::from_rgb(9, 170, 255), Color32::from_rgb(8, 153, 230));
        // The gradient comes back as a mesh with one colour per vertex
        let Shape::Mesh(mesh) = gradient_rect(&ctx, rect, 6.0, start, end) else {
            panic!("a gradient is a mesh");
        };
        let opaque: Vec<_> = mesh.vertices.iter().filter(|v| v.color.a() == 255).collect();
        assert!(!opaque.is_empty());
        // The opaque vertex closest to a point
        let near = |target: Pos2| {
            opaque
                .iter()
                .min_by(|a, b| a.pos.distance(target).total_cmp(&b.pos.distance(target)))
                .unwrap()
        };
        // Within a few points of the corners, so within a few percent of the end colours
        let first = near(rect.left_top());
        let last = near(rect.right_bottom());
        assert!(first.color.g().abs_diff(start.g()) <= 3, "{:?}", first.color);
        assert!(last.color.g().abs_diff(end.g()) <= 3, "{:?}", last.color);
        // egui feathers the outer ring: some vertices are transparent
        assert!(mesh.vertices.iter().any(|v| v.color.a() == 0));
        // The colour changes across the box: the first and last differ
        assert_ne!(first.color, last.color);
    }

    /// Covers: [F-GRADIENT] `render_fill` puts a mesh in the paint list for a gradient and a plain rectangle otherwise.
    #[test]
    fn render_fill_chooses_mesh_or_rect() {
        let ctx = Context::default();
        let rect = Rect::from_min_size(Pos2::new(5.0, 5.0), egui::Vec2::new(80.0, 28.0));
        let (start, end) = (Color32::from_rgb(9, 170, 255), Color32::from_rgb(8, 153, 230));
        // Paint both ways in one frame and read the shapes back from the frame output
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            render_fill(&painter, rect, 6.0, Color32::RED, Some((start, end)));
            render_fill(&painter, rect, 6.0, Color32::RED, None);
        });
        // egui insists that texture deltas are applied or cleared before they are dropped
        output.textures_delta.clear();
        // Only the two shapes of this test are in the list
        let kinds: Vec<bool> = output
            .shapes
            .iter()
            .map(|clipped| matches!(clipped.shape, Shape::Mesh(_)))
            .collect();
        // First the gradient mesh, then the flat rect
        assert_eq!(kinds, vec![true, false]);
    }
}
