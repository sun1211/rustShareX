//! Candidate A: `skia-safe` (CPU raster surfaces, prebuilt Skia). Same algorithms as the CanvasKit that made the goldens.

use crate::common::{Annotation, Img, arrow_polygon};
use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, Color4f, ColorFilter, ColorType, Data, Font, FontMgr, Image, ImageInfo,
    Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, Point, RRect, Rect, SamplingOptions, Surface, TileMode,
    Typeface, color_filters, gradient_shader, image_filters, images, surfaces,
};

/// Straight RGBA8 description of an `Img` buffer.
fn rgba_info(w: u32, h: u32) -> ImageInfo {
    ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None)
}

/// Uploads pixels as a premultiplied Skia image (premultiplied here with Skia's rounding: an Unpremul image makes the
/// blur premultiply twice, which darkens translucent edges; found while building `libs/raster`).
pub fn image_of(img: &Img) -> Image {
    let mut premul = img.data.clone();
    for px in premul.chunks_exact_mut(4) {
        let a = px[3];
        px[0] = crate::common::premul_px(px[0], a);
        px[1] = crate::common::premul_px(px[1], a);
        px[2] = crate::common::premul_px(px[2], a);
    }
    let info = ImageInfo::new((img.w as i32, img.h as i32), ColorType::RGBA8888, AlphaType::Premul, None);
    images::raster_from_data(&info, Data::new_copy(&premul), img.w as usize * 4).expect("image")
}

/// A transparent N32 premultiplied raster surface.
pub fn surface(w: u32, h: u32) -> Surface {
    surfaces::raster_n32_premul((w as i32, h as i32)).expect("surface")
}

/// Reads the surface back as straight RGBA8 (Skia's own un-premultiply).
pub fn read(surface: &mut Surface, w: u32, h: u32) -> Img {
    let mut data = vec![0u8; w as usize * h as usize * 4];
    let ok = surface.canvas().read_pixels(&rgba_info(w, h), &mut data, w as usize * 4, (0, 0));
    assert!(ok, "read_pixels");
    Img { w, h, data }
}

/// A float colour with straight alpha, as `toColor` of the CanvasKit adapter (`a` is 0..255 like `$TS`).
fn c4(r: u8, g: u8, b: u8, a: f32) -> Color4f {
    Color4f::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a / 255.0)
}

/// Blur with decal tiling, drawn through an image filter (Original: `SKImageFilter.CreateBlur`).
pub fn blur(img: &Img, sx: f32, sy: f32) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    let mut paint = Paint::default();
    paint.set_image_filter(image_filters::blur((sx, sy), TileMode::Decal, None, None));
    s.canvas().draw_image(&src, (0, 0), Some(&paint));
    read(&mut s, img.w, img.h)
}

/// Shadow and glow of `$TS`: the picture tinted with `color` (src-in), blurred, drawn at an offset, the sharp picture on top.
pub fn shadow_glow(img: &Img, out: (u32, u32), at: (i32, i32), shift: (i32, i32), sigma: f32, color: (u8, u8, u8, u8)) -> Img {
    let src = image_of(img);
    let mut s = surface(out.0, out.1);
    let mut paint = Paint::default();
    // 1. Tint: src-in with the shadow colour keeps the picture's alpha
    paint.set_color_filter(color_filters::blend(Color::from_argb(color.3, color.0, color.1, color.2), BlendMode::SrcIn));
    // 2. Blur the tinted shape with decal edges
    paint.set_image_filter(image_filters::blur((sigma, sigma), TileMode::Decal, None, None));
    s.canvas().draw_image(&src, (at.0 + shift.0, at.1 + shift.1), Some(&paint));
    // 3. The sharp picture on top
    s.canvas().draw_image(&src, (at.0, at.1), None);
    read(&mut s, out.0, out.1)
}

/// Gradient overlay: linear gradient between two colours drawn with the overlay blend mode over the picture.
pub fn gradient_overlay(img: &Img, p0: (f32, f32), p1: (f32, f32), c0: (u8, u8, u8, f32), c1: (u8, u8, u8, f32)) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    s.canvas().draw_image(&src, (0, 0), None);
    let colors = [c4(c0.0, c0.1, c0.2, c0.3), c4(c1.0, c1.1, c1.2, c1.3)];
    let shader = gradient_shader::linear(
        (p0, p1),
        gradient_shader::GradientShaderColors::ColorsInSpace(&colors, None),
        Some(&[0.0f32, 1.0][..]),
        TileMode::Clamp,
        None,
        None,
    );
    let mut paint = Paint::default();
    paint.set_shader(shader).set_blend_mode(BlendMode::Overlay).set_anti_alias(false);
    s.canvas().draw_rect(Rect::from_xywh(0.0, 0.0, img.w as f32, img.h as f32), &paint);
    read(&mut s, img.w, img.h)
}

