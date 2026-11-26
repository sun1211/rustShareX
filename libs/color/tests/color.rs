//! Ported from `$TS packages/core/test/color/color.test.ts` (same behaviour sentences, same values) plus the recent
//! colour rules of `$TS features/tools/color-picker/palette.ts`, with edge cases for empty input, boundaries and
//! failure paths. Extra reference values come from running the `$TS` algorithm in Node.

use sx_color::{
    ColorFormat, Hsb, RECENT_COLORS_MAX, Rgba, STANDARD_COLORS, add_recent_color, clamp_byte, cmyk_to_color,
    color_difference, color_model_from_cmyk, color_model_from_hsb, color_model_from_rgba, color_to_cmyk,
    color_to_decimal, color_to_hex, color_to_hsb, colors_are_close, create_cmyk, create_hsb, create_rgba,
    darker_color, decimal_to_color, decimal_to_hex, describe_color_model, deterministic_string_to_color,
    find_closest_known_color, hex_to_color, hsb_from_display, hsb_to_color, is_dark_color, is_light_color,
    is_transparent, known_colors, lerp_color, lighter_color, parse_color, perceived_brightness, random_color,
    recent_color_to_text, recent_colors_from_settings, round_half_even, visible_color,
};
use sx_sharex_json::Value;

fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

fn close(actual: f64, expected: f64, digits: i32) {
    let tolerance = 10f64.powi(-digits) / 2.0;
    assert!((actual - expected).abs() < tolerance, "{actual} vs {expected}");
}

/// Covers: [F-T-03]
#[test]
fn clamps_out_of_range_values_like_the_original_setters() {
    assert_eq!(create_rgba(300, -5, 128, 999), rgb(255, 0, 128));
    assert_eq!(
        create_hsb(2.0, -1.0, 0.5, 300),
        Hsb {
            hue: 1.0,
            saturation: 0.0,
            brightness: 0.5,
            alpha: 255
        }
    );
    let cmyk = create_cmyk(1.5, -1.0, 0.25, 0.5, 255);
    assert_eq!(
        (cmyk.cyan, cmyk.magenta, cmyk.yellow, cmyk.key, cmyk.alpha),
        (1.0, 0.0, 0.25, 0.5, 255)
    );
    // Boundaries of the byte clamp
    assert_eq!(
        (clamp_byte(-1), clamp_byte(0), clamp_byte(255), clamp_byte(256)),
        (0, 0, 255, 255)
    );
}

/// Covers: [F-T-03]
#[test]
fn rounds_halves_to_even_like_dotnet_math_round() {
    // Original: Math.Round(double) is MidpointRounding.ToEven
    let got: Vec<f64> = [0.5, 1.5, 2.5, 3.5, -0.5, 12.5, 13.5, 2.4, 2.6]
        .iter()
        .map(|v| round_half_even(*v))
        .collect();
    assert_eq!(got, [0.0, 2.0, 2.0, 4.0, 0.0, 12.0, 14.0, 2.0, 3.0]);
    // Negative halves go to the even neighbour too
    assert_eq!(round_half_even(-1.5), -2.0);
    assert_eq!(round_half_even(-2.5), -2.0);
}

/// Covers: [F-T-03]
#[test]
fn formats_hex_and_decimal_in_the_three_byte_orders() {
    // Original: ColorHelpers.ColorToHex / ColorToDecimal
    let c = rgba(0x12, 0xab, 0x0f, 0x80);
    assert_eq!(color_to_hex(&c, ColorFormat::Rgb), "12AB0F");
    assert_eq!(color_to_hex(&c, ColorFormat::Rgba), "12AB0F80");
    assert_eq!(color_to_hex(&c, ColorFormat::Argb), "8012AB0F");
    assert_eq!(color_to_decimal(&c, ColorFormat::Rgb), 0x12ab0f);
    assert_eq!(color_to_decimal(&c, ColorFormat::Rgba), 0x12ab0f80u32 as i32);
    // ARGB with alpha >= 128 is negative in C# int arithmetic
    assert_eq!(color_to_decimal(&c, ColorFormat::Argb), 0x8012ab0fu32 as i32);
    assert!(color_to_decimal(&c, ColorFormat::Argb) < 0);
    // Zero pads every channel
    assert_eq!(color_to_hex(&rgba(0, 0, 0, 0), ColorFormat::Argb), "00000000");
}

