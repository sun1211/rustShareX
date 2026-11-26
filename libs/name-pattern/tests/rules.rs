//! Ported from `$TS packages/core/test/domain/rules.test.ts` plus edge cases of the Rust API.

use proptest::prelude::*;
use sx_geometry::{Physical, Rect};
use sx_name_pattern::{
    NamePlatform, SanitizeOptions, build_query, clamp_to_virtual_screen, fix_prefix, force_https,
    get_host_name, is_even_size_required, is_region_big_enough, is_supported_input_url, is_valid_url,
    sanitize_file_name, to_even_size, unique_file_name,
};

/// Sanitizes with the default replacement and no length limit.
fn clean(name: &str, platform: NamePlatform) -> String {
    sanitize_file_name(name, &SanitizeOptions::new(platform))
}

/// Sanitizes with a base-name length limit.
fn clean_max(name: &str, platform: NamePlatform, max: usize) -> String {
    sanitize_file_name(
        name,
        &SanitizeOptions {
            max_length: Some(max),
            ..SanitizeOptions::new(platform)
        },
    )
}

// ---- file names -------------------------------------------------------------------------------------------------

// Original: FileHelpers.SanitizeFileName
#[test]
fn replaces_windows_invalid_characters() {
    assert_eq!(
        clean("a<b>c:d\"e/f\\g|h?i*j.png", NamePlatform::Windows),
        "a_b_c_d_e_f_g_h_i_j.png"
    );
}

#[test]
fn keeps_colons_on_linux_but_not_on_macos() {
    assert_eq!(clean("12:30.png", NamePlatform::Linux), "12:30.png");
    assert_eq!(clean("12:30.png", NamePlatform::Macos), "12_30.png");
}

#[test]
fn guards_windows_reserved_names_including_with_an_extension() {
    assert_eq!(clean("CON.png", NamePlatform::Windows), "_CON.png");
    assert_eq!(clean("CON.png", NamePlatform::Linux), "CON.png");
}

#[test]
fn strips_trailing_dots_and_spaces_on_windows_only() {
    assert_eq!(clean("name. ", NamePlatform::Windows), "name");
    assert_eq!(clean("name.", NamePlatform::Linux), "name.");
}

#[test]
fn truncates_by_code_point_and_keeps_the_extension_and_emoji() {
    assert_eq!(clean_max("😀😀😀😀.png", NamePlatform::Linux, 2), "😀😀.png");
    assert_eq!(
        clean("日本語のファイル.png", NamePlatform::Windows),
        "日本語のファイル.png"
    );
}

#[test]
fn never_returns_an_empty_name() {
    assert_eq!(clean("", NamePlatform::Linux), "_");
}

#[test]
fn treats_a_leading_dot_as_part_of_the_name() {
    assert_eq!(clean_max(".hidden", NamePlatform::Linux, 3), ".hi");
}

#[test]
fn x14_reserved_names_in_every_case_and_all_device_families() {
    // Deviation X14: lower-case and numbered devices are reserved as well, and so is a bare name
    assert_eq!(clean("nul", NamePlatform::Windows), "_nul");
    assert_eq!(clean("Com9.txt", NamePlatform::Windows), "_Com9.txt");
    assert_eq!(clean("LPT1", NamePlatform::Windows), "_LPT1");
    // COM0 and CONSOLE are not devices
    assert_eq!(clean("COM0", NamePlatform::Windows), "COM0");
    assert_eq!(clean("CONSOLE.txt", NamePlatform::Windows), "CONSOLE.txt");
}

#[test]
fn control_characters_are_invalid_on_windows_only() {
    assert_eq!(clean("a\u{1}b\tc", NamePlatform::Windows), "a_b_c");
    assert_eq!(clean("a\u{1}b", NamePlatform::Linux), "a\u{1}b");
}

#[test]
fn empty_replacement_removes_invalid_characters_and_empty_results_stay_empty() {
    let remove = |name: &str| {
        sanitize_file_name(
            name,
            &SanitizeOptions {
                replacement: Some(""),
                ..SanitizeOptions::new(NamePlatform::Windows)
            },
        )
    };
    assert_eq!(remove("a:b"), "ab");
    // Nothing left and an empty replacement: the result is the (empty) replacement
    assert_eq!(remove("???"), "");
}

#[test]
fn trims_whitespace_including_unicode_spaces() {
    // RF-14: JavaScript trim also removes the BOM and the no-break space
    assert_eq!(
        clean("\u{feff}\u{a0} a.png \u{3000}", NamePlatform::Linux),
        "a.png"
    );
}

