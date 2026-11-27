//! Encoder benchmarks (card R3-18): PNG and JPEG of a 4K picture and a 100-frame GIF.
//!
//! Original: none. Ported from: `$TS packages/canvaskit/bench/encode.bench.ts` (same sizes, same options).
// Benchmarks may unwrap: a failure aborts the run, which is what we want.
#![allow(clippy::unwrap_used, missing_docs)]

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use sx_codecs::{JpegOptions, PngOptions, encode_jpeg, encode_png, gif};
use sx_raster::RgbaImage;
use sx_test_support::bench::{UHD_4K, test_picture};

/// Builds a picture from the shared generator.
fn picture(width: u32, height: u32) -> RgbaImage {
    RgbaImage::new(width, height, test_picture(width, height)).unwrap()
}

/// `encode > png 4k (level 1)`, `encode > jpeg 4k (quality 90)`, `encode > gif 100 frames 320x180 (adaptive)`.
fn encode(c: &mut Criterion) {
    let mut group = c.benchmark_group("encode");
    // The `$TS` benches run 3 iterations; criterion needs at least 10 samples.
    group.sample_size(10);
    let big = picture(UHD_4K.0, UHD_4K.1);
    // PNG at zlib level 1, the ShareX setting default.
    group.bench_function("png 4k (level 1)", |b| {
        let options = PngOptions {
            compression_level: 1,
            ..PngOptions::default()
        };
        b.iter(|| encode_png(black_box(&big), &options).unwrap());
    });
    // JPEG at quality 90.
    group.bench_function("jpeg 4k (quality 90)", |b| {
        let options = JpegOptions {
            quality: 90,
            ..JpegOptions::default()
        };
        b.iter(|| encode_jpeg(black_box(&big), &options));
    });
    // 100 distinct small frames: shift red per frame so the quantiser cannot reuse work.
    let frames: Vec<RgbaImage> = (0..100u32)
        .map(|i| {
            let mut data = test_picture(320, 180);
            // Red is the first byte of every pixel.
            for red in data.iter_mut().step_by(4) {
                *red = red.wrapping_add((i * 2) as u8);
            }
            RgbaImage::new(320, 180, data).unwrap()
        })
        .collect();
    // Quantise and append every frame, then write the file (the `$TS` builder loop).
    group.bench_function("gif 100 frames 320x180 (adaptive)", |b| {
        b.iter(|| {
            let mut builder = gif::AnimatedGifBuilder::new(gif::AnimatedGifOptions::default());
            // Each frame is quantised on its own.
            for frame in &frames {
                let indexed = gif::quantize_image(black_box(frame), "Adaptive").unwrap();
                builder.add_frame(&indexed, None).unwrap();
            }
            builder.finish()
        });
    });
    group.finish();
}

criterion_group!(benches, encode);
criterion_main!(benches);