/// Covers: [F-T-03]
#[test]
fn reads_hex_in_each_format_and_rejects_wrong_lengths_and_digits() {
    // Prefix forms, case-insensitive digits
    assert_eq!(
        hex_to_color("#12AB0F", ColorFormat::Rgb),
        Some(rgb(0x12, 0xab, 0x0f))
    );
    // "0x" and "0X" prefixes are accepted as well
    assert_eq!(
        hex_to_color("0x12ab0f", ColorFormat::Rgb),
        Some(rgb(0x12, 0xab, 0x0f))
    );
    assert_eq!(
        hex_to_color("0X12ab0f", ColorFormat::Rgb),
        Some(rgb(0x12, 0xab, 0x0f))
    );
    assert_eq!(
        hex_to_color("12AB0F80", ColorFormat::Rgba),
        Some(rgba(0x12, 0xab, 0x0f, 0x80))
    );
    assert_eq!(
        hex_to_color("8012AB0F", ColorFormat::Argb),
        Some(rgba(0x12, 0xab, 0x0f, 0x80))
    );
    assert_eq!(hex_to_color("12AB0", ColorFormat::Rgb), None);
    assert_eq!(hex_to_color("12AB0F", ColorFormat::Rgba), None);
    assert_eq!(hex_to_color("ZZZZZZ", ColorFormat::Rgb), None);
    assert_eq!(hex_to_color("", ColorFormat::Rgb), None);
    // Boundaries: one digit too many, a sign inside, multi-byte text of the right character count
    assert_eq!(hex_to_color("12AB0F0", ColorFormat::Rgb), None);
    assert_eq!(hex_to_color("+1AB0F", ColorFormat::Rgb), None);
    assert_eq!(hex_to_color("ééééé", ColorFormat::Rgb), None);
    assert_eq!(hex_to_color("ééééééé", ColorFormat::Rgb), None);
    assert_eq!(hex_to_color("#", ColorFormat::Rgb), None);
}

/// Covers: [F-T-03]
#[test]
fn converts_decimal_to_color_and_back_in_every_format() {
    // Every byte order must round-trip
    // Each format uses its own byte order
    for format in [ColorFormat::Rgb, ColorFormat::Rgba, ColorFormat::Argb] {
        // Rgb drops alpha, so it round-trips only an opaque colour
        let c = if format == ColorFormat::Rgb {
            rgb(200, 100, 50)
        } else {
            rgba(200, 100, 50, 180)
        };
        assert_eq!(
            decimal_to_color(color_to_decimal(&c, format), format),
            c,
            "{format:?}"
        );
    }
    assert_eq!(decimal_to_hex(255), "0000FF");
    assert_eq!(decimal_to_hex(-1), "FFFFFFFF");
    assert_eq!(decimal_to_hex(0), "000000");
    assert_eq!(decimal_to_hex(i32::MIN), "80000000");
}

/// Covers: [F-T-03]
#[test]
fn parses_the_text_shapes_the_color_picker_accepts() {
    assert_eq!(parse_color(" #FF8000 "), Some(rgb(255, 128, 0)));
    assert_eq!(parse_color("ff8000"), Some(rgb(255, 128, 0)));
    assert_eq!(parse_color("0xff8000"), Some(rgb(255, 128, 0)));
    assert_eq!(parse_color("255, 128, 0"), Some(rgb(255, 128, 0)));
    assert_eq!(parse_color("rgb(255 128 0)"), Some(rgb(255, 128, 0)));
    assert_eq!(parse_color("256, 0, 0"), None);
    assert_eq!(parse_color("not a color"), None);
    assert_eq!(parse_color(""), None);
    assert_eq!(parse_color("rgb(255,255,255)"), Some(rgb(255, 255, 255)));
    // Over 20 characters is rejected before any matching, even when the text would otherwise match
    assert_eq!(parse_color("rgb(255,    255,    255)"), None);
    let long = format!("#{}", "F".repeat(25));
    assert_eq!(parse_color(&long), None);
}