#[test]
fn max_length_counts_utf16_units_like_the_original() {
    // One emoji is two UTF-16 units: a limit of 2 keeps it, a limit of 1 still cuts by code point and keeps it whole
    assert_eq!(clean_max("😀.png", NamePlatform::Linux, 2), "😀.png");
    assert_eq!(clean_max("😀.png", NamePlatform::Linux, 1), "😀.png");
    // A limit of 0 leaves only the extension
    assert_eq!(clean_max("😀.png", NamePlatform::Linux, 0), ".png");
}

// ---- unique names -------------------------------------------------------------------------------------------------

// Original: FileHelpers.GetUniqueFilePath
#[test]
fn unique_name_counts_up_from_two_and_continues_an_existing_counter() {
    let taken = ["a.png", "a (2).png", "b (3).png", ".hidden"];
    let exists = |n: &str| taken.contains(&n);
    assert_eq!(unique_file_name("free.png", exists), "free.png");
    assert_eq!(unique_file_name("a.png", exists), "a (3).png");
    // "b (3)" continues from 3, not "b (3) (2)"
    assert_eq!(unique_file_name("b (3).png", exists), "b (4).png");
    // A leading dot belongs to the stem
    assert_eq!(unique_file_name(".hidden", exists), ".hidden (2)");
}

// ---- urls -----------------------------------------------------------------------------------------------------

#[test]
fn fixes_prefixes() {
    assert_eq!(fix_prefix("example.com/a", "https://"), "https://example.com/a");
    assert_eq!(fix_prefix("ftp://x.y", "https://"), "ftp://x.y");
    assert_eq!(fix_prefix("  ", "https://"), "");
}

#[test]
fn validates() {
    assert!(is_valid_url("example.com"));
    assert!(is_valid_url("localhost:8080"));
    assert!(!is_valid_url("not a url"));
    assert!(!is_valid_url("http://nodot"));
}

#[test]
fn extracts_hosts_forces_https_and_builds_queries() {
    assert_eq!(get_host_name("example.com/x").as_deref(), Some("example.com"));
    assert_eq!(force_https("http://a.b"), "https://a.b");
    assert_eq!(
        build_query(&[("a", Some("1 2")), ("b", None), ("c", Some("&"))]),
        "a=1%202&c=%26"
    );
}

/// Expected values were produced by Node's WHATWG `new URL` on the same inputs (the `$TS` implementation):
/// `(input, isValidUrl, getHostName, isSupportedInputUrl)`.
#[test]
fn url_rules_agree_with_the_whatwg_parser_on_edge_inputs() {
    let cases: [(&str, bool, Option<&str>, bool); 46] = [
        ("example.com", true, Some("example.com"), false),
        ("localhost:8080", true, Some("localhost"), false),
        ("not a url", false, None, false),
        ("http://nodot", false, Some("nodot"), true),
        ("  Example.COM/Path ", true, Some("example.com"), false),
        (
            "http://user:pw@host.example:8080/x",
            true,
            Some("host.example"),
            true,
        ),
        ("https://[::1]:80/", false, Some("[::1]"), true),
        ("http://1.2.3.4", true, Some("1.2.3.4"), true),
        ("http://999.1.1.1", false, None, false),
        ("http://0x7f.1", true, Some("127.0.0.1"), true),
        ("http://1.2.3", true, Some("1.2.0.3"), true),
        ("http://a..b", true, Some("a..b"), true),
        ("ftp://x.y", true, Some("x.y"), true),
        ("//host.com", false, None, false),
        ("mailto:a@b.c", true, Some("b.c"), false),
        ("http://", false, None, false),
        ("http://@a.b", true, Some("a.b"), true),
        ("http://a.b:99999", false, None, false),
        ("http://a.b:", true, Some("a.b"), true),
        ("http://a.b:x", false, None, false),
        ("http://exa mple.com", false, None, false),
        ("http://a_b.com", true, Some("a_b.com"), true),
        ("http://a.b\\c", true, Some("a.b"), true),
        ("file:///C:/x", false, Some(""), false),
        ("foo://bar.baz/x", true, Some("bar.baz"), false),
        ("http://%41.com", true, Some("a.com"), true),
        ("http://ex%20ample.com", false, None, false),
        ("HTTP://EXAMPLE.COM", true, Some("example.com"), true),
        ("http:example.com", false, None, true),
        ("http:/\\example.com", false, Some("http"), true),
        ("a.b/c?d=e f", true, Some("a.b"), false),
        ("1.2.3.4.5", false, None, false),
        ("http://1.2.3.4.", true, Some("1.2.3.4"), true),
        ("http://a.b./", true, Some("a.b."), true),
        ("ws://a.b", true, Some("a.b"), false),
        ("ssh://h.c", true, Some("h.c"), false),
        ("javascript:alert(1)", false, None, false),
        ("http://ü.com", true, Some("xn--tda.com"), true),
        ("http://[::1", false, None, false),
        ("http://[zz]/", false, None, false),
        ("localhost", true, Some("localhost"), false),
        ("http://localhost./", true, Some("localhost."), true),
        ("https://a.b#frag", true, Some("a.b"), true),
        ("x@y.com", true, Some("y.com"), false),
        ("http://a.b?x", true, Some("a.b"), true),
        ("", false, None, false),
    ];
    // Every column must match the WHATWG result for every input
    for (input, valid, host, supported) in cases {
        assert_eq!(is_valid_url(input), valid, "is_valid_url({input:?})");
        assert_eq!(get_host_name(input).as_deref(), host, "get_host_name({input:?})");
        assert_eq!(
            is_supported_input_url(input),
            supported,
            "is_supported_input_url({input:?})"
        );
    }
}