/// Anti-aliased round-capped stroke over the picture (`draw_line`).
pub fn line(img: &Img, a: (f32, f32), b: (f32, f32), color: (u8, u8, u8, u8), width: f32) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    s.canvas().draw_image(&src, (0, 0), None);
    let mut paint = Paint::default();
    paint
        .set_anti_alias(true)
        .set_style(PaintStyle::Stroke)
        .set_color(Color::from_argb(color.3, color.0, color.1, color.2))
        .set_stroke_width(width)
        .set_stroke_cap(PaintCap::Round)
        .set_stroke_join(PaintJoin::Round);
    s.canvas().draw_line(a, b, &paint);
    read(&mut s, img.w, img.h)
}

/// 4x5 row-major colour matrix as a colour filter (offsets on the 0..1 scale, as Skia takes them).
pub fn color_matrix(img: &Img, m: &[f32; 20]) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    let mut paint = Paint::default();
    let filter: ColorFilter = color_filters::matrix_row_major(m, None);
    paint.set_color_filter(filter);
    s.canvas().draw_image(&src, (0, 0), Some(&paint));
    read(&mut s, img.w, img.h)
}

/// Rounded corners as an anti-aliased rounded-rectangle clip.
pub fn rounded_corners(img: &Img, radius: f32) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    let rr = RRect::new_rect_xy(Rect::from_xywh(0.0, 0.0, img.w as f32, img.h as f32), radius, radius);
    s.canvas().clip_rrect(rr, ClipOp::Intersect, true);
    s.canvas().draw_image(&src, (0, 0), None);
    read(&mut s, img.w, img.h)
}

/// Pixelate: nearest-neighbour down then up.
pub fn pixelate(img: &Img, size: u32) -> Img {
    let (sw, sh) = ((img.w / size).max(1), (img.h / size).max(1));
    let src = image_of(img);
    let mut small = surface(sw, sh);
    let nearest = SamplingOptions::new(skia_safe::FilterMode::Nearest, skia_safe::MipmapMode::None);
    let paint = Paint::default();
    // Down: each small pixel samples the source under its centre
    small.canvas().draw_image_rect_with_sampling_options(&src, None, Rect::from_xywh(0.0, 0.0, sw as f32, sh as f32), nearest, &paint);
    let small_img = small.image_snapshot();
    let mut big = surface(img.w, img.h);
    // Up: nearest again
    big.canvas().draw_image_rect_with_sampling_options(&small_img, None, Rect::from_xywh(0.0, 0.0, img.w as f32, img.h as f32), nearest, &paint);
    read(&mut big, img.w, img.h)
}

/// A polygon (or quadratic spline when `curved`) filled with the picture itself (image shader, clamp, nearest).
pub fn torn_polygon(img: &Img, points: &[(f32, f32)], curved: bool) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    let shader = src.to_shader((TileMode::Clamp, TileMode::Clamp), SamplingOptions::new(skia_safe::FilterMode::Nearest, skia_safe::MipmapMode::None), None);
    let mut paint = Paint::default();
    paint.set_shader(shader).set_anti_alias(true);
    let mut pb = PathBuilder::new();
    // Curved: quadratics through the edge midpoints; otherwise straight segments
    if curved {
        let last = points[points.len() - 1];
        let first = points[0];
        pb.move_to(((last.0 + first.0) / 2.0, (last.1 + first.1) / 2.0));
        for (i, p) in points.iter().enumerate() {
            let n = points[(i + 1) % points.len()];
            pb.quad_to(*p, ((p.0 + n.0) / 2.0, (p.1 + n.1) / 2.0));
        }
    } else {
        pb.move_to(points[0]);
        for p in &points[1..] {
            pb.line_to(*p);
        }
    }
    pb.close();
    s.canvas().draw_path(&pb.detach(), &paint);
    read(&mut s, img.w, img.h)
}

/// The probe typeface.
pub fn typeface(bytes: &[u8]) -> Typeface {
    FontMgr::default().new_from_data(Data::new_copy(bytes).into(), None).expect("typeface")
}

