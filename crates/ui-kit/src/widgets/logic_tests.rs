//! Tests of the pure widget logic: number fields, navigation, hex colours, tooltips.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::logic::*;
use egui::Color32;

/// Covers: [F-WIDGETS-NUMBER] parsing accepts plain numbers and a decimal comma, and rejects everything else.
#[test]
fn parse_number_cases() {
    assert_eq!(parse_number(" 12 "), Some(12.0));
    assert_eq!(parse_number("-3.5"), Some(-3.5));
    assert_eq!(parse_number("1,5"), Some(1.5));
    assert_eq!(parse_number("1e3"), Some(1000.0));
    // Empty, junk, non-finite, ambiguous separators and non-ASCII digits are not numbers
    for bad in [
        "", "  ", "abc", "NaN", "nan", "inf", "-inf", "1,000.5", "1,2,3", "١٢", "1 2", "--1",
    ] {
        assert_eq!(parse_number(bad), None, "{bad:?}");
    }
}

/// Covers: [F-WIDGETS-NUMBER] clamping handles NaN and inverted ranges.
#[test]
fn clamp_number_cases() {
    // Above, below and inside the range, then NaN, an inverted range and infinity
    assert_eq!(clamp_number(5.0, 0.0, 3.0), 3.0);
    assert_eq!(clamp_number(-5.0, 0.0, 3.0), 0.0);
    assert_eq!(clamp_number(2.0, 0.0, 3.0), 2.0);
    assert_eq!(clamp_number(f64::NAN, 1.0, 3.0), 1.0);
    assert_eq!(clamp_number(2.0, 3.0, 1.0), 3.0);
    assert_eq!(clamp_number(f64::INFINITY, 0.0, 9.0), 9.0);
}

/// Covers: [F-WIDGETS-NUMBER] stepping snaps to the grid, clamps, and survives float noise and NaN.
#[test]
fn step_number_cases() {
    assert_eq!(step_number(4.0, 1, 2.0, 0.0, 100.0), 6.0);
    assert_eq!(step_number(4.0, -1, 2.0, 0.0, 100.0), 2.0);
    // Off-grid values move to the next grid point in the direction of travel
    assert_eq!(step_number(5.0, 1, 2.0, 0.0, 100.0), 6.0);
    assert_eq!(step_number(5.0, -1, 2.0, 0.0, 100.0), 4.0);
    // Bounds clamp
    assert_eq!(step_number(99.0, 5, 2.0, 0.0, 100.0), 100.0);
    assert_eq!(step_number(1.0, -5, 2.0, 0.0, 100.0), 0.0);
    // 0.1 steps do not drift: 0.1 + 0.2 style noise is rounded away
    assert_eq!(step_number(0.3, 1, 0.1, 0.0, 1.0), 0.4);
    assert_eq!(step_number(0.7, -1, 0.1, 0.0, 1.0), 0.6);
    // NaN starts from the minimum; a bad step counts as 1; an infinite minimum steps from 0
    assert_eq!(step_number(f64::NAN, 1, 1.0, 0.0, 10.0), 1.0);
    assert_eq!(step_number(3.0, 1, 0.0, 0.0, 10.0), 4.0);
    assert_eq!(step_number(3.0, 1, f64::NAN, 0.0, 10.0), 4.0);
    assert_eq!(step_number(3.0, 1, 1.0, f64::NEG_INFINITY, 10.0), 4.0);
    // Zero steps keep the clamped value
    assert_eq!(step_number(3.0, 0, 1.0, 0.0, 10.0), 3.0);
}

/// Covers: [F-WIDGETS-NUMBER] committing text keeps the old value for junk and clamps numbers.
#[test]
fn commit_number_cases() {
    assert_eq!(commit_number("7", 3.0, 0.0, 5.0), 5.0);
    assert_eq!(commit_number("-7", 3.0, 0.0, 5.0), 0.0);
    assert_eq!(commit_number("2.5", 3.0, 0.0, 5.0), 2.5);
    assert_eq!(commit_number("x", 3.0, 0.0, 5.0), 3.0);
    assert_eq!(commit_number("", 3.0, 0.0, 5.0), 3.0);
    assert_eq!(commit_number("NaN", 3.0, 0.0, 5.0), 3.0);
    // A NaN current value with junk text falls back to the minimum
    assert_eq!(commit_number("x", f64::NAN, 1.0, 5.0), 1.0);
}