/// Covers: [F-T-03]
#[test]
fn parse_color_boundaries_follow_the_original_pattern() {
    // Reference: the `$TS` RGB_RE / HEX_RE run in Node
    assert_eq!(parse_color("0,0,0"), Some(rgb(0, 0, 0)));
    assert_eq!(parse_color("199 200 255"), Some(rgb(199, 200, 255)));
    assert_eq!(parse_color("249 250 255"), Some(rgb(249, 250, 255)));
    assert_eq!(parse_color("255 255 256"), None);
    assert_eq!(parse_color("260 0 0"), None);
    // Two digits may have a leading zero, three may not
    assert_eq!(parse_color("07,0,0"), Some(rgb(7, 0, 0)));
    assert_eq!(parse_color("007,0,0"), None);
    // The closing bracket is optional on its own, the prefix is case-sensitive, separators repeat
    assert_eq!(parse_color("rgb(1,2,3"), Some(rgb(1, 2, 3)));
    assert_eq!(parse_color("1,2,3)"), Some(rgb(1, 2, 3)));
    assert_eq!(parse_color("RGB(1,2,3)"), None);
    assert_eq!(parse_color("1,,2 , 3"), Some(rgb(1, 2, 3)));
    // Too few or too many numbers, separators at the edges inside the brackets
    assert_eq!(parse_color("1,2"), None);
    assert_eq!(parse_color("1,2,3,4"), None);
    assert_eq!(parse_color("rgb(1,2,3 )"), None);
    assert_eq!(parse_color("rgb( 1,2,3)"), None);
    // Hex: 6 digits only, 3-digit shorthand and 8 digits are not accepted
    assert_eq!(parse_color("#FFF"), None);
    assert_eq!(parse_color("#FF8000FF"), None);
    assert_eq!(parse_color("#GG8000"), None);
    assert_eq!(parse_color("0x1234"), None);
    // Exactly 20 characters still parses
    assert_eq!(parse_color("rgb(255,  255,  255)"), Some(rgb(255, 255, 255)));
    assert_eq!(parse_color("  \t "), None);
}

/// Covers: [F-T-03]
#[test]
fn converts_primaries_to_hsb() {
    // Original: ColorToHSB — primaries and secondaries have exact hues
    let red = color_to_hsb(&rgb(255, 0, 0));
    assert_eq!((red.hue, red.saturation, red.brightness), (0.0, 1.0, 1.0));
    close(color_to_hsb(&rgb(0, 255, 0)).hue, 1.0 / 3.0, 12);
    close(color_to_hsb(&rgb(0, 0, 255)).hue, 2.0 / 3.0, 12);
    close(color_to_hsb(&rgb(255, 0, 255)).hue, 5.0 / 6.0, 12);
    let gray = color_to_hsb(&rgb(128, 128, 128));
    assert_eq!((gray.hue, gray.saturation), (0.0, 0.0));
    let black = color_to_hsb(&rgb(0, 0, 0));
    assert_eq!((black.saturation, black.brightness), (0.0, 0.0));
    assert_eq!(color_to_hsb(&rgba(10, 20, 30, 77)).alpha, 77);
}

/// Covers: [F-T-03]
#[test]
fn a_magenta_ish_red_wraps_into_the_upper_hue_range() {
    close(color_to_hsb(&rgb(255, 0, 128)).hue * 360.0, 329.8824, 3);
}

