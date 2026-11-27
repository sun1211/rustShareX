//! Tests of the stored-value readers of the legacy `ImageEffectsLib` properties (`$TS legacy/values.ts`; the original had no
//! test cases of its own for them, so these are written for the Rust port and checked against the TS reader's rules).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;

mod framework {
    use super::common::{json, obj};
    use sx_color::Rgba;
    use sx_effects::helpers::*;

    fn c(r: u8, g: u8, b: u8, a: u8) -> Rgba {
        Rgba { r, g, b, a }
    }

    /// Covers: [F-FX-05]
    #[test]
    fn colours_parse_from_names_rgb_argb_and_objects_and_reject_everything_else() {
        assert_eq!(parse_stored_color(&json(r#""Red""#)), Some(c(255, 0, 0, 255)));
        assert_eq!(
            parse_stored_color(&json(r#"" dArKbLuE ""#)),
            Some(c(0, 0, 139, 255))
        );
        assert_eq!(parse_stored_color(&json(r#""Transparent""#)), Some(TRANSPARENT));
        assert_eq!(parse_stored_color(&json(r#""1, 2, 3""#)), Some(c(1, 2, 3, 255)));
        // Four numbers are ARGB
        assert_eq!(
            parse_stored_color(&json(r#""10, 1, 2, 3""#)),
            Some(c(1, 2, 3, 10))
        );
        assert_eq!(
            parse_stored_color(&json(r#"{"r":1,"g":2,"b":3}"#)),
            Some(c(1, 2, 3, 255))
        );
        assert_eq!(
            parse_stored_color(&json(r#"{"r":1,"g":2,"b":3,"a":4}"#)),
            Some(c(1, 2, 3, 4))
        );
        // Boundaries: 255 is fine, 256 and 1000 are not; 2 and 5 parts are not colours
        assert_eq!(
            parse_stored_color(&json(r#""255, 255, 255""#)),
            Some(c(255, 255, 255, 255))
        );
        // Each malformed colour text must be rejected
        for bad in [
            r#""256, 0, 0""#,
            r#""1, 2""#,
            r#""1, 2, 3, 4, 5""#,
            r#""1000, 0, 0""#,
            r#""-1, 0, 0""#,
            r#""x""#,
            r#""""#,
            "5",
            "null",
            r#"{"r":1}"#,
        ] {
            assert_eq!(parse_stored_color(&json(bad)), None, "{bad}");
        }
    }

    /// Covers: [F-FX-05]
    #[test]
    fn numbers_booleans_and_strings_accept_the_text_forms_newtonsoft_accepts_and_default_otherwise() {
        let v =
            obj(r#"{"a":2.7,"b":"5","c":" ","d":true,"e":"True","f":"FALSE","g":"yes","h":"text","i":-2.7}"#);
        assert_eq!(read_number(&v, "a", 0.0), 2.7);
        assert_eq!(read_number(&v, "b", 0.0), 5.0);
        // Blank text, missing keys and wrong types are the default
        assert_eq!(read_number(&v, "c", 9.0), 9.0);
        assert_eq!(read_number(&v, "zz", 9.0), 9.0);
        assert_eq!(read_number(&v, "d", 9.0), 9.0);
        // A fraction is truncated toward zero for integers
        assert_eq!((read_int(&v, "a", 0), read_int(&v, "i", 0)), (2, -2));
        assert_eq!(
            (
                read_bool(&v, "d", false),
                read_bool(&v, "e", false),
                read_bool(&v, "f", true)
            ),
            (true, true, false)
        );
        assert_eq!(
            (read_bool(&v, "g", true), read_bool(&v, "zz", false)),
            (true, false)
        );
        assert_eq!(
            (read_string(&v, "h", "d"), read_string(&v, "a", "d")),
            ("text".to_owned(), "d".to_owned())
        );
    }

    /// Covers: [F-FX-05]
    #[test]
    fn enums_match_names_ignoring_case_or_an_index_and_fall_back() {
        // Keys a/b match by name and index; c..f and a missing key must fall back
        let names = ["Horizontal", "Vertical", "Forward"];
        let v = obj(r#"{"a":"vertical","b":2,"c":"nope","d":7,"e":-1,"f":1.5}"#);
        assert_eq!(read_enum_value(&v, "a", &names, "Horizontal"), "Vertical");
        assert_eq!(read_enum_value(&v, "b", &names, "Horizontal"), "Forward");
        // Unknown name, out-of-range, negative, fractional and absent keys all use the default
        for key in ["c", "d", "e", "f", "zz"] {
            assert_eq!(
                read_enum_value(&v, key, &names, "Horizontal"),
                "Horizontal",
                "{key}"
            );
        }
    }

    /// Covers: [F-FX-05]
    #[test]
    fn points_sizes_and_margins_read_text_objects_and_a_bare_number() {
        let v =
            obj(r#"{"p":"3, -4","q":{"X":1,"Y":2},"s":{"Width":5,"Height":6},"bad":"1, x","one":"1, 2, 3"}"#);
        // Text, object and size forms of a pair
        assert_eq!(read_pair(&v, "p", (0.0, 0.0)), (3.0, -4.0));
        assert_eq!(read_pair(&v, "q", (0.0, 0.0)), (1.0, 2.0));
        assert_eq!(read_pair(&v, "s", (0.0, 0.0)), (5.0, 6.0));
        assert_eq!(read_pair(&v, "bad", (7.0, 8.0)), (7.0, 8.0));
        assert_eq!(read_pair(&v, "one", (7.0, 8.0)), (7.0, 8.0));
        let m = obj(
            r#"{"all":"5","four":"1, 2, 3, 4","num":6,"obj":{"Left":1,"Top":2,"Right":3},"three":"1, 2, 3","bad":"a"}"#,
        );
        // Margins: one number, four numbers, a bare number, the object form
        let f = [9.0; 4];
        assert_eq!(read_margins(&m, "all", f), [5.0; 4]);
        assert_eq!(read_margins(&m, "four", f), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(read_margins(&m, "num", f), [6.0; 4]);
        // A missing side of the object form is 0
        assert_eq!(read_margins(&m, "obj", f), [1.0, 2.0, 3.0, 0.0]);
        assert_eq!(read_margins(&m, "three", f), f);
        assert_eq!(read_margins(&m, "bad", f), f);
    }

    /// Covers: [F-FX-05]
    #[test]
    fn gradients_clamp_locations_and_one_bad_stop_invalidates_the_whole_gradient() {
        let fallback = default_gradient();
        let ok = obj(
            r#"{"g":{"Type":"backwarddiagonal","Colors":[{"Color":"Red","Location":-5},{"Color":"0, 0, 255","Location":150}]}}"#,
        );
        // Locations clamp into 0..100 and the type name is read ignoring case
        let gradient = read_gradient(&ok, "g", fallback.clone());
        assert_eq!(gradient.mode, GradientMode::BackwardDiagonal);
        assert_eq!(
            gradient.colors.iter().map(|s| s.location).collect::<Vec<_>>(),
            [0.0, 100.0]
        );
        assert_eq!(gradient.colors[0].color, c(255, 0, 0, 255));
        let bad_stop =
            obj(r#"{"g":{"Colors":[{"Color":"Red","Location":0},{"Color":"nope","Location":1}]}}"#);
        assert_eq!(read_gradient(&bad_stop, "g", fallback.clone()), fallback);
        let no_colors = obj(r#"{"g":{"Type":"Horizontal"}}"#);
        assert_eq!(read_gradient(&no_colors, "g", fallback.clone()), fallback);
        // An unknown type keeps the stops and is Vertical
        let unknown_type = obj(r#"{"g":{"Type":"Zig","Colors":[]}}"#);
        assert_eq!(
            read_gradient(&unknown_type, "g", fallback).mode,
            GradientMode::Vertical
        );
        assert_eq!(default_gradient().colors.len(), 4);
        assert_eq!(
            two_color_gradient(GradientMode::Horizontal, c(0, 0, 0, 255), c(1, 1, 1, 255))
                .colors
                .len(),
            2
        );
    }

    /// Covers: [F-FX-05]
    #[test]
    fn fonts_convert_their_units_to_pixels_and_read_the_styles() {
        let v = obj(
            r#"{"a":"Arial, 12pt, style=Bold, Italic","b":"Mono, 10px","c":"Serif, 1in","d":"X, 25.4mm, style=Underline, Strikeout","bad":"Arial","bad2":"Arial, big","none":""}"#,
        );
        let a = read_font(&v, "a", None);
        assert_eq!(
            (
                a.family.as_str(),
                a.size_px,
                a.bold,
                a.italic,
                a.underline,
                a.strikeout
            ),
            ("Arial", 16.0, true, true, false, false)
        );
        assert_eq!(read_font(&v, "b", None).size_px, 10.0);
        assert_eq!(read_font(&v, "c", None).size_px, 96.0);
        let d = read_font(&v, "d", None);
        assert!((d.size_px - 96.0).abs() < 1e-9 && d.underline && d.strikeout && !d.bold);
        // Malformed and empty text are Arial 15px
        for key in ["bad", "bad2", "none", "zz"] {
            let f = read_font(&v, key, None);
            assert_eq!((f.family.as_str(), f.size_px), ("Arial", 15.0), "{key}");
        }
    }

    /// Covers: [F-FX-05]
    #[test]
    fn sides_and_placement_read_flag_names_numbers_and_member_names() {
        let v = obj(
            r#"{"s":"Top, Left","n":5,"bad":"Top, Nope","none":"None","p":"bottomcenter","q":512,"r":3,"z":"Nope"}"#,
        );
        assert_eq!(read_sides(&v, "s", 0), 5);
        assert_eq!(read_sides(&v, "n", 0), 5);
        assert_eq!(read_sides(&v, "bad", 15), 15);
        assert_eq!(read_sides(&v, "none", 15), 0);
        assert_eq!(read_placement(&v, "p", "TopLeft"), "BottomCenter");
        assert_eq!(read_placement(&v, "q", "TopLeft"), "BottomCenter");
        // A number that is no member's flag value is the default, and so is an unknown name
        assert_eq!(read_placement(&v, "r", "TopLeft"), "TopLeft");
        assert_eq!(read_placement(&v, "z", "TopLeft"), "TopLeft");
    }
}