/// Covers: [F-WIDGETS-NUMBER] decimals follow the step and numbers format without `-0` or NaN text.
#[test]
fn decimals_and_formatting() {
    // Decimals: whole, binary fractions, the 6-digit cap, NaN and negative steps
    assert_eq!(decimals_for_step(1.0), 0);
    assert_eq!(decimals_for_step(0.5), 1);
    assert_eq!(decimals_for_step(0.25), 2);
    assert_eq!(decimals_for_step(0.001), 3);
    assert_eq!(decimals_for_step(1e-9), 6);
    assert_eq!(decimals_for_step(f64::NAN), 0);
    assert_eq!(decimals_for_step(-1.0), 0);
    // Formatting: padding, non-finite values as empty text, and negative zero without a sign
    assert_eq!(format_number(1.5, 2), "1.50");
    assert_eq!(format_number(f64::NAN, 0), "");
    assert_eq!(format_number(f64::INFINITY, 0), "");
    assert_eq!(format_number(-0.0, 0), "0");
    assert_eq!(format_number(-0.001, 1), "0.0");
    assert_eq!(format_number(-2.0, 0), "-2");
    // A number box drops the zeros the step's digits would add, never those of a whole number
    for (value, decimals, text) in [(0.0, 1, "0"), (1.5, 2, "1.5"), (20.0, 0, "20"), (-0.001, 1, "0")] {
        assert_eq!(format_field_number(value, decimals), text);
    }
}

/// Covers: [F-WIDGETS-SELECT] list stepping does not wrap and copes with empty lists and stale indices.
#[test]
fn step_index_cases() {
    // No selection starts at an end; ends stay put; an empty list has no index
    assert_eq!(step_index(None, 3, 1), Some(0));
    assert_eq!(step_index(None, 3, -1), Some(2));
    assert_eq!(step_index(Some(1), 3, 1), Some(2));
    assert_eq!(step_index(Some(2), 3, 1), Some(2));
    assert_eq!(step_index(Some(0), 3, -1), Some(0));
    assert_eq!(step_index(Some(1), 0, 1), None);
    assert_eq!(step_index(Some(9), 3, 0), Some(2));
    assert_eq!(step_index(Some(0), 3, isize::MIN), Some(0));
}

/// Covers: [F-WIDGETS-TABS] cycling wraps and skips disabled entries.
#[test]
fn cycle_index_cases() {
    let enabled = [true, false, true];
    assert_eq!(cycle_index(0, &enabled, 1), Some(2));
    assert_eq!(cycle_index(2, &enabled, 1), Some(0));
    assert_eq!(cycle_index(0, &enabled, -1), Some(2));
    assert_eq!(cycle_index(2, &enabled, -1), Some(0));
    assert_eq!(cycle_index(0, &[false, false], 1), None);
    assert_eq!(cycle_index(0, &[], 1), None);
    // One enabled entry cycles to itself
    assert_eq!(cycle_index(1, &[false, true], 1), Some(1));
    // Zero delta keeps an enabled entry and refuses a disabled one
    assert_eq!(cycle_index(0, &enabled, 0), Some(0));
    assert_eq!(cycle_index(1, &enabled, 0), None);
    // A stale index wraps into range
    assert_eq!(cycle_index(5, &enabled, 1), Some(0));
}

/// Covers: [F-WIDGETS-SELECT] type-ahead finds the next label by prefix, ignoring case, wrapping around.
#[test]
fn find_by_prefix_cases() {
    let labels = ["Alpha", "beta", "Bravo", "Émile"];
    // Case-insensitive, searching from the start index and wrapping; empty or unknown prefixes find nothing
    assert_eq!(find_by_prefix(&labels, "b", 0), Some(1));
    assert_eq!(find_by_prefix(&labels, "b", 2), Some(2));
    assert_eq!(find_by_prefix(&labels, "b", 3), Some(1));
    assert_eq!(find_by_prefix(&labels, "é", 0), Some(3));
    assert_eq!(find_by_prefix(&labels, "", 0), None);
    assert_eq!(find_by_prefix(&labels, "z", 0), None);
    assert_eq!(find_by_prefix(&[], "a", 0), None);
}

/// Covers: [F-WIDGETS-AUTOCOMPLETE] suggestions are case-insensitive, prefix matches first, and limited.
#[test]
fn filter_suggestions_cases() {
    let options: Vec<String> = ["Dropbox", "Box", "Imgur"].map(String::from).to_vec();
    // Prefix hits first, an empty query lists everything up to the limit, a zero limit lists nothing
    assert_eq!(filter_suggestions(&options, "box", 10), vec![1, 0]);
    assert_eq!(filter_suggestions(&options, "box", 1), vec![1]);
    assert_eq!(filter_suggestions(&options, "", 10), vec![0, 1, 2]);
    assert_eq!(filter_suggestions(&options, "", 2), vec![0, 1]);
    assert_eq!(filter_suggestions(&options, "x", 0), Vec::<usize>::new());
    assert_eq!(filter_suggestions(&options, "zzz", 10), Vec::<usize>::new());
    assert_eq!(filter_suggestions(&[], "a", 10), Vec::<usize>::new());
}