// ---- regions and video ------------------------------------------------------------------------------------------

#[test]
fn applies_the_minimum_size() {
    let r = |w, h| Rect::<Physical>::new(0.0, 0.0, w, h);
    assert!(is_region_big_enough(&r(5.0, 5.0), 5.0));
    assert!(!is_region_big_enough(&r(4.0, 50.0), 5.0));
}

#[test]
fn clamps_to_the_virtual_screen() {
    let screen = Rect::<Physical>::new(-1920.0, 0.0, 4480.0, 1440.0);
    let clamped = clamp_to_virtual_screen(&Rect::new(-2000.0, 0.0, 200.0, 100.0), &screen);
    assert_eq!(clamped, Some(Rect::new(-1920.0, 0.0, 120.0, 100.0)));
    // Entirely off screen: nothing remains
    assert_eq!(
        clamp_to_virtual_screen(&Rect::new(9000.0, 0.0, 10.0, 10.0), &screen),
        None
    );
}

#[test]
fn handles_even_size_codecs() {
    assert!(is_even_size_required("libx264"));
    assert!(!is_even_size_required("gif"));
    assert_eq!(to_even_size(101, 51), (100, 50));
    // Boundaries: zero stays zero, an even size is unchanged
    assert_eq!(to_even_size(0, 2), (0, 2));
}

// ---- properties -------------------------------------------------------------------------------------------------

proptest! {
    /// Sanitized names never hold characters the platform forbids and are never empty.
    #[test]
    fn sanitized_names_are_valid_for_the_platform(name in ".{0,40}") {
        for platform in [NamePlatform::Windows, NamePlatform::Macos, NamePlatform::Linux] {
            let out = clean(&name, platform);
            prop_assert!(!out.is_empty());
            // "/" and NUL are invalid everywhere
            prop_assert!(!out.contains('/') && !out.contains('\0'));
            // Windows also forbids the reserved punctuation and controls
            if platform == NamePlatform::Windows {
                let bad = out.chars().any(|c| "<>:\"\\|?*".contains(c) || c <= '\u{1f}');
                prop_assert!(!bad);
                prop_assert!(!out.ends_with('.') && !out.ends_with(' '));
            }
            if platform == NamePlatform::Macos {
                prop_assert!(!out.contains(':'));
            }
        }
    }

    /// Even-size rounding is even, never grows and loses at most one pixel.
    #[test]
    fn even_size_is_even_and_never_grows(w in 0u32..100_000, h in 0u32..100_000) {
        let (ew, eh) = to_even_size(w, h);
        prop_assert!(ew % 2 == 0 && eh % 2 == 0);
        prop_assert!(ew <= w && w - ew <= 1 && eh <= h && h - eh <= 1);
    }

    /// A unique name is never one that already exists.
    #[test]
    fn unique_names_do_not_collide(stem in "[a-z]{1,6}", taken in 0usize..8) {
        let existing: Vec<String> = (1..=taken).map(|i| if i == 1 { format!("{stem}.png") } else { format!("{stem} ({i}).png") }).collect();
        let out = unique_file_name(&format!("{stem}.png"), |n| existing.iter().any(|e| e == n));
        prop_assert!(!existing.contains(&out));
    }

    /// URL checks never panic on arbitrary text.
    #[test]
    fn url_rules_never_panic(text in ".{0,60}") {
        let _ = (is_valid_url(&text), get_host_name(&text), is_supported_input_url(&text));
    }
}
