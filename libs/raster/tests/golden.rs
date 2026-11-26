//! Oracle goldens (CanvasKit CPU output of `$TS`) reproduced through the wrapper (card R3-01, ADR 0006).
//!
//! Shadow, glow and draw_line are the effects whose pixels come from the engine itself, so they must match exactly.

// The shared helpers below are not `#[test]` functions, so clippy's allow-expect-in-tests does not cover them
#![allow(clippy::expect_used)]

use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point};
use sx_raster::{
    BlendMode, ColorFilter, Image, ImageFilter, Paint, PaintStyle, RgbaImage, StrokeCap, StrokeJoin, Surface,
    TileMode,
};
use sx_test_support::golden::GoldenStore;
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance};

/// The 16x12 source image of the oracle exporter.
fn oracle_source(effect: &str) -> Image {
    let source = GoldenStore::from_env()
        .oracle_source(effect)
        .expect("oracle source");
    let rgba = RgbaImage::new(source.width(), source.height(), source.data().to_vec()).expect("buffer");
    Image::from_rgba(&rgba).expect("image")
}

fn to_golden(surface: &Surface) -> GoldenRgba {
    let rgba = surface.read_rgba().expect("read");
    GoldenRgba::new(rgba.width(), rgba.height(), rgba.data().to_vec()).expect("golden image")
}

/// `$TS` shadow/glow: tint src-in, blur with decal edges, draw offset, then the sharp picture on top.
fn shadow_or_glow(
    effect: &str,
    out: (u32, u32),
    at: (f64, f64),
    shift: (f64, f64),
    sigma: f64,
    colour: Rgba,
) -> Surface {
    // The oracle's inputs, then the tinted and blurred shadow, then the sharp picture on top
    let source = oracle_source(effect);
    let mut surface = Surface::new(out.0, out.1).expect("surface");
    // Tint with the colour (src-in keeps only the shape), blur with decal edges
    let paint = Paint {
        color_filter: Some(ColorFilter::blend(colour, BlendMode::SrcIn)),
        image_filter: Some(ImageFilter::blur(sigma, sigma, TileMode::Decal).expect("blur")),
        ..Paint::default()
    };
    // The shadow is drawn shifted, the picture itself unshifted
    surface
        .draw_image(&source, at.0 + shift.0, at.1 + shift.1, Some(&paint))
        .expect("shadow");
    surface.draw_image(&source, at.0, at.1, None).expect("picture");
    surface
}

#[test]
fn shadow_default_matches_the_oracle_exactly() {
    // opacity 80 % (alpha byte 204), size 20 (sigma 10), offset 5/5, canvas grown by 20 and by the offset
    let surface = shadow_or_glow(
        "shadow",
        (61, 57),
        (20.0, 20.0),
        (5.0, 5.0),
        10.0,
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 204,
        },
    );
    GoldenStore::from_env()
        .check("shadow/default", &to_golden(&surface), Tolerance::EXACT)
        .expect("matches");
}

#[test]
fn shadow_without_auto_resize_matches_the_oracle_exactly() {
    let surface = shadow_or_glow(
        "shadow",
        (16, 12),
        (0.0, 0.0),
        (5.0, 5.0),
        10.0,
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 204,
        },
    );
    GoldenStore::from_env()
        .check("shadow/auto_resize=false", &to_golden(&surface), Tolerance::EXACT)
        .expect("matches");
}

#[test]
fn glow_default_matches_the_oracle_exactly() {
    // size 20 = sigma 20, strength 80 %, white, canvas grown by 20 on every side
    let surface = shadow_or_glow(
        "glow",
        (56, 52),
        (20.0, 20.0),
        (0.0, 0.0),
        20.0,
        Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 204,
        },
    );
    GoldenStore::from_env()
        .check("glow/default", &to_golden(&surface), Tolerance::EXACT)
        .expect("matches");
}

#[test]
fn draw_line_default_matches_the_oracle_exactly() {
    // White 4 px round-capped line from (0,0) to (200,0) over the source
    let source = oracle_source("draw_line");
    let mut surface = Surface::new(16, 12).expect("surface");
    surface.draw_image(&source, 0.0, 0.0, None).expect("picture");
    let paint = Paint {
        color: Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        style: PaintStyle::Stroke,
        stroke_width: 4.0,
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
        ..Paint::default()
    };
    surface
        .draw_line(Point::<ImageSpace>::new(0.0, 0.0), Point::new(200.0, 0.0), &paint)
        .expect("line");
    GoldenStore::from_env()
        .check("draw_line/default", &to_golden(&surface), Tolerance::EXACT)
        .expect("matches");
}

#[test]
fn color_matrix_max_matches_the_oracle_exactly() {
    // Every entry at its maximum (5, offsets 255 on the 0..255 scale) saturates to white
    let source = oracle_source("color_matrix");
    let mut surface = Surface::new(16, 12).expect("surface");
    let mut values = [5.0f32; 20];
    // The four offset entries (column 4 of each row) are 255
    for offset in [4, 9, 14, 19] {
        values[offset] = 255.0;
    }
    let paint = Paint {
        color_filter: Some(ColorFilter::matrix(&values).expect("matrix")),
        ..Paint::default()
    };
    surface
        .draw_image(&source, 0.0, 0.0, Some(&paint))
        .expect("matrix");
    GoldenStore::from_env()
        .check("color_matrix/max", &to_golden(&surface), Tolerance::EXACT)
        .expect("matches");
}