/// Covers: [F-WIDGETS-SLIDER] the pointer position maps to a snapped, clamped value; NaN is the minimum.
#[test]
fn slider_math() {
    assert_eq!(value_from_fraction(0.5, 0.0, 10.0, 1.0), 5.0);
    assert_eq!(value_from_fraction(0.26, 0.0, 10.0, 1.0), 3.0);
    assert_eq!(value_from_fraction(2.0, 0.0, 10.0, 1.0), 10.0);
    assert_eq!(value_from_fraction(-1.0, 0.0, 10.0, 1.0), 0.0);
    assert_eq!(value_from_fraction(f32::NAN, 2.0, 10.0, 1.0), 2.0);
    // No step is continuous
    assert!((value_from_fraction(0.26, 0.0, 10.0, 0.0) - 2.6).abs() < 1e-5);
    // Inverted range collapses to the minimum
    assert_eq!(value_from_fraction(0.5, 5.0, 1.0, 1.0), 5.0);
    assert_eq!(fraction_from_value(5.0, 0.0, 10.0), 0.5);
    assert_eq!(fraction_from_value(15.0, 0.0, 10.0), 1.0);
    assert_eq!(fraction_from_value(-5.0, 0.0, 10.0), 0.0);
    assert_eq!(fraction_from_value(f64::NAN, 0.0, 10.0), 0.0);
    assert_eq!(fraction_from_value(3.0, 3.0, 3.0), 0.0);
}

/// Covers: [F-WIDGETS-COLOR] hex colours parse in all three lengths and reject malformed text.
#[test]
fn hex_colors() {
    assert_eq!(parse_hex_color("#fff"), Some(Color32::WHITE));
    assert_eq!(parse_hex_color("#FF0000"), Some(Color32::from_rgb(255, 0, 0)));
    assert_eq!(parse_hex_color("ff0000"), Some(Color32::from_rgb(255, 0, 0)));
    assert_eq!(parse_hex_color("  #00ff00 "), Some(Color32::from_rgb(0, 255, 0)));
    assert_eq!(
        parse_hex_color("#11223344"),
        Some(Color32::from_rgba_unmultiplied(0x11, 0x22, 0x33, 0x44))
    );
    // Wrong lengths, non-hex digits, non-ASCII and empty text do not parse (and must not panic)
    for bad in [
        "", "#", "#12", "#12345", "#ggg", "#ff00", "#é12345", "#1234567", "##fff", "#ffff0",
    ] {
        assert_eq!(parse_hex_color(bad), None, "{bad:?}");
    }
    assert_eq!(format_hex_color(Color32::from_rgb(255, 0, 0)), "#FF0000");
    assert_eq!(
        format_hex_color(Color32::from_rgba_unmultiplied(255, 0, 0, 128)),
        "#FF000080"
    );
    // Round trip
    let c = Color32::from_rgb(1, 2, 3);
    assert_eq!(parse_hex_color(&format_hex_color(c)), Some(c));
}

/// Covers: [F-WIDGETS-SELECT] stepping over enabled rows does not wrap and keeps the row at the ends.
#[test]
fn step_enabled_cases() {
    let enabled = [true, false, true];
    // Steps skip the disabled row, stop at the ends and recover from a stale index
    assert_eq!(step_enabled(Some(0), &enabled, 1), Some(2));
    assert_eq!(step_enabled(Some(2), &enabled, 1), Some(2));
    assert_eq!(step_enabled(Some(2), &enabled, -1), Some(0));
    assert_eq!(step_enabled(Some(0), &enabled, -1), Some(0));
    assert_eq!(step_enabled(None, &enabled, 1), Some(0));
    assert_eq!(step_enabled(None, &enabled, -1), Some(2));
    assert_eq!(step_enabled(None, &[false], 1), None);
    assert_eq!(step_enabled(Some(7), &enabled, -1), Some(2));
    assert_eq!(first_enabled(&[false, true, true]), Some(1));
    assert_eq!(last_enabled(&[false, true, false]), Some(1));
    assert_eq!(first_enabled(&[]), None);
}

/// Covers: [F-WIDGETS-TOOLTIP] a tooltip shows the shortcut when there is one, also with RTL and empty text.
#[test]
fn tooltip_text_cases() {
    // The shortcut is appended in brackets only when it is non-empty
    assert_eq!(tooltip_text("Save", Some("Ctrl+S")), "Save (Ctrl+S)");
    assert_eq!(tooltip_text("Save", None), "Save");
    assert_eq!(tooltip_text("Save", Some("")), "Save");
    assert_eq!(tooltip_text("", Some("Ctrl+S")), "Ctrl+S");
    assert_eq!(tooltip_text("", None), "");
    let rtl = tooltip_text("حفظ", Some("Ctrl+S"));
    assert!(rtl.contains("حفظ") && rtl.contains("Ctrl+S"));
}