/// Covers: [F-T-03]
#[test]
fn hsb_to_rgb_covers_all_six_sextants_and_the_out_of_range_fallback() {
    assert_eq!(hsb_to_color(&create_hsb(0.0, 1.0, 1.0, 255)), rgb(255, 0, 0));
    assert_eq!(
        hsb_to_color(&create_hsb(1.0 / 6.0, 1.0, 1.0, 255)),
        rgb(255, 255, 0)
    );
    assert_eq!(
        hsb_to_color(&create_hsb(1.0 / 3.0, 1.0, 1.0, 255)),
        rgb(0, 255, 0)
    );
    assert_eq!(hsb_to_color(&create_hsb(0.5, 1.0, 1.0, 255)), rgb(0, 255, 255));
    assert_eq!(
        hsb_to_color(&create_hsb(2.0 / 3.0, 1.0, 1.0, 255)),
        rgb(0, 0, 255)
    );
    assert_eq!(
        hsb_to_color(&create_hsb(5.0 / 6.0, 1.0, 1.0, 255)),
        rgb(255, 0, 255)
    );
    assert_eq!(hsb_to_color(&create_hsb(1.0, 1.0, 1.0, 255)), rgb(255, 0, 0));
    assert_eq!(
        hsb_to_color(&hsb_from_display(120.0, 100.0, 50.0, 255)),
        rgb(0, 128, 0)
    );
    // A hand-built value outside 0..1 (bypassing the clamp) hits the original's final `return black`
    let wild = Hsb {
        hue: 1.5,
        saturation: 1.0,
        brightness: 1.0,
        alpha: 9,
    };
    assert_eq!(hsb_to_color(&wild), rgba(0, 0, 0, 9));
}

/// Covers: [F-T-03]
#[test]
fn rgb_hsb_rgb_reproduces_every_channel_within_one_across_a_grid() {
    let mut worst = 0i32;
    // Every 15th level of each channel covers the range in 17³ colours
    // Sample the cube every 15 steps
    for r in (0..256).step_by(15) {
        for g in (0..256).step_by(15) {
            for b in (0..256).step_by(15) {
                let (r, g, b) = (r as u8, g as u8, b as u8);
                let back = hsb_to_color(&color_to_hsb(&rgb(r, g, b)));
                // Track the worst channel error
                for (x, y) in [(back.r, r), (back.g, g), (back.b, b)] {
                    worst = worst.max((i32::from(x) - i32::from(y)).abs());
                }
            }
        }
    }
    assert!(worst <= 1, "worst {worst}");
}

/// Covers: [F-T-03]
#[test]
fn converts_to_and_from_cmyk_with_the_black_special_case() {
    // Black has no hue: only the key channel is set
    let black = color_to_cmyk(&rgba(0, 0, 0, 40));
    assert_eq!(
        (black.cyan, black.magenta, black.yellow, black.key, black.alpha),
        (0.0, 0.0, 0.0, 1.0, 40)
    );
    // White has no ink at all
    let white = color_to_cmyk(&rgb(255, 255, 255));
    assert_eq!(
        (white.cyan, white.magenta, white.yellow, white.key),
        (0.0, 0.0, 0.0, 0.0)
    );
    let red = color_to_cmyk(&rgb(255, 0, 0));
    assert_eq!((red.cyan, red.magenta, red.yellow, red.key), (0.0, 1.0, 1.0, 0.0));
    let gray = color_to_cmyk(&rgb(128, 128, 128));
    close(gray.key, 1.0 - 128.0 / 255.0, 12);
    assert_eq!(gray.cyan, 0.0);
    assert_eq!(
        cmyk_to_color(&create_cmyk(0.0, 0.0, 0.0, 1.0, 7)),
        rgba(0, 0, 0, 7)
    );
    assert_eq!(
        cmyk_to_color(&create_cmyk(0.0, 1.0, 1.0, 0.0, 255)),
        rgb(255, 0, 0)
    );
    // CMYK → RGB must give back the original for these colours
    for c in [rgb(12, 200, 99), rgb(255, 1, 254), rgb(77, 77, 77), rgb(1, 2, 3)] {
        assert_eq!(cmyk_to_color(&color_to_cmyk(&c)), c);
    }
}

