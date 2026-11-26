//! Candidate B: `tiny-skia` (pure Rust) + `cosmic-text` for text. Everything tiny-skia lacks (blur, colour filters,
//! drop shadow) is written here: that is part of what the spike measures.

use crate::common::{Annotation, Img, arrow_polygon, blur_premul_f32, premul_px, unpremul_px};
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, fontdb};
use std::sync::Arc;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, GradientStop, IntSize, LineCap, LineJoin, LinearGradient, Mask, Paint,
    Path, PathBuilder, Pattern, Pixmap, PixmapPaint, Point, Rect, SpreadMode, Stroke, Transform,
};
use tiny_skia::PremultipliedColorU8;

/// Straight image → premultiplied pixmap (Skia's premultiply rounding).
pub fn pixmap_of(img: &Img) -> Pixmap {
    let mut data = img.data.clone();
    // Premultiply in place, four bytes per pixel
    for p in data.chunks_exact_mut(4) {
        let a = p[3];
        p[0] = premul_px(p[0], a);
        p[1] = premul_px(p[1], a);
        p[2] = premul_px(p[2], a);
    }
    Pixmap::from_vec(data, IntSize::from_wh(img.w, img.h).expect("size")).expect("pixmap")
}

/// Premultiplied pixmap → straight image.
pub fn read(p: &Pixmap) -> Img {
    let mut data = p.data().to_vec();
    // Un-premultiply in place
    for px in data.chunks_exact_mut(4) {
        let a = px[3];
        px[0] = unpremul_px(px[0], a);
        px[1] = unpremul_px(px[1], a);
        px[2] = unpremul_px(px[2], a);
    }
    Img { w: p.width(), h: p.height(), data }
}

/// Blurs a premultiplied pixmap in place (three box passes or the exact kernel, decal edges).
pub fn blur_pixmap(p: &mut Pixmap, sx: f32, sy: f32) {
    let (w, h) = (p.width(), p.height());
    let mut buf: Vec<f32> = p.data().iter().map(|v| *v as f32).collect();
    blur_premul_f32(&mut buf, w, h, sx, sy);
    // Round back to premultiplied bytes
    for (o, v) in p.data_mut().iter_mut().zip(buf) {
        *o = v.round().clamp(0.0, 255.0) as u8;
    }
}

/// Plain gaussian blur of a straight image.
pub fn blur(img: &Img, sx: f32, sy: f32) -> Img {
    let mut p = pixmap_of(img);
    blur_pixmap(&mut p, sx, sy);
    read(&p)
}

/// Shadow and glow: tint (src-in) by hand, blur by hand, composite with `draw_pixmap`.
pub fn shadow_glow(img: &Img, out: (u32, u32), at: (i32, i32), shift: (i32, i32), sigma: f32, color: (u8, u8, u8, u8)) -> Img {
    let src = pixmap_of(img);
    let mut tinted = src.clone();
    // 1. Tint: the colour (premultiplied by its alpha) scaled by the pixel's alpha, like blend(color, src-in)
    let (cr, cg, cb) = (premul_px(color.0, color.3), premul_px(color.1, color.3), premul_px(color.2, color.3));
    for px in tinted.data_mut().chunks_exact_mut(4) {
        let a = px[3];
        px[0] = premul_px(cr, a);
        px[1] = premul_px(cg, a);
        px[2] = premul_px(cb, a);
        px[3] = premul_px(color.3, a);
    }
    // 2. Blur the tinted shape
    blur_pixmap(&mut tinted, sigma, sigma);
    let mut s = Pixmap::new(out.0, out.1).expect("pixmap");
    let paint = PixmapPaint::default();
    s.draw_pixmap(at.0 + shift.0, at.1 + shift.1, tinted.as_ref(), &paint, Transform::identity(), None);
    // 3. The sharp picture on top
    s.draw_pixmap(at.0, at.1, src.as_ref(), &paint, Transform::identity(), None);
    read(&s)
}

/// Straight colour with a `$TS` byte alpha as a tiny-skia float colour.
fn col(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, (a / 255.0).clamp(0.0, 1.0)).expect("colour")
}

