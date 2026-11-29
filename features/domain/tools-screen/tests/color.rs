//! The colour picker's field, boxes and service. Ported from `$TS packages/core/test/features/tools/color-picker.test.ts`
//! and `packages/core/test/services/color-picker-services.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_color::{Rgba, STANDARD_COLORS};
use sx_feature_tools_screen::color::boxes::{
    color_box_values, color_from_cmyk_boxes, color_from_decimal_box, color_from_hex_text,
    color_from_hsb_boxes, color_from_rgb_boxes,
};
use sx_feature_tools_screen::color::field::{
    DrawStyle, color_from_field, color_from_hsv, field_pixel, field_point, slider_position,
};
use sx_feature_tools_screen::color::service::{
    ColorCopyKind, ColorPickerService, EyedropperPoll, MemoryColorSettings, ScreenEyedropper, color_copy_text,
};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::RecordingClipboard;

const RED: Rgba = c(255, 0, 0, 255);

const fn c(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

fn opaque(r: u8, g: u8, b: u8) -> Rgba {
    c(r, g, b, 255)
}

/// Covers: [F-T-03][S-COM-06]
#[test]
fn hsv_conversion_covers_the_six_sextants_wraps_the_hue_and_clamps_the_rest() {
    // Scenario: the primary and secondary colours around the wheel
    let wheel: Vec<Rgba> = (0..6)
        .map(|i| color_from_hsv(f64::from(i) / 6.0, 1.0, 1.0, 255))
        .collect();
    assert_eq!(
        wheel,
        vec![
            opaque(255, 0, 0),
            opaque(255, 255, 0),
            opaque(0, 255, 0),
            opaque(0, 255, 255),
            opaque(0, 0, 255),
            opaque(255, 0, 255)
        ]
    );
    // Hue 1 wraps to 0, a negative hue wraps back, over-range saturation clamps, alpha is kept
    assert_eq!(color_from_hsv(1.0, 1.0, 1.0, 255), RED);
    assert_eq!(color_from_hsv(-1.0 / 6.0, 1.0, 1.0, 255), opaque(255, 0, 255));
    assert_eq!(color_from_hsv(0.0, 5.0, 2.0, 255), RED);
    assert_eq!(color_from_hsv(0.0, 1.0, 1.0, 128).a, 128);
}

/// Covers: [F-T-03][S-COM-06]
#[test]
fn each_mode_maps_field_and_slider_pointers_to_colours_and_back_to_positions() {
    // Scenario: for every mode, pick on the field then on the slider, and the marker positions follow
    let start = opaque(255, 0, 0);
    // Hue: field x = saturation, y = 1 - brightness; slider = 1 - hue
    assert_eq!(
        color_from_field(DrawStyle::Hue, start, 0.0, 0.0, false),
        opaque(255, 255, 255)
    );
    assert_eq!(
        color_from_field(DrawStyle::Hue, start, 1.0, 1.0, false),
        opaque(0, 0, 0)
    );
    // A sixth down the slider is hue 5/6 (magenta); the top is hue 1, which wraps to red
    assert_eq!(
        color_from_field(DrawStyle::Hue, start, 0.0, 1.0 / 6.0, true),
        opaque(255, 0, 255)
    );
    assert_eq!(
        color_from_field(DrawStyle::Hue, opaque(0, 0, 255), 0.0, 0.0, true),
        opaque(255, 0, 0)
    );
    assert_eq!(field_point(DrawStyle::Hue, start), (1.0, 0.0));
    assert_eq!(slider_position(DrawStyle::Hue, start), 1.0);
    // The brightness slider keeps hue and saturation: its top is full brightness of the same red
    assert_eq!(
        color_from_field(DrawStyle::Brightness, start, 0.0, 0.0, true),
        opaque(255, 0, 0)
    );
    assert_eq!(
        color_from_field(DrawStyle::Brightness, start, 0.0, 1.0, true),
        opaque(0, 0, 0)
    );
    assert_eq!(
        color_from_field(DrawStyle::Saturation, start, 0.5, 0.0, false).a,
        255
    );
    // The RGB modes keep the third channel and set the other two; the slider sets the named one
    let base = opaque(10, 20, 30);
    assert_eq!(
        color_from_field(DrawStyle::Red, base, 1.0, 0.0, false),
        opaque(10, 255, 255)
    );
    assert_eq!(
        color_from_field(DrawStyle::Green, base, 0.0, 0.0, false),
        opaque(255, 20, 0)
    );
    assert_eq!(
        color_from_field(DrawStyle::Blue, base, 1.0, 1.0, false),
        opaque(255, 0, 30)
    );
    assert_eq!(
        color_from_field(DrawStyle::Red, base, 0.0, 0.0, true),
        opaque(255, 20, 30)
    );
    assert_eq!(
        color_from_field(DrawStyle::Green, base, 0.0, 1.0, true),
        opaque(10, 0, 30)
    );
    assert_eq!(
        color_from_field(DrawStyle::Blue, base, 0.0, 0.5, true),
        opaque(10, 20, 128)
    );
    // Where the colour sits in the field
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
    assert!(near(
        field_point(DrawStyle::Red, opaque(255, 51, 102)),
        (0.4, 0.8)
    ));
    assert!(near(
        field_point(DrawStyle::Green, opaque(51, 255, 102)),
        (0.4, 0.8)
    ));
    assert!(near(
        field_point(DrawStyle::Blue, opaque(51, 102, 255)),
        (0.2, 0.6)
    ));
    assert_eq!(field_point(DrawStyle::Saturation, opaque(0, 255, 0)).1, 0.0);
    assert_eq!(field_point(DrawStyle::Brightness, opaque(0, 255, 0)).1, 0.0);
    let positions: Vec<f64> = [
        DrawStyle::Saturation,
        DrawStyle::Brightness,
        DrawStyle::Red,
        DrawStyle::Green,
        DrawStyle::Blue,
    ]
    .into_iter()
    .map(|s| slider_position(s, RED))
    .collect();
    assert_eq!(positions, vec![0.0, 0.0, 0.0, 1.0, 1.0]);
    assert_eq!(DrawStyle::ALL.len(), 6);
}

/// Covers: [F-T-03][S-COM-06]
#[test]
fn the_drawn_pixels_of_the_field_and_slider_follow_the_mode() {
    // Scenario: corners of the field and slider per mode
    let base = opaque(51, 102, 153);
    assert_eq!(
        field_pixel(DrawStyle::Hue, RED, 1.0, 0.0, false),
        opaque(255, 0, 0)
    );
    assert_eq!(field_pixel(DrawStyle::Hue, RED, 0.0, 1.0, false), opaque(0, 0, 0));
    assert_eq!(field_pixel(DrawStyle::Hue, RED, 0.0, 0.0, true), RED);
    // Saturation and brightness fields start from the pure colour
    assert_eq!(
        field_pixel(DrawStyle::Saturation, RED, 0.0, 0.0, false),
        opaque(255, 0, 0)
    );
    assert_eq!(
        field_pixel(DrawStyle::Brightness, RED, 0.0, 0.0, false),
        opaque(255, 0, 0)
    );
    assert_eq!(
        field_pixel(DrawStyle::Saturation, RED, 0.0, 0.0, true),
        opaque(255, 0, 0)
    );
    assert_eq!(
        field_pixel(DrawStyle::Brightness, RED, 0.0, 1.0, true),
        opaque(0, 0, 0)
    );
    assert_eq!(
        field_pixel(DrawStyle::Red, base, 1.0, 0.0, false),
        opaque(51, 255, 255)
    );
    assert_eq!(
        field_pixel(DrawStyle::Green, base, 0.0, 0.0, false),
        opaque(255, 102, 0)
    );
    assert_eq!(
        field_pixel(DrawStyle::Blue, base, 1.0, 1.0, false),
        opaque(255, 0, 153)
    );
    assert_eq!(
        field_pixel(DrawStyle::Red, base, 0.0, 0.0, true),
        opaque(255, 102, 153)
    );
    assert_eq!(
        field_pixel(DrawStyle::Green, base, 0.0, 1.0, true),
        opaque(51, 0, 153)
    );
    assert_eq!(
        field_pixel(DrawStyle::Blue, base, 0.0, 0.0, true),
        opaque(51, 102, 255)
    );
}

/// Covers: [F-T-03][S-COM-06]
#[test]
fn every_box_shows_its_model_as_whole_numbers() {
    // Scenario: orange with half alpha
    let v = color_box_values(c(255, 128, 0, 128));
    assert_eq!(
        (v.red, v.green, v.blue, v.alpha, v.hue, v.saturation, v.brightness),
        (255, 128, 0, 128, 30, 100, 100)
    );
    assert_eq!((v.cyan, v.magenta, v.yellow, v.key), (0, 50, 100, 0));
    assert_eq!((v.hex.as_str(), v.decimal), ("#FF8000", 16_744_448));
    // The name is the nearest known colour: pure red is "Red"
    assert_eq!(color_box_values(RED).name, "Red");
}

/// Covers: [F-T-03][S-COM-06]
#[test]
fn editing_one_model_recomputes_the_colour() {
    // Scenario: each box group with values that map to red
    assert_eq!(color_from_rgb_boxes(255, 0, 0, 255), RED);
    assert_eq!(color_from_rgb_boxes(300, -5, 0, 255), RED);
    assert_eq!(color_from_hsb_boxes(0, 100, 100, 255), RED);
    assert_eq!(color_from_hsb_boxes(120, 100, 100, 255), opaque(0, 255, 0));
    assert_eq!(color_from_cmyk_boxes(0, 100, 100, 0, 255), RED);
    assert_eq!(color_from_decimal_box(16_711_680), RED);
}

/// Covers: [F-T-03][S-COM-06]
#[test]
fn hex_text_six_digits_are_rgb_eight_are_rgba_anything_else_keeps_the_old_colour() {
    // Scenario: valid forms and partial typing
    assert_eq!(color_from_hex_text("#FF0000"), Some(RED));
    assert_eq!(color_from_hex_text("  ff0000 "), Some(RED));
    assert_eq!(color_from_hex_text("#FF000080"), Some(c(255, 0, 0, 128)));
    assert_eq!(color_from_hex_text("#FF00"), None);
    assert_eq!(color_from_hex_text(""), None);
}

/// A clipboard double that can fail and a scripted eyedropper.
struct Eye(Option<Rgba>);

impl ScreenEyedropper for Eye {
    fn begin(&self) -> bool {
        true
    }

    fn poll(&self) -> EyedropperPoll {
        // The scripted colour, or a cancel
        match self.0 {
            Some(color) => EyedropperPoll::Picked(color),
            None => EyedropperPoll::Cancelled,
        }
    }
}

/// A service over memory settings, a recording clipboard holding `text`, and an eyedropper giving `pick`.
fn setup(
    text: Option<&str>,
    pick: Option<Rgba>,
) -> (
    ColorPickerService,
    Arc<RecordingClipboard>,
    Arc<MemoryColorSettings>,
) {
    let clipboard = Arc::new(RecordingClipboard::default());
    // Put the text on the clipboard first
    if let Some(text) = text {
        clipboard.write_text(text).unwrap();
    }
    let settings = Arc::new(MemoryColorSettings::default());
    let service = ColorPickerService::new(settings.clone(), clipboard.clone(), Arc::new(Eye(pick)));
    (service, clipboard, settings)
}

/// Covers: [F-T-03][FS-15-06][S-COM-06]
#[test]
fn copy_items_produce_the_original_texts_and_every_copy_joins_the_recent_colours() {
    // Scenario: each copy kind of one colour
    let color = opaque(255, 128, 0);
    let texts: Vec<String> = [
        ColorCopyKind::Rgb,
        ColorCopyKind::Hex,
        ColorCopyKind::Decimal,
        ColorCopyKind::Hsb,
        ColorCopyKind::Cmyk,
    ]
    .into_iter()
    .map(|k| color_copy_text(k, color))
    .collect();
    assert_eq!(
        texts,
        vec![
            "255, 128, 0",
            "#FF8000",
            "16744448",
            "30.1°, 100.0%, 100.0%",
            "0.0%, 49.8%, 100.0%, 0.0%"
        ]
    );
    assert_eq!(color_copy_text(ColorCopyKind::All, color).split('\n').count(), 5);
    let (service, clipboard, settings) = setup(None, None);
    let state = service.copy(ColorCopyKind::Hex, color);
    assert_eq!(clipboard.read_text().unwrap(), Some("#FF8000".to_owned()));
    assert_eq!(state.recent, vec![color]);
    assert_eq!(
        sx_feature_tools_screen::color::service::ColorSettings::recent(&*settings),
        vec!["#FF8000".to_owned()]
    );
}

/// Covers: [F-T-03][FS-15-06][S-COM-06]
#[test]
fn state_lists_the_recent_and_the_32_standard_colours_and_the_palette_choice_is_stored() {
    // Scenario: defaults then the standard palette
    let (service, _, _) = setup(None, None);
    assert!(service.state().recent_selected);
    assert!(service.state().recent.is_empty());
    assert_eq!(service.state().standard, STANDARD_COLORS.to_vec());
    service.set_recent_selected(false);
    assert!(!service.state().recent_selected);
    assert_eq!(service.add_recent(opaque(1, 2, 3)).recent.len(), 1);
}

/// Covers: [F-T-03][FS-15-06][S-COM-06]
#[test]
fn the_clipboard_colour_parses_hex_and_rgb_text_unrelated_text_has_none() {
    // Scenario: hex, decimal triple, junk, empty clipboard
    assert_eq!(
        setup(Some("#FF8000"), None).0.clipboard_color(),
        Some(opaque(255, 128, 0))
    );
    assert_eq!(
        setup(Some("10, 20, 30"), None).0.clipboard_color(),
        Some(opaque(10, 20, 30))
    );
    assert_eq!(setup(Some("hello"), None).0.clipboard_color(), None);
    assert_eq!(setup(None, None).0.clipboard_color(), None);
}

/// Covers: [F-T-03][FS-15-06][S-COM-06]
#[test]
fn the_eyedropper_adds_a_picked_colour_to_the_recent_list_a_cancelled_pick_changes_nothing() {
    // Scenario: picked then cancelled
    let (picked, state) = pick(Some(opaque(9, 8, 7)));
    assert_eq!(picked, Some(opaque(9, 8, 7)));
    assert_eq!(state.recent.len(), 1);
    let (cancelled, state) = pick(None);
    assert_eq!(cancelled, None);
    assert!(state.recent.is_empty());
}

/// Runs one pick to its end.
fn pick(
    colour: Option<Rgba>,
) -> (
    Option<Rgba>,
    sx_feature_tools_screen::color::service::ColorPickerState,
) {
    let service = setup(None, colour).0;
    assert!(service.begin_pick());
    service.poll_pick().unwrap()
}