/// Covers: [F-T-03]
#[test]
fn keeps_the_color_pickers_three_views_in_sync() {
    let m = color_model_from_rgba(rgb(255, 0, 0));
    assert_eq!((m.hsb.hue, m.hsb.saturation, m.hsb.brightness), (0.0, 1.0, 1.0));
    assert_eq!((m.cmyk.magenta, m.cmyk.yellow), (1.0, 1.0));
    let from_hsb = color_model_from_hsb(create_hsb(2.0 / 3.0, 1.0, 1.0, 255));
    assert_eq!(from_hsb.rgba, rgb(0, 0, 255));
    // The edited view keeps exactly what the user dragged to
    assert_eq!(from_hsb.hsb.hue, 2.0 / 3.0);
    let from_cmyk = color_model_from_cmyk(create_cmyk(0.0, 1.0, 1.0, 0.0, 255));
    assert_eq!(from_cmyk.rgba, rgb(255, 0, 0));
    assert_eq!(from_cmyk.cmyk.magenta, 1.0);
    assert_eq!(from_cmyk.hsb.hue, 0.0);
}

/// Covers: [F-T-03]
#[test]
fn describes_a_color_like_mycolor_to_string() {
    let expected = [
        "RGBA (Red, Green, Blue, Alpha) = 255, 128, 0, 255".to_string(),
        "HSB (Hue, Saturation, Brightness) = 30.1°, 100.0%, 100.0%".to_string(),
        "CMYK (Cyan, Magenta, Yellow, Key) = 0.0%, 49.8%, 100.0%, 0.0%".to_string(),
        "Hex (RGB, RGBA, ARGB) = #FF8000, #FF8000FF, #FFFF8000".to_string(),
        format!(
            "Decimal (RGB, RGBA, ARGB) = 16744448, {}, {}",
            0xff8000ffu32 as i32, 0xffff8000u32 as i32
        ),
    ]
    .join("\n");
    assert_eq!(
        describe_color_model(&color_model_from_rgba(rgb(255, 128, 0))),
        expected
    );
    // Black: no -0.0 and no NaN in the text
    let black = describe_color_model(&color_model_from_rgba(rgb(0, 0, 0)));
    assert!(
        black.contains("HSB (Hue, Saturation, Brightness) = 0.0°, 0.0%, 0.0%"),
        "{black}"
    );
    assert!(
        black.contains("CMYK (Cyan, Magenta, Yellow, Key) = 0.0%, 0.0%, 0.0%, 100.0%"),
        "{black}"
    );
}

/// Covers: [F-T-03]
#[test]
fn transparency_is_alpha_below_255() {
    assert!(!is_transparent(&rgb(1, 2, 3)));
    assert!(is_transparent(&rgba(1, 2, 3, 254)));
}

/// Covers: [F-T-03]
#[test]
fn classifies_light_and_dark_by_perceived_brightness() {
    // Original quirk: 255²·.299 + 255²·.587 + 255²·.114 sums to 65024.99999999999 in double precision, so white is 254
    assert_eq!(perceived_brightness(&rgb(255, 255, 255)), 254);
    assert_eq!(perceived_brightness(&rgb(0, 0, 0)), 0);
    assert!(is_light_color(&rgb(255, 255, 0)));
    assert!(is_dark_color(&rgb(0, 0, 128)));
    assert!(!is_light_color(&rgb(130, 130, 130)));
    assert!(is_light_color(&rgb(131, 131, 131)));
    assert_eq!(
        visible_color(&rgb(250, 250, 250), &rgb(255, 255, 255), &rgb(0, 0, 0)),
        rgb(0, 0, 0)
    );
    assert_eq!(
        visible_color(&rgb(10, 10, 10), &rgb(255, 255, 255), &rgb(0, 0, 0)),
        rgb(255, 255, 255)
    );
}

/// Covers: [F-T-03]
#[test]
fn lerps_lightens_and_darkens_with_truncation() {
    // Original: ColorHelpers.Lerp truncates channels to int and drops alpha
    assert_eq!(
        lerp_color(&rgba(0, 100, 200, 10), &rgb(255, 255, 255), 0.5),
        rgb(127, 177, 227)
    );
    assert_eq!(lighter_color(&rgb(100, 100, 100), 0.25), rgb(138, 138, 138));
    assert_eq!(darker_color(&rgb(100, 100, 100), 0.25), rgb(75, 75, 75));
    assert_eq!(lerp_color(&rgb(5, 5, 5), &rgb(9, 9, 9), 0.0), rgb(5, 5, 5));
    assert_eq!(lerp_color(&rgb(5, 5, 5), &rgb(9, 9, 9), 1.0), rgb(9, 9, 9));
}

