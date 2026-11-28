//! Colour and emoji picker logic. Ported from `$TS packages/ui-dom/test/editor-pickers.test.tsx`.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use sx_feature_editor::colors::{PALETTE, Rgba, css_color, format_hex, parse_hex, with_opacity};
use sx_feature_editor::emoji::{EMOJI_COUNT, emoji_summary, emoji_text, groups, search_emoji};

/// Covers: [F-ED-26][S-ED-06] hex parsing and formatting round-trip, bad text is refused
#[test]
fn hex_parse_and_format() {
    // Opaque six digit form
    assert_eq!(
        parse_hex("#F23C3C"),
        Some(Rgba {
            r: 242,
            g: 60,
            b: 60,
            a: 255
        })
    );
    // Eight digit form carries alpha first
    assert_eq!(
        parse_hex("#80FF0000"),
        Some(Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 128
        })
    );
    assert_eq!(
        parse_hex("Transparent"),
        Some(Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0
        })
    );
    assert_eq!(parse_hex("nope"), None);
    assert_eq!(
        format_hex(Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 0
        }),
        "#00010203"
    );
    assert_eq!(
        format_hex(Rgba {
            r: 242,
            g: 60,
            b: 60,
            a: 255
        }),
        "#F23C3C"
    );
    assert_eq!(css_color("#80FF0000"), "rgba(255,0,0,0.502)");
    assert_eq!(css_color("bad"), "transparent");
    assert_eq!(PALETTE.len(), 24);
    assert_eq!(PALETTE[0], "#00000000");
}

/// Covers: [F-ED-26] opacity 50 on red gives #80FF0000
#[test]
fn opacity_applies_to_alpha() {
    assert_eq!(with_opacity("#FF0000", 50), "#80FF0000");
    assert_eq!(with_opacity("garbage", 50), "garbage");
}

/// Covers: [S-ED-06] the emoji catalog, search, groups and summary
#[test]
fn emoji_catalog_search_and_summary() {
    assert_eq!(EMOJI_COUNT, 1595);
    assert_eq!(groups().len(), 9);
    let all = search_emoji("", "All");
    assert_eq!(all.len(), 1595);
    assert_eq!(emoji_text(&all[0]), "😀");
    // Search is case insensitive over name and keywords
    assert!(
        search_emoji("GRINNING", "All")
            .iter()
            .any(|e| e.name == "grinning face")
    );
    assert!(search_emoji("zzzzqq", "All").is_empty());
    assert_eq!(emoji_summary("", "All", 1595), "Browse emojis");
    assert_eq!(emoji_summary("", "Flags", 3), "Flags • 3 emojis");
    assert_eq!(emoji_summary("cat", "All", 4), "Search results • 4 matches");
}

/// Covers: [F-ED-26][S-ED-05] the three placements: center keeps the canvas, below and right grow it by the image size
#[test]
fn incoming_image_placements() {
    use sx_editor_core::{EditorCore, ImageEditorOptions};
    use sx_feature_editor::insert_image::{InsertPlacement, incoming_size_text, place_incoming_image};
    use sx_raster::RgbaImage;
    let solid = |w: u32, h: u32| RgbaImage::new(w, h, vec![255; (w * h * 4) as usize]).unwrap();
    let fresh = || {
        let mut core = EditorCore::new(ImageEditorOptions::default());
        core.load_image(solid(100, 80));
        core
    };
    assert_eq!(incoming_size_text(40, 30), "Incoming image: 40 x 30px");
    // Center keeps the canvas
    let mut core = fresh();
    assert!(place_incoming_image(
        &mut core,
        solid(40, 30),
        InsertPlacement::Center,
        ""
    ));
    assert_eq!(core.canvas_size(), (100, 80));
    assert_eq!(core.annotations().len(), 1);
    // Below grows the height by the image height
    let mut core = fresh();
    assert!(place_incoming_image(
        &mut core,
        solid(40, 30),
        InsertPlacement::Below,
        ""
    ));
    assert_eq!(core.canvas_size(), (100, 110));
    // Right grows the width by the image width
    let mut core = fresh();
    assert!(place_incoming_image(
        &mut core,
        solid(40, 30),
        InsertPlacement::Right,
        ""
    ));
    assert_eq!(core.canvas_size(), (140, 80));
    // An empty canvas just loads the image
    let mut core = EditorCore::new(ImageEditorOptions::default());
    assert!(place_incoming_image(
        &mut core,
        solid(40, 30),
        InsertPlacement::Below,
        ""
    ));
    assert_eq!(core.canvas_size(), (40, 30));
    assert!(core.annotations().is_empty());
}
