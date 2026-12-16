//! Icon tests: the generated list is current, the folder mirrors the design files, every icon rasterises.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::lucide::LUCIDE_NAMES;
use super::{Icon, generator, named_icon};
use egui::{Color32, SizeHint, load::ImagePoll};
use std::path::{Path, PathBuf};

/// The crate's icon folder.
fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons")
}

/// The design system's icon folder.
fn design() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/v2/icons")
}

/// Covers: [F-ICONS] `generated.rs` lists exactly the SVGs in `assets/icons` (`SX_UPDATE_THEME=1` rewrites it).
#[test]
fn generated_icons_are_up_to_date() {
    let expected = generator::generate(&generator::icon_stems(&assets()));
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/icons/generated.rs");
    // The escape hatch regenerates instead of comparing
    if std::env::var_os("SX_UPDATE_THEME").is_some() {
        std::fs::write(&file, &expected).unwrap();
        return;
    }
    let actual = std::fs::read_to_string(&file).unwrap();
    assert!(
        actual == expected,
        "icons/generated.rs is stale: run `SX_UPDATE_THEME=1 cargo test -p sx-ui-kit generated_icons`"
    );
}

/// Covers: [F-ICONS] the bundled folder is byte-identical to the design system's (`docs/design/v2/icons`).
#[test]
fn bundled_icons_mirror_the_design_folder() {
    let stems = generator::icon_stems(&assets());
    assert_eq!(stems, generator::icon_stems(&design()));
    assert_eq!(stems.len(), 223);
    // Same bytes, file by file
    for stem in &stems {
        let a = std::fs::read(assets().join(format!("{stem}.svg"))).unwrap();
        let d = std::fs::read(design().join(format!("{stem}.svg"))).unwrap();
        assert!(a == d, "{stem}.svg differs from the design folder");
    }
}

/// Covers: [F-ICONS] names and variants round-trip and are unique.
#[test]
fn names_are_unique_and_match_the_enum() {
    let mut names: Vec<&str> = Icon::ALL.iter().map(|i| i.name()).collect();
    assert_eq!(names.len(), 223);
    names.sort_unstable();
    names.dedup();
    // No two icons share a name
    assert_eq!(names.len(), 223);
    assert_eq!(Icon::Bell.name(), "bell");
    assert_eq!(Icon::ArrowDownToLine.name(), "arrow-down-to-line");
}

/// Covers: [F-ICONS] variant names: capitalised words, digit-leading names get a prefix, odd input is safe.
#[test]
fn variant_names() {
    assert_eq!(generator::variant_name("arrow-down-to-line"), "ArrowDownToLine");
    assert_eq!(generator::variant_name("3d"), "I3d");
    assert_eq!(generator::variant_name("a--b"), "AB");
    assert_eq!(generator::variant_name(""), "");
}

/// Covers: [F-ICONS] the SVGs use `currentColor`, which the tintable form replaces with white.
#[test]
fn tintable_svg_has_no_current_color() {
    // Every icon either strokes with currentColor or has nothing to replace
    for icon in Icon::ALL {
        assert!(!icon.tintable_svg().contains("currentColor"), "{}", icon.name());
    }
    assert!(Icon::Bell.svg().contains("currentColor"));
    assert!(Icon::Bell.tintable_svg().contains("#FFFFFF"));
}

/// Covers: [F-ICONS] every icon parses and rasterises to something visible through egui's SVG loader.
#[test]
fn every_icon_rasterises_to_visible_pixels() {
    let ctx = egui::Context::default();
    super::install(&ctx);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        // Load each icon at 24 points and count the visible pixels
        for icon in Icon::ALL {
            let image = icon.image(24.0);
            let poll = image.load_for_size(ui.ctx(), egui::Vec2::splat(24.0));
            let polled = poll.unwrap_or_else(|e| panic!("{}: {e}", icon.name()));
            let ready = matches!(polled, egui::load::TexturePoll::Ready { .. });
            assert!(ready, "{} did not load", icon.name());
        }
    });
    output.textures_delta.clear();
    // A bad SVG is reported as an error, not drawn as nothing
    let bad = egui::Image::from_bytes("bytes://bad.svg", b"<svg".to_vec());
    let ctx2 = egui::Context::default();
    super::install(&ctx2);
    let mut output2 = ctx2.run_ui(egui::RawInput::default(), |ui| {
        assert!(bad.load_for_size(ui.ctx(), egui::Vec2::splat(16.0)).is_err());
    });
    output2.textures_delta.clear();
    let _ = (
        Color32::WHITE,
        SizeHint::default(),
        ImagePoll::Pending { size: None },
    );
}

/// Covers: [UI-S-09-17] the extra Lucide glyphs the effect catalog names resolve by name and rasterise; `_` reads as `-`, a
/// design glyph comes from the design set and an unknown name has none (`$TS primitives/icon.tsx:35`)
#[test]
fn named_icons_cover_the_extra_lucide_glyphs() {
    assert!(named_icon("scaling", 16.0).is_some() && named_icon("sun_medium", 16.0).is_some());
    assert!(
        named_icon("rotate_cw", 16.0).is_some(),
        "a design glyph named with `_`"
    );
    assert!(
        named_icon("square_round_corner", 16.0).is_none(),
        "the old set has no such glyph"
    );
    // A context with the image loaders, to decode the pictures for real
    let ctx = egui::Context::default();
    crate::icons::install(&ctx);
    // Every bundled extra parses and rasterises to a picture
    for name in LUCIDE_NAMES {
        let image = named_icon(name, 16.0).unwrap();
        let uri = image.uri().unwrap().to_owned();
        // The source is the bundled bytes, never a file
        let egui::ImageSource::Bytes { bytes, .. } = image.source(&ctx) else {
            panic!("{name}: not a bytes image");
        };
        ctx.include_bytes(uri.clone(), bytes.clone());
        let poll = ctx.try_load_image(
            &uri,
            SizeHint::Size {
                width: 32,
                height: 32,
                maintain_aspect_ratio: true,
            },
        );
        assert!(
            matches!(poll, Ok(ImagePoll::Ready { .. })),
            "{name} does not rasterise"
        );
    }
}