/// Covers: [F-T-03]
#[test]
fn measures_closeness_by_summed_channel_distance_and_ignores_alpha() {
    assert_eq!(color_difference(&rgba(10, 20, 30, 0), &rgba(13, 18, 30, 255)), 5);
    // Boundary of the threshold: inclusive
    assert!(colors_are_close(&rgb(10, 20, 30), &rgb(13, 18, 30), 5));
    assert!(!colors_are_close(&rgb(10, 20, 30), &rgb(13, 18, 30), 4));
    assert_eq!(color_difference(&rgb(0, 0, 0), &rgb(255, 255, 255)), 765);
}

/// Covers: [F-T-03]
#[test]
fn draws_random_channels_from_0_to_254_and_string_colors_deterministically() {
    let mut seen = Vec::new();
    let c = random_color(&mut |max| {
        seen.push(max);
        7
    });
    assert_eq!(c, rgb(7, 7, 7));
    assert_eq!(seen, [255, 255, 255]);
    assert_eq!(
        deterministic_string_to_color("abc"),
        deterministic_string_to_color("abc")
    );
    assert_ne!(
        deterministic_string_to_color("abc"),
        deterministic_string_to_color("abd")
    );
    // FNV-1a over UTF-16 units; reference computed in Node: low three bytes of the hash
    assert_eq!(deterministic_string_to_color("abc"), rgb(0x47, 0xe9, 0x0b));
    assert_eq!(deterministic_string_to_color(""), rgb(0x1c, 0x9d, 0xc5));
    // A character outside the BMP is two UTF-16 units; it must not panic and stays opaque
    assert_eq!(deterministic_string_to_color("😀").a, 255);
}

/// Covers: [F-T-03]
#[test]
fn ships_the_32_standard_swatches() {
    // 32 swatches: 16 dark ones then 16 light ones
    assert_eq!(STANDARD_COLORS.len(), 32);
    // Spot checks at the start, middle and end
    assert_eq!(STANDARD_COLORS[2], rgb(255, 0, 0));
    assert_eq!(STANDARD_COLORS[31], rgb(127, 0, 55));
    assert_eq!(STANDARD_COLORS[0], rgb(0, 0, 0));
    assert_eq!(STANDARD_COLORS[16], rgb(255, 255, 255));
}

/// Covers: [F-T-03]
#[test]
fn lists_the_140_web_colors_alphabetically() {
    let known = known_colors();
    assert_eq!(known.len(), 140);
    assert_eq!(known[0].name, "AliceBlue");
    assert_eq!(known[139].name, "YellowGreen");
    let names: Vec<&str> = known.iter().map(|k| k.name).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    // The same table lives in `sx-tokens` for `$name`; this checksum is asserted there too
    let sum: u64 = known
        .iter()
        .map(|k| u64::from(k.color.r) * 65_536 + u64::from(k.color.g) * 256 + u64::from(k.color.b))
        .sum();
    assert_eq!(sum, 1_514_527_814);
}

/// Covers: [F-T-03]
#[test]
fn finds_the_closest_named_color_first_of_equals() {
    assert_eq!(find_closest_known_color(&rgb(255, 1, 1)).name, "Red");
    // Aqua and Cyan are identical; the alphabetically first one wins (strict < in the original)
    assert_eq!(find_closest_known_color(&rgb(0, 255, 255)).name, "Aqua");
    assert_eq!(find_closest_known_color(&rgb(0, 0, 0)).name, "Black");
    assert_eq!(
        find_closest_known_color(&rgb(250, 250, 210)).name,
        "LightGoldenrodYellow"
    );
    // The returned colour is the table's, opaque
    assert_eq!(
        find_closest_known_color(&rgba(255, 1, 1, 3)).color,
        rgb(255, 0, 0)
    );
}

