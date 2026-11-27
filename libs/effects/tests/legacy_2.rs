//! Tests of the legacy effects 18..34 (R3-13 part 2): `$TS` `legacy-1.test.ts` cases for them ported with the same ids,
//! a replay of the default-case oracle goldens, and edge cases (1x1, zero parameters, `$ORIG` defaults).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::chunks_exact_to_as_chunks,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;
mod oracle_support;

use common::obj;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use sx_effects::drawings::{DrawingHost, TextEnvironment};
use sx_effects::{EffectCategory, EffectContext, apply_effect, effect_catalog, legacy_part2_with_host};
use sx_raster::{RgbaImage, Typeface};

/// The 17 ids of this part, in the order of the sorted original file list.
const IDS: [&str; 17] = [
    "DrawBorder",
    "DrawCheckerboard",
    "DrawImage",
    "DrawParticles",
    "DrawText",
    "DrawTextEx",
    "Blur",
    "ColorDepth",
    "EdgeDetect",
    "Emboss",
    "GaussianBlur",
    "Glow",
    "MatrixConvolution",
    "MeanRemoval",
    "Outline",
    "Pixelate",
    "RGBSplit",
];

/// A picture of one colour.
fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(
        w,
        h,
        c.iter().copied().cycle().take((w * h * 4) as usize).collect(),
    )
    .unwrap()
}

/// The RGBA of one pixel.
fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * image.width() + x) * 4) as usize;
    [
        image.data()[i],
        image.data()[i + 1],
        image.data()[i + 2],
        image.data()[i + 3],
    ]
}

/// Red ramps with x, green with y, blue alternates; opaque (the `$TS` `pattern`).
fn pattern(w: u32, h: u32) -> RgbaImage {
    let mut data = Vec::new();
    // One pixel per cell, channel values truncated like a clamped array
    for y in 0..h {
        for x in 0..w {
            // Checkerboard parity alternates the blue channel so neighbours differ.
            let blue = if (x + y) % 2 == 0 { 40 } else { 200 };
            data.extend_from_slice(&[(x * 255 / (w - 1)) as u8, (y * 255 / (h - 1)) as u8, blue, 255]);
        }
    }
    RgbaImage::new(w, h, data).unwrap()
}

/// Sets one pixel.
fn put(image: &RgbaImage, x: u32, y: u32, c: [u8; 4]) -> RgbaImage {
    let mut data = image.data().to_vec();
    let i = ((y * image.width() + x) * 4) as usize;
    data[i..i + 4].copy_from_slice(&c);
    RgbaImage::new(image.width(), image.height(), data).unwrap()
}

/// Applies `legacy.<ty>` with raw JSON values through the catalog.
fn run(ty: &str, values: &str, image: &RgbaImage) -> RgbaImage {
    let raw = obj(values);
    apply_effect(
        effect_catalog(),
        &format!("legacy.{ty}"),
        image,
        Some(&raw),
        &EffectContext::new(false),
    )
    .unwrap()
    .unwrap()
}

/// Whether two pictures are identical.
fn same(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.width() == b.width() && a.height() == b.height() && a.data() == b.data()
}

mod catalog {
    use super::*;