/// Gradient overlay with the overlay blend mode.
pub fn gradient_overlay(img: &Img, p0: (f32, f32), p1: (f32, f32), c0: (u8, u8, u8, f32), c1: (u8, u8, u8, f32)) -> Img {
    let mut s = pixmap_of(img);
    let stops = vec![GradientStop::new(0.0, col(c0.0, c0.1, c0.2, c0.3)), GradientStop::new(1.0, col(c1.0, c1.1, c1.2, c1.3))];
    // A degenerate gradient (start == end) draws nothing, as in Skia
    if let Some(shader) = LinearGradient::new(Point::from_xy(p0.0, p0.1), Point::from_xy(p1.0, p1.1), stops, SpreadMode::Pad, Transform::identity()) {
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.blend_mode = BlendMode::Overlay;
        paint.anti_alias = false;
        s.fill_rect(Rect::from_xywh(0.0, 0.0, img.w as f32, img.h as f32).expect("rect"), &paint, Transform::identity(), None);
    }
    read(&s)
}

/// Anti-aliased round-capped stroke.
pub fn line(img: &Img, a: (f32, f32), b: (f32, f32), color: (u8, u8, u8, u8), width: f32) -> Img {
    let mut s = pixmap_of(img);
    let mut pb = PathBuilder::new();
    pb.move_to(a.0, a.1);
    pb.line_to(b.0, b.1);
    // A zero-length line has no bounds in tiny-skia: nothing is drawn (Skia draws a dot with round caps)
    if let Some(path) = pb.finish() {
        let mut paint = Paint::default();
        paint.set_color_rgba8(color.0, color.1, color.2, color.3);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        s.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
    read(&s)
}

/// Colour matrix by hand (no colour filters in tiny-skia): unpremultiplied floats, matrix, clamp, premultiply.
pub fn color_matrix(img: &Img, m: &[f32; 20]) -> Img {
    let mut out = img.clone();
    // One pixel at a time; offsets are on the 0..1 scale
    for p in out.data.chunks_exact_mut(4) {
        let v = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0];
        let mut o = [0.0f32; 4];
        for (row, slot) in o.iter_mut().enumerate() {
            let r = &m[row * 5..row * 5 + 5];
            *slot = (r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3] * v[3] + r[4]).clamp(0.0, 1.0);
        }
        // Premultiply, round, and read back as straight (the same trip Skia's raster pipeline makes)
        let a = (o[3] * 255.0).round() as u8;
        p[0] = unpremul_px((o[0] * o[3] * 255.0).round() as u8, a);
        p[1] = unpremul_px((o[1] * o[3] * 255.0).round() as u8, a);
        p[2] = unpremul_px((o[2] * o[3] * 255.0).round() as u8, a);
        p[3] = a;
    }
    out
}

/// Rounded rectangle path: cubic approximation of the quarter circles (tiny-skia has no conics).
pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    // Skia scales radii that do not fit
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.552_284_75;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish().expect("rrect")
}

/// Rounded corners: a coverage mask from an anti-aliased path, applied while drawing.
pub fn rounded_corners(img: &Img, radius: f32) -> Img {
    let src = pixmap_of(img);
    let mut s = Pixmap::new(img.w, img.h).expect("pixmap");
    let mut mask = Mask::new(img.w, img.h).expect("mask");
    mask.fill_path(&rrect_path(0.0, 0.0, img.w as f32, img.h as f32, radius), FillRule::Winding, true, Transform::identity());
    s.draw_pixmap(0, 0, src.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(&mask));
    read(&s)
}

/// Pixelate: nearest-neighbour pattern fills, down then up.
pub fn pixelate(img: &Img, size: u32) -> Img {
    let (sw, sh) = ((img.w / size).max(1), (img.h / size).max(1));
    let src = pixmap_of(img);
    let mut small = Pixmap::new(sw, sh).expect("pixmap");
    let mut paint = Paint::default();
    // Down: scale the source into the small pixmap
    paint.shader = Pattern::new(src.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, Transform::from_scale(sw as f32 / img.w as f32, sh as f32 / img.h as f32));
    small.fill_rect(Rect::from_xywh(0.0, 0.0, sw as f32, sh as f32).expect("rect"), &paint, Transform::identity(), None);
    let mut big = Pixmap::new(img.w, img.h).expect("pixmap");
    // Up: nearest again
    paint.shader = Pattern::new(small.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, Transform::from_scale(img.w as f32 / sw as f32, img.h as f32 / sh as f32));
    big.fill_rect(Rect::from_xywh(0.0, 0.0, img.w as f32, img.h as f32).expect("rect"), &paint, Transform::identity(), None);
    read(&big)
}