/// Covers: [F-T-03]
#[test]
fn recent_colors_move_to_the_front_without_duplicates_and_cap_at_32() {
    // Ported: palette.ts addRecentColor
    let list = add_recent_color(&[], rgb(1, 1, 1));
    let list = add_recent_color(&list, rgb(2, 2, 2));
    assert_eq!(list, [rgb(2, 2, 2), rgb(1, 1, 1)]);
    // An existing colour moves to the front
    assert_eq!(
        add_recent_color(&list, rgb(1, 1, 1)),
        [rgb(1, 1, 1), rgb(2, 2, 2)]
    );
    // Alpha makes it a different colour
    assert_eq!(add_recent_color(&list, rgba(1, 1, 1, 9)).len(), 3);
    // The list is cut at the maximum, dropping the oldest
    let mut full: Vec<Rgba> = Vec::new();
    // Forty distinct colours overflow the cap
    for i in 0..40u8 {
        full = add_recent_color(&full, rgb(i, 0, 0));
    }
    assert_eq!(RECENT_COLORS_MAX, 32);
    assert_eq!(full.len(), 32);
    assert_eq!(full[0], rgb(39, 0, 0));
    assert_eq!(full[31], rgb(8, 0, 0));
}

/// Covers: [F-T-03]
#[test]
fn recent_colors_are_saved_as_rgb_or_argb_text_and_read_back() {
    assert_eq!(recent_color_to_text(&rgb(255, 128, 0)), "#FF8000");
    assert_eq!(recent_color_to_text(&rgba(255, 128, 0, 128)), "#80FF8000");
    let stored = vec![
        Value::String("#FF8000".into()),
        Value::String("#80FF8000".into()),
        // Unreadable entries are skipped: wrong shape, wrong digits, non-text
        Value::String("#FF80".into()),
        Value::String("#GG8000".into()),
        Value::from(5i64),
        Value::Null,
        Value::String("12AB0F".into()),
    ];
    assert_eq!(
        recent_colors_from_settings(&stored),
        [rgb(255, 128, 0), rgba(255, 128, 0, 128), rgb(0x12, 0xab, 0x0f)]
    );
    assert!(recent_colors_from_settings(&[]).is_empty());
    // More than the maximum is cut
    let many: Vec<Value> = (0..40).map(|i| Value::String(format!("#0000{i:02X}"))).collect();
    assert_eq!(recent_colors_from_settings(&many).len(), 32);
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// Covers: [F-T-03]
        #[test]
        fn hex_round_trips_in_every_format(r: u8, g: u8, b: u8, a: u8) {
            for format in [ColorFormat::Rgb, ColorFormat::Rgba, ColorFormat::Argb] {
                let c = if format == ColorFormat::Rgb { rgb(r, g, b) } else { rgba(r, g, b, a) };
                prop_assert_eq!(hex_to_color(&color_to_hex(&c, format), format), Some(c));
                prop_assert_eq!(decimal_to_color(color_to_decimal(&c, format), format), c);
            }
        }

        /// Covers: [F-T-03]
        #[test]
        fn parse_color_never_panics(text in "\\PC{0,30}") {
            let _ = parse_color(&text);
        }

        /// Covers: [F-T-03]
        #[test]
        fn cmyk_round_trips(r: u8, g: u8, b: u8) {
            let c = rgb(r, g, b);
            prop_assert_eq!(cmyk_to_color(&color_to_cmyk(&c)), c);
        }

        /// Covers: [F-T-03]
        #[test]
        fn hsb_round_trips_within_one(r: u8, g: u8, b: u8) {
            let back = hsb_to_color(&color_to_hsb(&rgb(r, g, b)));
            prop_assert!((i32::from(back.r) - i32::from(r)).abs() <= 1);
            prop_assert!((i32::from(back.g) - i32::from(g)).abs() <= 1);
            prop_assert!((i32::from(back.b) - i32::from(b)).abs() <= 1);
        }

        /// Covers: [F-T-03]
        #[test]
        fn recent_list_stays_unique_and_capped(items in proptest::collection::vec((0u8..6, 0u8..3), 0..80)) {
            let mut list: Vec<Rgba> = Vec::new();
            for (r, a) in items {
                list = add_recent_color(&list, rgba(r, 0, 0, a));
                prop_assert!(list.len() <= 32);
            }
            for (i, x) in list.iter().enumerate() {
                prop_assert!(!list[i + 1..].contains(x));
            }
        }
    }
}
