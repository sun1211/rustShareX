//! Parity of both engines against the CanvasKit oracle goldens, plus cross-engine diffs where no golden exists.

use rs2_raster::common::{Img, oracle_source, scene, synthetic};
use rs2_raster::effects::{CASES, Engine, SkiaEngine, TinyEngine, run_case};
use sx_test_support::golden::GoldenStore;
use sx_test_support::images::{Rgba, Tolerance, compare_images};

/// Diff summary: max channel delta, differing pixels, PSNR.
fn diff_line(a: &Img, b: &Rgba) -> String {
    match compare_images(&a.to_rgba(), b, Tolerance::EXACT) {
        Ok(d) => format!(
            "dmax {:>3} diff {:>5}/{:<5} psnr {:>6.1}",
            d.max_channel_delta, d.differing_pixels, d.total_pixels, d.psnr
        ),
        Err(e) => format!("SIZE-MISMATCH {e} (got {}x{})", a.w, a.h),
    }
}

fn main() {
    let store = GoldenStore::from_env();
    let src = oracle_source();
    let font = rs2_raster::common::font_bytes();
    let mut skia = SkiaEngine { tf: rs2_raster::skia::typeface(&font) };
    let mut tiny = TinyEngine { text: rs2_raster::tiny::Text::new(&font) };

    println!("## Golden parity (oracle = CanvasKit CPU, source 16x12)");
    println!("| effect/case | skia-safe | tiny-skia |");
    for (effect, case) in CASES {
        let name = format!("{effect}/{case}");
        let golden = store.load(&name);
        let mut cells = Vec::new();
        for e in [&mut skia as &mut dyn Engine, &mut tiny as &mut dyn Engine] {
            let out = run_case(e, effect, case, &src);
            let cell = match (&out, &golden) {
                (Some(img), Ok(g)) => diff_line(img, g),
                // Hash-only golden: the digest has to match exactly
                (Some(img), Err(_)) => match store.check(&name, &img.to_rgba(), Tolerance::EXACT) {
                    Ok(()) => "HASH-EXACT".to_string(),
                    Err(_) => "HASH-MISMATCH".to_string(),
                },
                (None, _) => "n/a".to_string(),
            };
            cells.push(cell);
        }
        println!("| {name} | {} | {} |", cells[0], cells[1]);
    }

    println!("\n## Cross-engine (skia-safe vs tiny-skia), no golden");
    let big = synthetic(320, 240);
    let mut poly: Vec<(f32, f32)> = (0..=20).map(|i| (i as f32 * 16.0, if i % 2 == 0 { 6.0 } else { 14.0 })).collect();
    poly.push((320.0, 240.0));
    poly.push((0.0, 240.0));
    let anns = scene(320, 240, 10);
    let g0 = (255u8, 0u8, 128u8, 0.5f32);
    let g1 = (0u8, 128u8, 255u8, 0.5f32);
    let pairs: Vec<(&str, Img, Img)> = vec![
        ("torn_edge polygon", skia.torn_polygon(&big, &poly, false), tiny.torn_polygon(&big, &poly, false)),
        ("text_watermark", skia.text_watermark(&big, "ShareX 2025", 28.0), tiny.text_watermark(&big, "ShareX 2025", 28.0)),
        ("annotations x10", skia.scene(&big, &anns), tiny.scene(&big, &anns)),
        ("blur sigma 8 (320x240)", skia.blur(&big, 8.0, 8.0), tiny.blur(&big, 8.0, 8.0)),
        (
            "gradient (320x240)",
            skia.gradient_overlay(&big, (0.0, 0.0), (320.0, 240.0), g0, g1),
            tiny.gradient_overlay(&big, (0.0, 0.0), (320.0, 240.0), g0, g1),
        ),
    ];
    for (name, a, b) in pairs {
        println!("| {name} | {} |", diff_line(&a, &b.to_rgba()));
    }
}
