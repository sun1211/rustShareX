//! Theme tests: the generated file is current, tokens read back correctly, the style is applied.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::generated::{self, DARK, LIGHT, TEXT_TOKENS};
use super::{Accent, Mode, Theme, generator as gen_, get_palette, get_text_style};
use egui::{Color32, TextStyle};

/// The design file, read from the repository.
fn design_html() -> String {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/v2/sharex-design.html");
    std::fs::read_to_string(path).unwrap()
}

/// Covers: [F-DESIGN-TOKENS] `generated.rs` equals what the generator makes of the design HTML
/// (`SX_UPDATE_THEME=1` rewrites it).
#[test]
fn generated_theme_is_up_to_date() {
    let expected = gen_::generate(&design_html());
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/theme/generated.rs");
    // The escape hatch regenerates instead of comparing
    if std::env::var_os("SX_UPDATE_THEME").is_some() {
        std::fs::write(&file, &expected).unwrap();
        return;
    }
    let actual = std::fs::read_to_string(&file).unwrap();
    assert!(
        actual == expected,
        "generated.rs is stale: run `SX_UPDATE_THEME=1 cargo test -p sx-ui-kit generated_theme`"
    );
}

/// Covers: [F-DESIGN-TOKENS] colours the generator could not parse would show as magenta; there are none.
#[test]
fn no_colour_failed_to_parse() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/theme/generated.rs"),
    )
    .unwrap();
    assert!(!text.contains("from_rgb(255, 0, 255)"));
}

/// Covers: [F-DESIGN-TOKENS] spot values of both themes equal the design file.
#[test]
fn palettes_match_the_design_file() {
    // Dark
    assert_eq!(DARK.bg_app, Color32::from_rgb(0x13, 0x14, 0x17));
    assert_eq!(DARK.text, Color32::from_rgb(0xEC, 0xED, 0xF0));
    // Light overrides the colours and keeps what it does not override (task colours are shared)
    assert_eq!(LIGHT.bg_app, Color32::from_rgb(0xF2, 0xF3, 0xF6));
    assert_eq!(LIGHT.task_cancel, DARK.task_cancel);
    // A translucent token is stored premultiplied: rgba(8,9,12,.46) -> alpha 117
    assert_eq!(DARK.scrim.a(), 117);
    assert_eq!(DARK.scrim.r(), 4);
    // The mode picks the palette
    assert_eq!(get_palette(Mode::Light), &LIGHT);
    assert_eq!(get_palette(Mode::Dark), &DARK);
}

/// Covers: [F-DESIGN-TOKENS] sizes and durations are converted to points and seconds.
#[test]
fn dimensions_match_the_design_file() {
    assert_eq!(generated::SPACE_8, 8.0);
    assert_eq!(generated::RADIUS_SM, 6.0);
    assert_eq!(generated::H_MD, 34.0);
    assert_eq!(generated::ICON_MD, 16.0);
    assert_eq!(generated::TOOLBAR_BUTTON, 36.0);
    // 120ms is 0.12 s
    assert!((generated::DURATION_FAST - 0.12).abs() < 1e-9);
    assert_eq!(generated::ICON_STROKE, 1.75);
}

/// Covers: [F-DESIGN-TOKENS] the type scale has every step with its size, line height, weight and tracking.
#[test]
fn type_scale_matches_the_design_file() {
    assert_eq!(TEXT_TOKENS.len(), 10);
    let body = TEXT_TOKENS.iter().find(|t| t.name == "body").unwrap();
    assert_eq!(
        (body.size, body.line, body.weight, body.tracking),
        (13.0, 18.0, 400, 0.0)
    );
    let display = TEXT_TOKENS.iter().find(|t| t.name == "display").unwrap();
    assert_eq!(
        (display.size, display.weight, display.tracking),
        (30.0, 700, -0.02)
    );
    // The hyphenated name survives
    assert!(TEXT_TOKENS.iter().any(|t| t.name == "body-lg"));
}

/// Covers: [F-DESIGN-TOKENS] the parser only reads the two token blocks and handles malformed lines.
#[test]
fn parser_edge_cases() {
    let html = ":root {\n  --sx-a: 4px;\n  --sx-bad 5px;\n  --sx-c: 3px\n}\n.x { --sx-z: 1px; }\n:root[data-theme=\"light\"] {\n  --sx-a: 9px;\n}\n";
    let (dark, light) = gen_::parse(html);
    // Only the well-formed property of the dark block
    assert_eq!(dark.len(), 1);
    assert_eq!(dark.get("a").map(String::as_str), Some("4px"));
    // The light block overrides
    assert_eq!(light.get("a").map(String::as_str), Some("9px"));
    // Empty input has no tokens
    assert!(gen_::parse("").0.is_empty());
}