    /// Covers: [F-FX-02]
    #[test]
    fn registers_the_17_ids_in_the_drawing_and_filter_categories() {
        // Each id is a legacy id in its original directory's category
        for id in IDS {
            let effect = effect_catalog().get(&format!("legacy.{id}")).unwrap();
            // Draw* ids live in the drawings category, everything else in filters.
            let expected = if id.starts_with("Draw") {
                EffectCategory::Drawings
            } else {
                EffectCategory::Filters
            };
            assert_eq!(effect.category(), expected, "{id}");
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn every_parameter_key_is_pascal_case_and_has_a_label() {
        // The stored property names are the original's
        for id in IDS {
            for p in effect_catalog()
                .get(&format!("legacy.{id}"))
                .unwrap()
                .parameters()
            {
                assert!(
                    p.key.starts_with(|c: char| c.is_ascii_uppercase()),
                    "{id}.{}",
                    p.key
                );
                assert!(!p.label.is_empty(), "{id}.{}", p.key);
            }
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn the_host_variant_lists_the_same_ids_in_the_same_order() {
        let ids: Vec<String> = legacy_part2_with_host(Arc::new(sx_effects::drawings::NoHost))
            .iter()
            .map(|e| e.id().to_owned())
            .collect();
        let expected: Vec<String> = IDS.iter().map(|i| format!("legacy.{i}")).collect();
        assert_eq!(ids, expected);
    }
}

mod filters {
    use super::*;

    /// Covers: [F-FX-02]
    #[test]
    fn blur_averages_a_window_and_radius_below_3_is_raised_to_3() {
        let flat = solid(6, 6, [90, 80, 70, 255]);
        assert!(same(&run("Blur", r#"{"Radius":5}"#, &flat), &flat));
        // One bright column in a dark picture spreads out
        let mut column = solid(9, 3, [0, 0, 0, 255]);
        // Paint the bright column in the middle
        for y in 0..3 {
            column = put(&column, 4, y, [255, 255, 255, 255]);
        }
        let blurred = run("Blur", r#"{"Radius":3}"#, &column);
        assert!(px(&blurred, 4, 1)[0] < 255);
        assert!(px(&blurred, 3, 1)[0] > 0);
        assert!(same(&run("Blur", r#"{"Radius":1}"#, &column), &blurred));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn color_depth_quantizes_and_gaussian_blur_keeps_flat_and_spreads_a_dot() {
        // One bit per channel can only leave two distinct values per channel.
        let one = run("ColorDepth", r#"{"BitsPerChannel":1}"#, &pattern(6, 6));
        let mut values: Vec<u8> = one
            .data()
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 4 < 3)
            .map(|(_, v)| *v)
            .collect();
        values.sort_unstable();
        values.dedup();
        assert_eq!(values, [0, 255]);
        assert!(same(
            &run("ColorDepth", r#"{"BitsPerChannel":8}"#, &pattern(6, 6)),
            &pattern(6, 6)
        ));
        let flat = run("GaussianBlur", r#"{"Radius":3}"#, &solid(9, 9, [50, 60, 70, 255]));
        assert_eq!(px(&flat, 4, 4), [50, 60, 70, 255]);
        let dot = put(&solid(9, 9, [0, 0, 0, 255]), 4, 4, [255, 255, 255, 255]);
        let out = run("GaussianBlur", r#"{"Radius":2}"#, &dot);
        assert!(px(&out, 4, 4)[0] < 255);
        assert!(px(&out, 5, 4)[0] > 0);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn convolution_filters_keep_flat_pictures_and_give_the_127_base() {
        let flat = solid(5, 5, [100, 100, 100, 255]);
        assert_eq!(px(&run("MeanRemoval", "{}", &flat), 2, 2), [100, 100, 100, 255]);
        assert_eq!(px(&run("EdgeDetect", "{}", &flat), 2, 2)[..3], [127, 127, 127]);
        assert_eq!(px(&run("Emboss", "{}", &flat), 2, 2)[..3], [127, 127, 127]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn matrix_convolution_divides_by_the_factor_and_adds_the_offset() {
        // A flat image stays flat under a normalised kernel, which isolates factor and offset.
        let flat = solid(4, 4, [100, 100, 100, 255]);
        assert_eq!(
            px(&run("MatrixConvolution", "{}", &flat), 1, 1),
            [100, 100, 100, 255]
        );
        let scaled = run("MatrixConvolution", r#"{"X1Y1":2,"Factor":4,"Offset":10}"#, &flat);
        assert_eq!(px(&scaled, 1, 1)[..3], [60, 60, 60]);
        let ramp = pattern(6, 3);
        let shifted = run("MatrixConvolution", r#"{"X0Y1":1,"X1Y1":0}"#, &ramp);
        assert_eq!(px(&shifted, 3, 1)[0], px(&ramp, 2, 1)[0]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn rgb_split_shifts_each_channel_with_clamped_edges_and_premultiplied_alpha() {
        // A distinct per-pixel pattern makes each channel's shift visible.
        let image = pattern(8, 2);
        let out = run(
            "RGBSplit",
            r#"{"OffsetRed":"-2, 0","OffsetGreen":"0, 0","OffsetBlue":"2, 0"}"#,
            &image,
        );
        assert_eq!(px(&out, 3, 0)[0], px(&image, 5, 0)[0]);
        assert_eq!(px(&out, 3, 0)[1], px(&image, 3, 0)[1]);
        assert_eq!(px(&out, 3, 0)[2], px(&image, 1, 0)[2]);
        assert_eq!(px(&out, 0, 0)[2], px(&image, 0, 0)[2]);
        let half = run(
            "RGBSplit",
            r#"{"OffsetRed":"0, 0","OffsetBlue":"0, 0"}"#,
            &solid(2, 2, [200, 100, 50, 128]),
        );
        let t = |v: u32| (v * 128 / 255) as u8;
        assert_eq!(px(&half, 0, 0), [t(200), t(100), t(50), 128]);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn pixelate_averages_cells_and_draws_the_grid_with_a_border_size() {
        let image = pattern(6, 6);
        let out = run("Pixelate", r#"{"Size":3}"#, &image);
        assert_eq!(px(&out, 0, 0), px(&out, 2, 2));
        assert_eq!(px(&out, 3, 3), px(&out, 5, 5));
        assert_ne!(px(&out, 0, 0), px(&out, 3, 0));
        let flat = run("Pixelate", r#"{"Size":4}"#, &solid(8, 8, [9, 8, 7, 255]));
        assert_eq!(px(&flat, 5, 5), [9, 8, 7, 255]);
        // A visible grid changes the picture
        let grid = run("Pixelate", r#"{"Size":3,"BorderSize":1}"#, &image);
        assert!(!same(&grid, &out));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn outline_draws_a_ring_at_the_given_distance_and_outline_only_returns_it_alone() {
        let mut image = solid(9, 9, [0, 0, 0, 0]);
        // A 3x3 opaque block in the middle
        for y in 3..6 {
            for x in 3..6 {
                image = put(&image, x, y, [10, 20, 30, 255]);
            }
        }
        let ring = run(
            "Outline",
            r#"{"Size":1,"Color":"255, 0, 0","OutlineOnly":true}"#,
            &image,
        );
        assert_eq!(px(&ring, 2, 4), [255, 0, 0, 255]);
        assert_eq!(px(&ring, 4, 4)[3], 0);
        assert_eq!(px(&ring, 0, 0)[3], 0);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn a_1x1_picture_goes_through_every_filter_and_keeps_its_size() {
        let one = solid(1, 1, [10, 20, 30, 255]);
        // Each filter must neither panic nor change the size
        for ty in [
            "Blur",
            "ColorDepth",
            "EdgeDetect",
            "Emboss",
            "GaussianBlur",
            "MatrixConvolution",
            "MeanRemoval",
            "Pixelate",
            "RGBSplit",
        ] {
            let out = run(ty, "{}", &one);
            assert_eq!((out.width(), out.height()), (1, 1), "{ty}");
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn glow_with_size_zero_and_opacity_zero_keeps_the_picture() {
        let image = put(&solid(12, 12, [0, 0, 0, 0]), 6, 6, [255, 255, 255, 255]);
        let out = run("Glow", r#"{"Opacity":0,"Size":0}"#, &image);
        assert_eq!((out.width(), out.height()), (12, 12));
        assert_eq!(px(&out, 6, 6), [255, 255, 255, 255]);
    }
}

mod drawings {
    use super::*;

    /// Covers: [F-FX-02]
    #[test]
    fn image_loading_drawings_return_the_picture_without_an_asset_reader() {
        let image = solid(8, 8, [1, 2, 3, 255]);
        // Without an asset reader the image cannot be found
        assert!(same(
            &run("DrawImage", r#"{"ImageLocation":"x.png"}"#, &image),
            &image
        ));
        assert!(same(
            &run("DrawImage", r#"{"ImageLocation":"x.png","Opacity":0}"#, &image),
            &image
        ));
        assert!(same(
            &run(
                "DrawImage",
                r#"{"ImageLocation":"x.png","SizeMode":"AbsoluteSize"}"#,
                &image
            ),
            &image
        ));
        assert!(same(&run("DrawParticles", "{}", &image), &image));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn text_drawings_leave_the_picture_alone_without_a_font() {
        let image = solid(40, 20, [1, 2, 3, 255]);
        assert!(same(&run("DrawText", "{}", &image), &image));
        assert!(same(&run("DrawTextEx", "{}", &image), &image));
        assert!(same(&run("DrawText", r#"{"Text":""}"#, &image), &image));
    }

    /// Covers: [F-FX-02]
    #[test]
    fn border_draws_only_on_the_edges_and_a_checkerboard_changes_the_picture() {
        let image = solid(20, 20, [1, 2, 3, 255]);
        let border = run(
            "DrawBorder",
            r#"{"Type":"Outside","Size":2,"Color":"255, 0, 0"}"#,
            &image,
        );
        // Outside: the canvas grows by twice the size
        assert_eq!((border.width(), border.height()), (24, 24));
        let inside = run(
            "DrawBorder",
            r#"{"Type":"Inside","Size":2,"Color":"255, 0, 0","DashStyle":"Solid"}"#,
            &image,
        );
        assert_eq!(px(&inside, 0, 10), [255, 0, 0, 255]);
        assert_eq!(px(&inside, 10, 10), [1, 2, 3, 255]);
        // The pattern sits behind the picture, so only a transparent picture shows it
        let clear = solid(20, 20, [0, 0, 0, 0]);
        let board = run("DrawCheckerboard", "{}", &clear);
        assert!(!same(&board, &clear));
    }

    /// A font from a system location or the text spike; `None` when the machine has none.
    fn font() -> Option<Typeface> {
        let spike = format!(
            "{}/../../spikes/rs4-text/fonts/NotoSans.ttf",
            env!("CARGO_MANIFEST_DIR")
        );
        [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/Library/Fonts/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            spike.as_str(),
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .and_then(|bytes| Typeface::from_bytes(&bytes).ok())
    }

    /// A host with one typeface.
    struct Host(Typeface);

    impl DrawingHost for Host {
        fn typeface(&self, _f: &str, _b: bool, _i: bool) -> Option<Typeface> {
            Some(self.0.clone())
        }

        fn environment(&self) -> TextEnvironment {
            TextEnvironment::epoch()
        }
    }

    /// Covers: [F-FX-02]
    #[test]
    fn text_with_a_font_changes_the_picture() {
        // Reported as not verified when the machine has no font
        let Some(typeface) = font() else {
            println!("NOT VERIFIED: no font on this machine");
            return;
        };
        let effects = legacy_part2_with_host(Arc::new(Host(typeface)));
        let image = solid(200, 60, [255, 255, 255, 255]);
        // Both text effects draw something with the default text
        for id in ["legacy.DrawText", "legacy.DrawTextEx"] {
            let effect = effects.iter().find(|e| e.id() == id).unwrap();
            let raw = obj(r#"{"Text":"Hello"}"#);
            let values = sx_effects::resolve_values(effect.parameters(), Some(&raw));
            let out = effect.apply(&image, &values, &EffectContext::new(false)).unwrap();
            assert!(!same(&out, &image), "{id}");
        }
    }
}

mod golden {
    use super::*;

    /// Covers: [F-FX-02]
    #[test]
    fn default_cases_match_the_oracle_goldens() {
        let state = Arc::new(AtomicU32::new(7));
        let mut failures = Vec::new();
        // Each legacy effect has a default-case golden
        for id in IDS {
            // Draw* fixtures are stored in a separate folder from the filter fixtures.
            let folder = if id.starts_with("Draw") {
                "drawings"
            } else {
                "filters"
            };
            let fixture = oracle_support::load(folder, &format!("legacy.{id}"));
            let source = oracle_support::source_of(&fixture);
            let raw = obj("{}");
            let out = apply_effect(
                effect_catalog(),
                &format!("legacy.{id}"),
                &source,
                Some(&raw),
                &oracle_support::lcg_context(&state),
            )
            .unwrap()
            .unwrap();
            // Skia parity of gradients and dashes is approximate
            let (delta, ratio) = match id {
                "DrawBorder" | "Glow" | "Pixelate" => (24, 0.1),
                _ => (2, 0.0),
            };
            // A mismatch against the golden is collected so all failures print together.
            if let Some(reason) = oracle_support::compare(&out, &fixture["results"]["default"], delta, ratio)
            {
                failures.push(format!("{id}: {reason}"));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }
}
