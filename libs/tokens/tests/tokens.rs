//! Ported from `$TS packages/core/test/tokens/tokens.test.ts` (same behaviour sentences, same values), plus edge
//! cases for empty input, boundaries and the failure paths. Extra reference values come from running the `$TS`
//! algorithm in Node.

use sx_tokens::{
    ActionArgsInput, MARKDOWN_LINKED_IMAGE, PixelColor, PixelPosition, UploadInfoInput, UploadResult,
    action_output_path, build_action_argv, format_pixel_info, format_upload_info, get_color_name,
    get_proper_name, matches_action_extension, tokenize_args,
};

/// The shared upload fixture of the `$TS` test.
fn info() -> UploadInfoInput {
    UploadInfoInput {
        result: Some(UploadResult {
            url: Some("https://i.example/a.png".into()),
            shortened_url: Some("https://s.example/x".into()),
            thumbnail_url: Some("https://i.example/t.png".into()),
            deletion_url: Some("https://i.example/del".into()),
        }),
        file_name: Some("a.png".into()),
        file_path: Some("/pics/shots/a.png".into()),
        thumbnail_file_path: Some("/pics/shots/a_th.png".into()),
        upload_duration_ms: Some(1234),
    }
}

/// Covers: [F-UP-38]
#[test]
fn upload_info_every_token_expands() {
    // Ported: it.each over the 13 tokens
    let cases = [
        ("$result", "https://s.example/x"),
        ("$url", "https://i.example/a.png"),
        ("$shorturl", "https://s.example/x"),
        ("$thumbnailurl", "https://i.example/t.png"),
        ("$deletionurl", "https://i.example/del"),
        ("$filepath", "/pics/shots/a.png"),
        ("$filename", "a.png"),
        ("$filenamenoext", "a"),
        ("$folderpath", "/pics/shots"),
        ("$foldername", "shots"),
        ("$thumbnailfilename", "a_th.png"),
        ("$thumbnailfilenamenoext", "a_th"),
        ("$uploadtime", "1234"),
    ];
    // One assertion per token, named by the token
    for (token, expected) in cases {
        assert_eq!(format_upload_info(token, &info()), expected, "{token}");
    }
}

/// Covers: [F-UP-38]
#[test]
fn upload_info_handles_windows_paths_and_templates() {
    let mut windows = info();
    windows.file_path = Some("C:\\Users\\me\\Pics\\a.png".into());
    assert_eq!(
        format_upload_info("$foldername/$filename", &windows),
        "Pics/a.png"
    );
    assert_eq!(
        format_upload_info(MARKDOWN_LINKED_IMAGE, &info()),
        "[![](https://i.example/t.png)](https://i.example/a.png)"
    );
}

/// Covers: [F-UP-38]
#[test]
fn upload_info_result_is_the_url_without_a_shortened_url() {
    // Original: UploadResult.ToString
    let mut only_url = info();
    only_url.result = Some(UploadResult {
        url: Some("https://i.example/a.png".into()),
        ..UploadResult::default()
    });
    assert_eq!(
        format_upload_info("$result", &only_url),
        "https://i.example/a.png"
    );
}

/// Covers: [F-UP-38]
#[test]
fn upload_info_falls_back_to_the_file_path_when_the_result_is_empty() {
    let mut empty = info();
    empty.result = Some(UploadResult::default());
    assert_eq!(format_upload_info("$result", &empty), "/pics/shots/a.png");
    // An empty shortened URL does not win over the URL
    empty.result = Some(UploadResult {
        url: Some("u".into()),
        shortened_url: Some(String::new()),
        ..UploadResult::default()
    });
    assert_eq!(format_upload_info("$result", &empty), "u");
}

/// Covers: [F-UP-38]
#[test]
fn upload_info_leaves_tokens_without_data_untouched() {
    let sparse = UploadInfoInput {
        file_name: Some("x.txt".into()),
        ..UploadInfoInput::default()
    };
    assert_eq!(
        format_upload_info("$uploadtime|$filename", &sparse),
        "$uploadtime|x.txt"
    );
    assert_eq!(format_upload_info("", &info()), "");
    // No result: URL tokens stay as written
    assert_eq!(format_upload_info("$url $result", &sparse), "$url $result");
}

