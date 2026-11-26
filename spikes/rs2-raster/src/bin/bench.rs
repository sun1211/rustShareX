//! Timing of both engines: 1080p effects and the 4K 50-annotation scene (median of N, single thread).

use rs2_raster::common::{Img, scene, synthetic};
use rs2_raster::effects::{Engine, SkiaEngine, TinyEngine};
use std::hint::black_box;
use std::time::Instant;

/// Median wall time in ms of `f` after 2 warm-up runs.
fn median_ms(runs: usize, mut f: impl FnMut() -> Img) -> f64 {
    // Warm-up: caches, lazy init, font loading
    for _ in 0..2 {
        black_box(f());
    }
    let mut t: Vec<f64> = (0..runs)
        .map(|_| {
            let s = Instant::now();
            black_box(f());
            s.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

fn run(e: &mut dyn Engine, hd: &Img, uhd: &Img) {
    let anns50 = scene(uhd.w, uhd.h, 50);
    let anns1 = scene(uhd.w, uhd.h, 1);
    let m = rs2_raster::effects::matrix_case("default");
    let name = e.name();
    println!("| {name} | colour matrix 1080p | {:.1} |", median_ms(7, || e.color_matrix(hd, &m)));
    println!("| {name} | blur sigma 8 1080p | {:.1} |", median_ms(7, || e.blur(hd, 8.0, 8.0)));
    println!("| {name} | blur sigma 40 1080p | {:.1} |", median_ms(7, || e.blur(hd, 40.0, 40.0)));
    println!(
        "| {name} | shadow 1080p (size 20) | {:.1} |",
        median_ms(7, || e.shadow_glow(hd, (hd.w + 40, hd.h + 40), (20, 20), (5, 5), 10.0, (0, 0, 0, 204)))
    );
    println!(
        "| {name} | gradient overlay 1080p | {:.1} |",
        median_ms(7, || e.gradient_overlay(hd, (0.0, 0.0), (1920.0, 1080.0), (255, 0, 128, 0.5), (0, 128, 255, 0.5)))
    );
    println!("| {name} | rounded corners 1080p | {:.1} |", median_ms(7, || e.rounded_corners(hd, 40.0)));
    println!("| {name} | 4K scene, 50 annotations (incl. readback) | {:.1} |", median_ms(5, || e.scene(uhd, &anns50)));
    println!("| {name} | 4K scene, 1 annotation (incl. readback) | {:.1} |", median_ms(5, || e.scene(uhd, &anns1)));
}

fn main() {
    let hd = synthetic(1920, 1080);
    let uhd = synthetic(3840, 2160);
    let font = rs2_raster::common::font_bytes();
    println!("| engine | case | median ms |");
    run(&mut SkiaEngine { tf: rs2_raster::skia::typeface(&font) }, &hd, &uhd);
    run(&mut TinyEngine { text: rs2_raster::tiny::Text::new(&font) }, &hd, &uhd);
}
