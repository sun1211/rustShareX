//! Editor render of 50 annotations on a 4K picture (card R3-18).
//!
//! Original: none. Ported from: `$TS packages/canvaskit/bench/editor.bench.ts` (same layout, same four kinds).
// Benchmarks may unwrap: a failure aborts the run, which is what we want.
#![allow(clippy::unwrap_used, missing_docs)]

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::time::Duration;
use sx_annotations::{
    Annotation, Kind, PixelRect, RenderContext, TypefaceResolver, create_ellipse, create_line,
    create_rectangle, create_text, render_annotations, render_annotations_region,
};
use sx_raster::{RgbaImage, Typeface};
use sx_test_support::bench::{UHD_4K, test_picture};

/// Resolves every family to one system font.
struct Fonts(Typeface);

impl TypefaceResolver for Fonts {
    fn resolve(&self, _family: &str, _bold: bool, _italic: bool) -> Option<Typeface> {
        Some(self.0.clone())
    }
}

/// A system font, when the machine has one (text is skipped without it, shapes still draw).
fn system_font() -> Option<Typeface> {
    [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
    .and_then(|bytes| Typeface::from_bytes(&bytes).ok())
}

/// 50 annotations spread over the picture: rectangles, ellipses, lines and text in equal parts.
fn annotations() -> Vec<Annotation> {
    let mut list = Vec::new();
    // 10 columns by 5 rows
    for i in 0..50_u32 {
        let x = f64::from(100 + (i % 10) * 350);
        let y = f64::from(100 + (i / 10) * 380);
        // Rotate through four kinds so every renderer is exercised
        let mut a = match i % 4 {
            0 => create_rectangle(&format!("a{i}")),
            1 => create_ellipse(&format!("a{i}")),
            2 => create_line(&format!("a{i}")),
            _ => create_text(&format!("a{i}")),
        };
        a.start_point.x = x;
        a.start_point.y = y;
        a.end_point.x = x + 300.0;
        a.end_point.y = y + 200.0;
        a.stroke_width = 6.0;
        // The text kind carries its words and size
        if let Kind::Text { text, font_size, .. } = &mut a.kind {
            *text = format!("Note {i}");
            *font_size = 64.0;
        }
        list.push(a);
    }
    list
}

/// `editor render 4k cpu > 50 annotations`.
fn editor(c: &mut Criterion) {
    let mut group = c.benchmark_group("editor render 4k cpu");
    group
        .sample_size(10)
        .warm_up_time(Duration::from_millis(100))
        .measurement_time(Duration::from_secs(3));
    // The same 4K picture as `$TS`, seeded so every run paints identical pixels
    let picture = RgbaImage::new(UHD_4K.0, UHD_4K.1, test_picture(UHD_4K.0, UHD_4K.1)).unwrap();
    let list = annotations();
    let fonts = system_font().map(Fonts);
    let context = RenderContext {
        typefaces: fonts.as_ref().map(|f| f as &dyn TypefaceResolver),
        ..RenderContext::default()
    };
    group.bench_function("50 annotations", |b| {
        b.iter(|| render_annotations(&context, black_box(&picture), black_box(&list)).unwrap());
    });
    // The canvas repaint after a drag: one 512x512 region of the same picture (no `$TS` key; the full render is its ceiling)
    let region = PixelRect {
        x: 1000,
        y: 800,
        width: 512,
        height: 512,
    };
    group.bench_function("50 annotations region 512x512", |b| {
        b.iter(|| {
            render_annotations_region(&context, black_box(&picture), black_box(&list), region).unwrap()
        });
    });
    group.finish();
}

criterion_group!(benches, editor);
criterion_main!(benches);