/// Covers: [F-UP-38]
#[test]
fn upload_info_path_edges() {
    let mut p = UploadInfoInput {
        file_path: Some("/a.png".into()),
        ..UploadInfoInput::default()
    };
    // A root-only path keeps its root, its folder name is empty
    assert_eq!(format_upload_info("[$folderpath][$foldername]", &p), "[/][]");
    // A bare name has no folder
    p.file_path = Some("a.png".into());
    assert_eq!(format_upload_info("[$folderpath][$foldername]", &p), "[][]");
    // A dot-file keeps its whole name; a double extension loses only the last
    p.file_name = Some(".gitignore".into());
    assert_eq!(format_upload_info("$filenamenoext", &p), ".gitignore");
    p.file_name = Some("a.tar.gz".into());
    assert_eq!(format_upload_info("$filenamenoext", &p), "a.tar");
    // An upload time of zero is a value, not "missing"
    p.upload_duration_ms = Some(0);
    assert_eq!(format_upload_info("$uploadtime", &p), "0");
    // Non-ASCII names survive
    p.file_name = Some("snímek ✓.png".into());
    assert_eq!(format_upload_info("$filenamenoext", &p), "snímek ✓");
}

/// Covers: [F-UP-38]
#[test]
fn action_tokenize_keeps_quoted_groups_together() {
    assert_eq!(
        tokenize_args("-i \"$input\" --name=\"a b\" -v"),
        ["-i", "$input", "--name=a b", "-v"]
    );
    assert_eq!(tokenize_args("\"\""), [""]);
    assert!(tokenize_args("   ").is_empty());
    assert!(tokenize_args("").is_empty());
}

/// Covers: [F-UP-38]
#[test]
fn action_tokenize_edges() {
    // An unterminated quote groups the rest of the text
    assert_eq!(tokenize_args("a \"b c"), ["a", "b c"]);
    // Tabs and newlines separate like spaces; backslashes are literal (Windows paths)
    assert_eq!(tokenize_args("a\tb\nC:\\x\\y"), ["a", "b", "C:\\x\\y"]);
    // A quote in the middle of an element joins its parts
    assert_eq!(tokenize_args("a\"b c\"d"), ["ab cd"]);
}

/// Covers: [F-UP-38]
#[test]
fn action_argv_substitutes_whole_elements() {
    let argv = build_action_argv(
        "-i \"$input\" -o %output",
        &ActionArgsInput {
            input: "/my pics/a b.png",
            output: Some("/my pics/a b.jpg"),
        },
    );
    assert_eq!(argv, ["-i", "/my pics/a b.png", "-o", "/my pics/a b.jpg"]);
}

/// Covers: [F-UP-38]
#[test]
fn action_argv_defaults_to_the_input_and_keeps_unknown_output() {
    assert_eq!(
        build_action_argv(
            "",
            &ActionArgsInput {
                input: "/a.png",
                output: None
            }
        ),
        ["/a.png"]
    );
    assert_eq!(
        build_action_argv(
            "$output",
            &ActionArgsInput {
                input: "/a.png",
                output: None
            }
        ),
        ["$output"]
    );
}

/// Covers: [F-UP-38]
#[test]
fn action_argv_values_never_split_or_rescan() {
    // A value with spaces and quotes stays one element
    let argv = build_action_argv(
        "%input",
        &ActionArgsInput {
            input: "a \"b\" c",
            output: None,
        },
    );
    assert_eq!(argv, ["a \"b\" c"]);
    // A value that looks like another placeholder is not substituted again
    let argv = build_action_argv(
        "--in=$input",
        &ActionArgsInput {
            input: "/x/$output.png",
            output: Some("OUT"),
        },
    );
    assert_eq!(argv, ["--in=/x/$output.png"]);
    // Both forms and repeated tokens in one element
    let argv = build_action_argv(
        "$input:%input",
        &ActionArgsInput {
            input: "i",
            output: None,
        },
    );
    assert_eq!(argv, ["i:i"]);
}