/// Covers: [F-DESIGN-TOKENS] applying a theme sets egui's visuals, text styles and spacing from the tokens.
#[test]
fn apply_sets_visuals_text_styles_and_spacing() {
    let ctx = egui::Context::default();
    let theme = Theme::with_accent_color(Mode::Light, Color32::from_rgb(0x09, 0xAA, 0xFF));
    theme.apply(&ctx);
    let style = ctx.global_style();
    // The panel colour is the palette's, and the mode flag follows
    assert_eq!(style.visuals.panel_fill, LIGHT.bg_panel);
    assert!(!style.visuals.dark_mode);
    // The built-in body style has the design's 13 px, and the named styles exist
    assert_eq!(style.text_styles[&TextStyle::Body].size, 13.0);
    assert_eq!(style.text_styles[&get_text_style("display")].size, 30.0);
    assert_eq!(style.spacing.item_spacing.x, 8.0);
    // Widgets read the theme back
    assert_eq!(Theme::current(&ctx), theme);
    // A fresh context reports the default theme
    assert_eq!(Theme::current(&egui::Context::default()), Theme::default());
    assert_eq!(Theme::default().accent, Accent::default_accent());
}

/// Covers: [F-WEIGHT] every text token of the design draws in the family of its own weight: heading and title 600, label 500,
/// display 700, body 400 (`--sx-text-*-weight`); mono stays the monospace family. egui's built-in `Heading` is the
/// design's `heading` token and `Button` its `label` token.
#[test]
fn text_styles_carry_the_weight_of_their_token() {
    // Every token of the type scale
    // The family of a style carries the weight of its token
    use crate::fonts::weight_family;
    use crate::theme::generated::TEXT_TOKENS;
    let ctx = egui::Context::default();
    Theme::default().apply(&ctx);
    let style = ctx.global_style();
    // One check per token
    for token in TEXT_TOKENS {
        let font = &style.text_styles[&get_text_style(token.name)];
        // The mono style keeps egui's monospace family; the others take the weight family
        let want = if token.name == "mono" {
            egui::FontFamily::Monospace
        } else {
            weight_family(token.weight)
        };
        assert_eq!(font.family, want, "{} ({})", token.name, token.weight);
    }
    // The built-in styles egui widgets use
    assert_eq!(style.text_styles[&TextStyle::Heading].family, weight_family(600));
    assert_eq!(style.text_styles[&TextStyle::Button].family, weight_family(500));
    assert_eq!(style.text_styles[&TextStyle::Body].family, weight_family(400));
}

/// Covers: [F-WEIGHT] applying a theme makes the weight families usable: a window that never called `fonts::install` can
/// still resolve glyphs at every design weight (otherwise `Theme::apply`'s tofu policy draws boxes for all text).
#[test]
fn apply_makes_the_weight_families_usable() {
    use crate::fonts::weight_family;
    let mut harness = egui_kittest::Harness::new_ui(|ui| {
        Theme::default().apply(ui.ctx());
        // Text at four of the design weights
        for weight in [400, 500, 600, 700] {
            ui.label(egui::RichText::new("Save changes").family(weight_family(weight)));
        }
    });
    harness.run();
    // Painting a frame is what resolves the glyphs; ask the font set itself
    for weight in [400, 450, 500, 600, 700] {
        let font = egui::FontId::new(13.0, weight_family(weight));
        let ok = harness.ctx.fonts_mut(|f| f.has_glyphs(&font, "Save changes"));
        assert!(ok, "weight {weight} has no glyphs after Theme::apply");
    }
}

/// Covers: [F-SHADOW] the four elevation shadows of both themes are the design's `--sx-shadow-*` values (sharex-design.html
/// :139-142 dark, :177-180 light), with their negative spread.
#[test]
fn shadows_match_the_design_file() {
    use super::generated::{DARK_SHADOWS, LIGHT_SHADOWS};
    let html = design_html();
    // `--sx-shadow-md: 0 8px 24px -4px rgba(0,0,0,.50)` is the dark medium shadow
    assert!(html.contains("--sx-shadow-md: 0 8px 24px -4px rgba(0,0,0,.50);"));
    let md = DARK_SHADOWS.md;
    assert_eq!((md.dx, md.dy, md.blur, md.spread), (0.0, 8.0, 24.0, -4.0));
    // 50 % black, stored premultiplied: alpha 128 (.50 x 255 rounded)
    assert_eq!(md.color, Color32::from_rgba_premultiplied(0, 0, 0, 128));
    // The extra-small shadow has no spread
    let xs = DARK_SHADOWS.xs;
    assert_eq!((xs.dy, xs.blur, xs.spread), (1.0, 2.0, 0.0));
    // Light: the large one is `0 18px 48px -10px rgba(20,24,40,.22)`
    let lg = LIGHT_SHADOWS.lg;
    assert_eq!((lg.dy, lg.blur, lg.spread), (18.0, 48.0, -10.0));
    assert_eq!(lg.color.a(), 56);
}