/// A polygon (or quadratic spline) filled with the picture itself.
pub fn torn_polygon(img: &Img, points: &[(f32, f32)], curved: bool) -> Img {
    let src = pixmap_of(img);
    let mut s = Pixmap::new(img.w, img.h).expect("pixmap");
    let mut paint = Paint::default();
    paint.shader = Pattern::new(src.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, Transform::identity());
    paint.anti_alias = true;
    let mut pb = PathBuilder::new();
    // Curved: quadratics through the edge midpoints
    if curved {
        let last = points[points.len() - 1];
        let first = points[0];
        pb.move_to((last.0 + first.0) / 2.0, (last.1 + first.1) / 2.0);
        for (i, p) in points.iter().enumerate() {
            let n = points[(i + 1) % points.len()];
            pb.quad_to(p.0, p.1, (p.0 + n.0) / 2.0, (p.1 + n.1) / 2.0);
        }
    } else {
        pb.move_to(points[0].0, points[0].1);
        for p in &points[1..] {
            pb.line_to(p.0, p.1);
        }
    }
    pb.close();
    if let Some(path) = pb.finish() {
        s.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    read(&s)
}

/// Text through `cosmic-text`: shaping and glyph outlines; drawing is tiny-skia's.
pub struct Text {
    fs: FontSystem,
    cache: SwashCache,
}

impl Text {
    /// A font system holding only the probe font.
    pub fn new(bytes: &[u8]) -> Text {
        let fs = FontSystem::new_with_fonts([fontdb::Source::Binary(Arc::new(bytes.to_vec()))]);
        Text { fs, cache: SwashCache::new() }
    }

    /// Width of `text` at `size` (advance sum of the shaped line).
    pub fn measure(&mut self, text: &str, size: f32) -> f32 {
        let mut buf = Buffer::new(&mut self.fs, Metrics::new(size, size * 1.2));
        buf.set_size(None, None);
        buf.set_text(text, &Attrs::new().family(Family::Name("Arial")), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fs, false);
        buf.layout_runs().map(|r| r.line_w).fold(0.0, f32::max)
    }

    /// Outline path of `text` with the baseline origin at (x, y).
    pub fn path(&mut self, text: &str, size: f32, x: f32, y: f32) -> Option<Path> {
        let mut buf = Buffer::new(&mut self.fs, Metrics::new(size, size * 1.2));
        buf.set_size(None, None);
        buf.set_text(text, &Attrs::new().family(Family::Name("Arial")), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fs, false);
        let mut pb = PathBuilder::new();
        // Every glyph of every layout run
        for run in buf.layout_runs() {
            for g in run.glyphs.iter() {
                let phys = g.physical((x, y), 1.0);
                let Some(cmds) = self.cache.get_outline_commands(&mut self.fs, phys.cache_key) else { continue };
                // Outline units are y-up: flip around the baseline
                let (ox, oy) = (phys.x as f32, y + phys.y as f32);
                for c in cmds {
                    use cosmic_text::Command as C;
                    match c {
                        C::MoveTo(p) => pb.move_to(ox + p.x, oy - p.y),
                        C::LineTo(p) => pb.line_to(ox + p.x, oy - p.y),
                        C::QuadTo(c1, p) => pb.quad_to(ox + c1.x, oy - c1.y, ox + p.x, oy - p.y),
                        C::CurveTo(c1, c2, p) => pb.cubic_to(ox + c1.x, oy - c1.y, ox + c2.x, oy - c2.y, ox + p.x, oy - p.y),
                        C::Close => pb.close(),
                    }
                }
            }
        }
        pb.finish()
    }
}

/// Text watermark: background box, border, text.
pub fn text_watermark(img: &Img, text_engine: &mut Text, text: &str, size: f32) -> Img {
    let mut s = pixmap_of(img);
    let width = text_engine.measure(text, size);
    let (pad, x, y) = (5.0f32, 5.0f32, 5.0f32);
    let rect = rrect_path(x, y, width + 2.0 * pad, size + 2.0 * pad, 4.0);
    let mut bg = Paint::default();
    bg.set_color_rgba8(42, 47, 56, 255);
    bg.anti_alias = true;
    s.fill_path(&rect, &bg, FillRule::Winding, Transform::identity(), None);
    let mut border = Paint::default();
    border.set_color_rgba8(0, 0, 0, 255);
    border.anti_alias = true;
    s.stroke_path(&rect, &border, &Stroke { width: 1.0, ..Stroke::default() }, Transform::identity(), None);
    let mut fg = Paint::default();
    fg.set_color_rgba8(235, 235, 235, 255);
    fg.anti_alias = true;
    if let Some(p) = text_engine.path(text, size, x + pad, y + pad + size * 0.8) {
        s.fill_path(&p, &fg, FillRule::Winding, Transform::identity(), None);
    }
    read(&s)
}

/// Draws the annotation scene on top of `base` (premultiplied 4K pixmap) and returns the drawn pixmap.
pub fn render_scene(base: &Pixmap, anns: &[Annotation], text: &mut Text) -> Pixmap {
    let mut s = base.clone();
    // One annotation at a time
    for a in anns {
        draw_annotation(&mut s, base, a, text);
    }
    s
}

/// One annotation renderer.
fn draw_annotation(s: &mut Pixmap, base: &Pixmap, a: &Annotation, text: &mut Text) {
    match a {
        // Arrow: draw on a local layer, derive the shadow from its alpha, blur it, composite shadow then arrow
        Annotation::Arrow { from, to, width } => {
            let poly = arrow_polygon(*from, *to, *width);
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in &poly {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
            // Layer bounds: polygon + blur reach (3 sigma) + shadow offset
            let pad = 16.0;
            let (lx, ly) = ((x0 - pad).floor(), (y0 - pad).floor());
            let (lw, lh) = (((x1 + pad).ceil() - lx) as u32, ((y1 + pad).ceil() - ly) as u32);
            let mut layer = Pixmap::new(lw, lh).expect("layer");
            let mut pb = PathBuilder::new();
            pb.move_to(poly[0].0 - lx, poly[0].1 - ly);
            for p in &poly[1..] {
                pb.line_to(p.0 - lx, p.1 - ly);
            }
            pb.close();
            let path = pb.finish().expect("arrow");
            let mut paint = Paint::default();
            paint.set_color_rgba8(230, 30, 30, 255);
            paint.anti_alias = true;
            layer.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            // Shadow: black at alpha 128/255 over the layer's coverage, sigma 4
            let mut shadow = layer.clone();
            for px in shadow.data_mut().chunks_exact_mut(4) {
                px[0] = 0;
                px[1] = 0;
                px[2] = 0;
                px[3] = premul_px(128, px[3]);
            }
            blur_pixmap(&mut shadow, 4.0, 4.0);
            let pp = PixmapPaint::default();
            s.draw_pixmap(lx as i32 + 3, ly as i32 + 3, shadow.as_ref(), &pp, Transform::identity(), None);
            s.draw_pixmap(lx as i32, ly as i32, layer.as_ref(), &pp, Transform::identity(), None);
        }
        // Text with outline: stroked white outline under the black fill, both from the same outline path
        Annotation::Text { x, y, text: t, size } => {
            if let Some(path) = text.path(t, *size, *x, *y) {
                let mut outline = Paint::default();
                outline.set_color_rgba8(255, 255, 255, 255);
                outline.anti_alias = true;
                s.stroke_path(&path, &outline, &Stroke { width: 6.0, line_join: LineJoin::Round, ..Stroke::default() }, Transform::identity(), None);
                let mut fill = Paint::default();
                fill.set_color_rgba8(0, 0, 0, 255);
                fill.anti_alias = true;
                s.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);
            }
        }
        // Magnify: fill the circle with the base picture as a scaled pattern, then the ring
        Annotation::Magnify { centre, radius, zoom } => {
            let mut pb = PathBuilder::new();
            pb.push_circle(centre.0, centre.1, *radius);
            let circle = pb.finish().expect("circle");
            let mut paint = Paint::default();
            paint.shader = Pattern::new(
                base.as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bilinear,
                1.0,
                Transform::from_row(*zoom, 0.0, 0.0, *zoom, centre.0 - zoom * centre.0, centre.1 - zoom * centre.1),
            );
            paint.anti_alias = true;
            s.fill_path(&circle, &paint, FillRule::Winding, Transform::identity(), None);
            let mut ring = Paint::default();
            ring.set_color_rgba8(255, 255, 255, 255);
            ring.anti_alias = true;
            s.stroke_path(&circle, &ring, &Stroke { width: 6.0, ..Stroke::default() }, Transform::identity(), None);
        }
        // Rectangle: plain stroke
        Annotation::Rect { x, y, w, h } => {
            let path = PathBuilder::from_rect(Rect::from_xywh(*x, *y, *w, *h).expect("rect"));
            let mut p = Paint::default();
            p.set_color_rgba8(30, 120, 240, 255);
            p.anti_alias = true;
            s.stroke_path(&path, &p, &Stroke { width: 4.0, ..Stroke::default() }, Transform::identity(), None);
        }
    }
}

/// Keeps `PremultipliedColorU8` linked for the size probe.
pub fn touch() -> PremultipliedColorU8 {
    PremultipliedColorU8::TRANSPARENT
}