/// Covers: [F-UP-38]
#[test]
fn action_output_path_derives_from_the_extension() {
    assert_eq!(action_output_path("/p/a.png", Some("jpg")), "/p/a.jpg");
    assert_eq!(action_output_path("C:\\p\\a.png", Some(".webp")), "C:\\p\\a.webp");
    assert_eq!(action_output_path("/p/a.png", Some(" ")), "/p/a.png");
    assert_eq!(action_output_path("/p/a.png", None), "/p/a.png");
    // No dot: the whole name is the stem; a leading dot is not an extension
    assert_eq!(action_output_path("/p/a", Some("x")), "/p/a.x");
    assert_eq!(action_output_path("/p/.hid", Some("x")), "/p/.hid.x");
    assert_eq!(action_output_path("a.png", Some("x")), "a.x");
}

/// Covers: [F-UP-38]
#[test]
fn action_extension_filter() {
    assert!(matches_action_extension("/a.PNG", Some("png, jpg")));
    assert!(!matches_action_extension("/a.gif", Some(".png;.jpg")));
    assert!(matches_action_extension("/a.gif", Some("")));
    assert!(matches_action_extension("/a.gif", None));
    // Only separators and dots in the list: nothing can match
    assert!(!matches_action_extension("/a.gif", Some(" , ;")));
    // A path without a dot compares the whole text
    assert!(!matches_action_extension("noext", Some("png")));
}

fn px(template: &str, color: (u8, u8, u8)) -> String {
    let c = PixelColor {
        r: color.0,
        g: color.1,
        b: color.2,
    };
    format_pixel_info(template, &c, &PixelPosition { x: 10, y: 20 }, "\n")
}

/// Covers: [F-UP-38]
#[test]
fn pixel_info_tokens_expand() {
    let cases = [
        ("$r255,$g255,$b255", "255,128,0"),
        ("$hex", "ff8000"),
        ("$HEX", "FF8000"),
        ("$rhex$ghex$bhex", "ff8000"),
        ("$rHEX-$gHEX-$bHEX", "FF-80-00"),
        ("$r1", "1"),
        ("$g1", "0.502"),
        ("$g1{5}", "0.50196"),
        ("$g1{0}", "1"),
        ("$c100/$m100/$y100/$k100", "0/49.8/100/0"),
        ("$x,$y", "10,20"),
        ("$r $g $b", "255 128 0"),
        ("a$nb", "a\nb"),
        ("$name", "Dark orange"),
    ];
    // One assertion per template, named by the template
    for (template, expected) in cases {
        assert_eq!(px(template, (255, 128, 0)), expected, "{template}");
    }
}

/// Covers: [F-UP-38]
#[test]
fn pixel_info_rounds_exact_halves_away_from_zero_despite_float_error() {
    // 96.875 is stored as 96.87499…, so only the epsilon lifts it onto the half (original: Math.Round AwayFromZero)
    assert_eq!(px("$m100", (0, 5, 160)), "96.88");
    assert_eq!(px("$y100", (0, 32, 5)), "84.38");
}

/// Covers: [F-UP-38]
#[test]
fn pixel_info_black_cmyk_does_not_divide_by_zero() {
    assert_eq!(px("$k100", (0, 0, 0)), "100");
    assert_eq!(px("$c100 $m100 $y100", (0, 0, 0)), "0 0 0");
}