/// Text watermark: rounded background box, border, text (needs a font; the oracle exporter had none).
pub fn text_watermark(img: &Img, tf: &Typeface, text: &str, size: f32) -> Img {
    let src = image_of(img);
    let mut s = surface(img.w, img.h);
    s.canvas().draw_image(&src, (0, 0), None);
    let font = Font::from_typeface(tf.clone(), size);
    let (width, _) = font.measure_str(text, None);
    let (pad, x, y) = (5.0f32, 5.0f32, 5.0f32);
    let rect = Rect::from_xywh(x, y, width + 2.0 * pad, size + 2.0 * pad);
    let mut bg = Paint::new(c4(42, 47, 56, 255.0), None);
    bg.set_anti_alias(true);
    s.canvas().draw_round_rect(rect, 4.0, 4.0, &bg);
    let mut border = Paint::new(c4(0, 0, 0, 255.0), None);
    border.set_anti_alias(true).set_style(PaintStyle::Stroke).set_stroke_width(1.0);
    s.canvas().draw_round_rect(rect, 4.0, 4.0, &border);
    let mut fg = Paint::new(c4(235, 235, 235, 255.0), None);
    fg.set_anti_alias(true);
    s.canvas().draw_str(text, (x + pad, y + pad + size * 0.8), &font, &fg);
    read(&mut s, img.w, img.h)
}

/// Draws the annotation scene on the picture (the picture is the 4K base, annotations are drawn on top).
pub fn render_scene(base: &Image, w: u32, h: u32, anns: &[Annotation], tf: &Typeface) -> Surface {
    let mut s = surface(w, h);
    s.canvas().draw_image(base, (0, 0), None);
    // One annotation at a time
    for a in anns {
        draw_annotation(s.canvas(), base, a, tf);
    }
    s
}

/// One annotation renderer.
fn draw_annotation(canvas: &Canvas, base: &Image, a: &Annotation, tf: &Typeface) {
    match a {
        // Arrow: filled polygon through a drop-shadow image filter
        Annotation::Arrow { from, to, width } => {
            let poly = arrow_polygon(*from, *to, *width);
            let mut pb = PathBuilder::new();
            pb.move_to(poly[0]);
            for p in &poly[1..] {
                pb.line_to(*p);
            }
            pb.close();
            let path: Path = pb.detach();
            let mut paint = Paint::new(c4(230, 30, 30, 255.0), None);
            paint.set_anti_alias(true);
            paint.set_image_filter(image_filters::drop_shadow((3.0, 3.0), (4.0, 4.0), c4(0, 0, 0, 128.0), None, None, None));
            canvas.draw_path(&path, &paint);
        }
        // Text with outline: stroked white pass under the black fill
        Annotation::Text { x, y, text, size } => {
            let font = Font::from_typeface(tf.clone(), *size);
            let mut outline = Paint::new(c4(255, 255, 255, 255.0), None);
            outline.set_anti_alias(true).set_style(PaintStyle::Stroke).set_stroke_width(6.0).set_stroke_join(PaintJoin::Round);
            canvas.draw_str(text, (*x, *y), &font, &outline);
            let mut fill = Paint::new(c4(0, 0, 0, 255.0), None);
            fill.set_anti_alias(true);
            canvas.draw_str(text, (*x, *y), &font, &fill);
        }
        // Magnify: clip to the circle, draw the base scaled around the centre, ring on top
        Annotation::Magnify { centre, radius, zoom } => {
            canvas.save();
            let mut pb = PathBuilder::new();
            pb.add_circle(Point::new(centre.0, centre.1), *radius, None);
            canvas.clip_path(&pb.detach(), ClipOp::Intersect, true);
            canvas.translate((centre.0, centre.1));
            canvas.scale((*zoom, *zoom));
            canvas.translate((-centre.0, -centre.1));
            let linear = SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::None);
            canvas.draw_image_with_sampling_options(base, (0, 0), linear, None);
            canvas.restore();
            let mut ring = Paint::new(c4(255, 255, 255, 255.0), None);
            ring.set_anti_alias(true).set_style(PaintStyle::Stroke).set_stroke_width(6.0);
            canvas.draw_circle((centre.0, centre.1), *radius, &ring);
        }
        // Rectangle: plain stroke
        Annotation::Rect { x, y, w, h } => {
            let mut p = Paint::new(c4(30, 120, 240, 255.0), None);
            p.set_anti_alias(true).set_style(PaintStyle::Stroke).set_stroke_width(4.0);
            canvas.draw_rect(Rect::from_xywh(*x, *y, *w, *h), &p);
        }
    }
}