/// Covers: [F-UP-38]
#[test]
fn pixel_info_edges() {
    // Reference values from the `$TS` algorithm run in Node
    assert_eq!(px("$c100/$m100/$y100/$k100", (10, 200, 30)), "95/0/85/21.57");
    assert_eq!(px("$c100/$m100/$y100/$k100", (1, 2, 3)), "66.67/33.33/0/98.82");
    assert_eq!(px("$c100$k100", (255, 255, 255)), "00");
    // 15 digits is the cap; larger counts clamp, garbage counts are 0 decimals
    assert_eq!(px("$g1{15}", (0, 128, 0)), "0.501960784313726");
    assert_eq!(px("$g1{99}", (0, 128, 0)), "0.501960784313726");
    assert_eq!(px("$g1{abc}", (0, 128, 0)), "1");
    assert_eq!(px("$g1{-3}", (0, 128, 0)), "1");
    assert_eq!(px("$r1{7}", (200, 0, 0)), "0.7843137");
    assert_eq!(px("$r1{3,x}", (1, 0, 0)), "0.004");
    // The zero channel prints as 0, never -0
    assert_eq!(px("$r1 $r1{2}", (0, 0, 0)), "0 0");
    // An unclosed brace leaves the text after the 3-decimal bare token
    assert_eq!(px("$g1{5", (0, 128, 0)), "0.502{5");
    // Case-insensitive tokens, unknown tokens untouched, empty template empty
    assert_eq!(px("$R255 $X $Name", (1, 2, 3)), "1 10 Black");
    assert_eq!(px("$zzz $", (1, 2, 3)), "$zzz $");
    assert_eq!(px("", (1, 2, 3)), "");
    // Negative and large positions print as integers
    let c = PixelColor { r: 0, g: 0, b: 0 };
    assert_eq!(
        format_pixel_info("$x,$y", &c, &PixelPosition { x: -5, y: 2_000_000 }, "\r\n"),
        "-5,2000000"
    );
    assert_eq!(
        format_pixel_info("a$nb", &c, &PixelPosition { x: 0, y: 0 }, "\r\n"),
        "a\r\nb"
    );
}

/// Covers: [F-UP-38]
#[test]
fn pixel_info_names_colors() {
    assert_eq!(get_color_name(255, 0, 0), "Red");
    assert_eq!(get_color_name(250, 250, 250), "Snow");
    assert_eq!(get_color_name(250, 250, 210), "Light goldenrod yellow");
    // Black is the seed; Aqua precedes the identical Cyan
    assert_eq!(get_color_name(0, 0, 0), "Black");
    assert_eq!(get_color_name(0, 255, 255), "Aqua");
    assert_eq!(get_proper_name("DarkSlateGray"), "Dark slate gray");
    assert_eq!(get_proper_name("Rotate180"), "Rotate 180");
    assert_eq!(get_proper_name("Color123Red"), "Color 123 red");
    assert_eq!(get_proper_name(""), "");
}

/// Covers: [F-UP-38]
#[test]
fn known_color_table_matches_the_color_lib_copy() {
    // The same checksum is asserted in `sx-color`; the two libs may not depend on each other
    assert_eq!(sx_tokens::KNOWN_COLORS.len(), 140);
    let sum: u64 = sx_tokens::KNOWN_COLORS
        .iter()
        .map(|(_, rgb)| u64::from(*rgb))
        .sum();
    assert_eq!(sum, 1_514_527_814);
    let names: Vec<&str> = sx_tokens::KNOWN_COLORS.iter().map(|(n, _)| *n).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// Covers: [F-UP-38]
        #[test]
        fn pixel_info_never_panics(template in "\\PC{0,40}", r: u8, g: u8, b: u8) {
            let _ = px(&template, (r, g, b));
        }

        /// Covers: [F-UP-38]
        #[test]
        fn upload_info_without_tokens_is_identity(text in "[a-zA-Z0-9 /.:-]{0,40}") {
            prop_assert_eq!(format_upload_info(&text, &info()), text);
        }

        /// Covers: [F-UP-38]
        #[test]
        fn quoted_values_stay_one_element(value in "[a-z ]{1,20}") {
            let argv = build_action_argv("-i \"$input\"", &ActionArgsInput { input: &value, output: None });
            prop_assert_eq!(argv, vec!["-i".to_string(), value]);
        }
    }
}
