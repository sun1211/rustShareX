//! The options of the file tools (`image`, `index`, `name`, `qr`) that the ported `$TS` cases never reach, and the
//! flag parsing they share. Outputs are decoded and their pixels, positions and headers asserted, never their sizes.
//!
//! Not ported from a `$TS` test: every expectation is read from the `$TS` sources named on each case (a mutation run of
//! the Rust program found these behaviours untested).

use crate::support::{Cli, EXIT_OK, bounds_of, decode, magic, picture, pixel, utc_today};
use serde_json::json;
use sx_e2e_client::png::Rgba;

/// The signature of a PNG file.
const PNG_MAGIC: [u8; 4] = [0x89, 0x50, 0x4e, 0x47];
/// Opaque red, green, blue and the transparent black of an empty canvas.
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

/// Every quantization step of the tables of a JPEG file, in file order (8-bit tables: an id byte, then 64 steps).
fn quantization_steps(jpeg: &[u8]) -> Vec<u8> {
    let mut steps = Vec::new();
    // Skip the start-of-image marker, then walk the segments: 0xFF, marker, a length that counts itself, the payload
    let mut at = 2;
    // Walk every segment until the last one that can hold a header
    while at + 4 <= jpeg.len() {
        let length = usize::from(u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]));
        // A quantization table segment (DQT, 0xFFDB): each table is its id byte followed by 64 steps
        if jpeg[at + 1] == 0xdb {
            // Each quantization table inside the segment
            for table in jpeg[at + 4..at + 2 + length].chunks(65) {
                steps.extend_from_slice(&table[1..]);
            }
        }
        at += 2 + length;
    }
    steps
}

/// The sum of the quantization steps of a JPEG: the coarser the quality setting, the larger it is.
fn coarseness(jpeg: &[u8]) -> u32 {
    quantization_steps(jpeg).iter().map(|s| u32::from(*s)).sum()
}

/// A little-endian `u16` of a byte slice at `at`.
fn le16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

/// Covers: [F-T-11][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:30-31 (`numberFlag` refuses what `Number.isFinite` refuses).
#[test]
fn a_number_flag_that_is_not_finite_is_a_usage_error() {
    let cli = Cli::new();
    cli.write("a.png", picture(4, 4, |_, _| RED));
    // `Number("Infinity")`, `Number("NaN")` and `Number("1e999")` are all not finite
    for value in ["Infinity", "NaN", "1e999"] {
        cli.run(&["image", "resize", "a.png", "-o", "x.png", "--width", value])
            .usage_error("image")
            .stderr_has("--width needs a number.");
    }
    assert!(!cli.exists("x.png"), "nothing is written for a refused number");
    // A finite number in the exponent form is a number: 1e1 is 10
    cli.run(&[
        "image", "resize", "a.png", "-o", "ten.png", "--width", "1e1", "--height", "5",
    ])
    .exits(EXIT_OK);
    let ten = decode(&cli, "ten.png");
    assert_eq!((ten.width(), ten.height()), (10, 5));
}

/// Covers: [F-CLI]
/// Spec: `$TS` apps/cli/src/cli.ts:65 (`parseFlags` over `parseArgs`: a missing value is a usage error) and
/// `node:util` `parseArgs` (a lone `-` is a value, not a flag).
#[test]
fn a_value_flag_without_its_value_is_a_usage_error_and_a_lone_dash_is_a_value() {
    let cli = Cli::new();
    cli.write("a.png", picture(4, 4, |_, _| RED));
    // The flag is the last argument: no value follows
    cli.run(&["image", "resize", "a.png", "-o", "x.png", "--width"])
        .usage_error("image")
        .stderr_has("argument missing");
    // Another flag follows: `parseArgs` refuses it as the value ("argument missing" or "ambiguous" by Node version), it is
    // never taken as the value (that would read "--width needs a number")
    cli.run(&[
        "image", "resize", "a.png", "-o", "x.png", "--width", "--height", "5",
    ])
    .usage_error("image")
    .stderr_has("Option '--width")
    .stderr_lacks("needs a number");
    assert!(!cli.exists("x.png"));
    // A lone dash is the value of --output: the file is named `-`
    cli.run(&[
        "image", "resize", "a.png", "-o", "-", "--width", "4", "--height", "4",
    ])
    .exits(EXIT_OK)
    .stdout_is("Saved -\n");
    assert_eq!(magic(&cli, "-", 4), PNG_MAGIC);
}

/// Covers: [F-T-09][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:23,76 (`start|center|end`, default start) and
/// packages/core/src/features/tools/image/combiner.ts:59-64 (the offset inside the column, both halves truncated).
#[test]
fn combine_aligns_the_narrower_picture_at_the_start_center_or_end_of_its_column() {
    let cli = Cli::new();
    // A 9 px wide red picture above a 20 px wide blue one: the column is 20 px wide
    cli.write("narrow.png", picture(9, 10, |_, _| RED));
    cli.write("wide.png", picture(20, 10, |_, _| BLUE));
    // (flag, first and last column of the red picture): center is 10 - 4 = 6 (integer halves), end is 20 - 9 = 11
    let rows: [(&[&str], u32, u32); 4] = [
        (&[], 0, 8),
        (&["--align", "start"], 0, 8),
        (&["--align", "center"], 6, 14),
        (&["--align", "end"], 11, 19),
    ];
    // One run per alignment flag
    for (flags, first, last) in rows {
        let mut args = vec!["image", "combine", "narrow.png", "wide.png", "-o", "out.png"];
        args.extend_from_slice(flags);
        cli.run(&args).exits(EXIT_OK);
        let image = decode(&cli, "out.png");
        assert_eq!((image.width(), image.height()), (20, 20), "{flags:?}");
        // The first row holds the red picture exactly between its columns and nothing else
        for x in 0..20 {
            // Every column of the first row
            let expected = if (first..=last).contains(&x) { RED } else { CLEAR };
            assert_eq!(
                pixel(&image, x, 0),
                expected,
                "{flags:?} column {x} of the first row"
            );
        }
        // The second picture fills its whole row of the column
        assert_eq!(pixel(&image, 0, 15), BLUE, "{flags:?}");
        assert_eq!(pixel(&image, 19, 15), BLUE, "{flags:?}");
    }
}

/// Covers: [F-T-11][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:105-107 (`--mode fill|fit|stretch`) and
/// packages/core/src/features/tools/image/resizer.ts:21-47 (fill crops to cover, fit keeps the whole picture centered
/// on a transparent canvas, stretch distorts).
#[test]
fn resize_modes_fill_fit_and_stretch_place_the_picture_as_the_original_does() {
    let cli = Cli::new();
    // 40 x 20: a red band to x = 10, green from 10 to 30, blue from 30 to 40
    cli.write(
        "bands.png",
        picture(40, 20, |x, _| {
            // The colour of a column decides its band
            if x < 10 {
                RED
            } else if x < 30 {
                GREEN
            } else {
                BLUE
            }
        }),
    );
    // Each mode to 20 x 20: the colours at x = 2, 10 and 17 of the middle row, and the middle column's top and bottom rows
    // fill crops the centered 20 x 20 square (all green); fit scales to 20 x 10 with 5 transparent rows above and below;
    // stretch squeezes the whole picture
    let rows = [
        ("fill", [GREEN, GREEN, GREEN], [GREEN, GREEN]),
        ("fit", [RED, GREEN, BLUE], [CLEAR, CLEAR]),
        ("stretch", [RED, GREEN, BLUE], [GREEN, GREEN]),
    ];
    // One run per resize mode
    for (mode, middle_row, edge_rows) in rows {
        cli.run(&[
            "image",
            "resize",
            "bands.png",
            "-o",
            "r.png",
            "--width",
            "20",
            "--height",
            "20",
            "--mode",
            mode,
        ])
        .exits(EXIT_OK);
        let image = decode(&cli, "r.png");
        assert_eq!((image.width(), image.height()), (20, 20), "{mode}");
        // Three samples of the middle row
        for (x, expected) in [2, 10, 17].into_iter().zip(middle_row) {
            assert_eq!(pixel(&image, x, 10), expected, "{mode} at ({x}, 10)");
        }
        // The top and the bottom row of the middle column
        for (y, expected) in [1, 18].into_iter().zip(edge_rows) {
            assert_eq!(pixel(&image, 10, y), expected, "{mode} at (10, {y})");
        }
    }
}

/// Covers: [F-T-12][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:114-120 (`jpg` is `jpeg`, the report names the format) and
/// packages/core/src/features/tools/image/converter.ts:74 (a quality for JPEG).
#[test]
fn convert_writes_each_format_by_its_header_and_a_lower_quality_makes_a_coarser_jpeg() {
    let cli = Cli::new();
    // A gradient, so the encoders have something to quantize
    cli.write(
        "in.png",
        picture(32, 32, |x, y| {
            [
                u8::try_from(x * 8).unwrap_or(255),
                u8::try_from(y * 8).unwrap_or(255),
                90,
                255,
            ]
        }),
    );
    // (flag value, first bytes of the file, format named in --json)
    let formats: [(&str, &[u8], &str); 4] = [
        ("png", &PNG_MAGIC, "png"),
        ("jpeg", &[0xff, 0xd8, 0xff], "jpeg"),
        ("jpg", &[0xff, 0xd8, 0xff], "jpeg"),
        ("gif", b"GIF8", "gif"),
    ];
    // One conversion per format name
    for (flag, header, reported) in formats {
        let out = format!("out.{flag}");
        let run = cli.run(&[
            "image", "convert", "in.png", "-o", &out, "--format", flag, "--json",
        ]);
        run.exits(EXIT_OK);
        assert_eq!(
            run.json(),
            json!({ "output": out, "format": reported }),
            "{}",
            run.describe()
        );
        assert_eq!(magic(&cli, &out, header.len()), header, "{flag}");
    }
    // Quality 10 quantizes harder than 90, which quantizes harder than 100 (where every step is 1)
    let mut coarse = Vec::new();
    // One JPEG per quality setting
    for quality in ["10", "90", "100"] {
        let out = format!("q{quality}.jpg");
        cli.run(&[
            "image",
            "convert",
            "in.png",
            "-o",
            &out,
            "--format",
            "jpeg",
            "--quality",
            quality,
        ])
        .exits(EXIT_OK);
        coarse.push((coarseness(&cli.read(&out)), quantization_steps(&cli.read(&out))));
    }
    assert!(
        coarse[0].0 > coarse[1].0 && coarse[1].0 > coarse[2].0,
        "{:?}",
        coarse.iter().map(|c| c.0).collect::<Vec<_>>()
    );
    assert!(
        !coarse[2].1.is_empty() && coarse[2].1.iter().all(|step| *step == 1),
        "quality 100 keeps every step at 1"
    );
}

/// A 100 x 100 black picture and a 10 x 10 white logo: the logo is scaled to 20 % of the canvas, a 20 x 20 square.
fn black_canvas_and_white_logo(cli: &Cli) {
    cli.write("base.png", picture(100, 100, |_, _| [0, 0, 0, 255]));
    cli.write("logo.png", picture(10, 10, |_, _| [255, 255, 255, 255]));
}

/// The pixels of `base.png` that the watermark turned bright (red channel above half).
fn bright_square(image: &Rgba) -> Option<(u32, u32, u32, u32)> {
    bounds_of(image, |p| p[0] > 128)
}

/// Covers: [F-T-13][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:19-22,124-127 (the nine positions, `--margin`, `--opacity`, `--image` makes
/// an image watermark) and packages/core/src/features/watermark/watermark.ts:45-71,126-142 (location, 20 % scale, alpha).
#[test]
fn an_image_watermark_lands_on_each_of_the_nine_positions_with_its_margin_and_opacity() {
    let cli = Cli::new();
    black_canvas_and_white_logo(&cli);
    // (position, margin, left, top): the 20 px square sits `margin` from the chosen edges, centered halves truncated
    let rows = [
        ("top-left", "10", 10, 10),
        ("top-center", "10", 40, 10),
        ("top-right", "10", 70, 10),
        ("middle-left", "10", 10, 40),
        ("center", "10", 40, 40),
        ("middle-right", "10", 70, 40),
        ("bottom-left", "10", 10, 70),
        ("bottom-center", "10", 40, 70),
        ("bottom-right", "10", 70, 70),
        ("top-left", "0", 0, 0),
        ("bottom-right", "25", 55, 55),
    ];
    // One watermark per position and margin
    for (position, margin, left, top) in rows {
        cli.run(&[
            "image",
            "watermark",
            "base.png",
            "-o",
            "w.png",
            "--image",
            "logo.png",
            "--position",
            position,
            "--margin",
            margin,
            "--opacity",
            "100",
        ])
        .exits(EXIT_OK);
        let marked = decode(&cli, "w.png");
        assert_eq!(
            bright_square(&marked),
            Some((left, top, left + 19, top + 19)),
            "{position} with margin {margin}"
        );
    }
    // Opacity is the alpha of the logo over black: 100 % white, 50 % half grey (127 or 128), 25 % a quarter, 0 % nothing
    for (opacity, level) in [("100", 255_u8), ("50", 128), ("25", 64), ("0", 0)] {
        cli.run(&[
            "image",
            "watermark",
            "base.png",
            "-o",
            "w.png",
            "--image",
            "logo.png",
            "--position",
            "center",
            "--opacity",
            opacity,
        ])
        .exits(EXIT_OK);
        let centre = pixel(&decode(&cli, "w.png"), 50, 50);
        assert!(
            centre[..3].iter().all(|channel| channel.abs_diff(level) <= 2),
            "opacity {opacity}: {centre:?} is not about {level}"
        );
    }
    // With both an image and a text, the image is the watermark: one solid 20 px square, no letters
    cli.run(&[
        "image",
        "watermark",
        "base.png",
        "-o",
        "w.png",
        "--image",
        "logo.png",
        "--text",
        "WWWW",
        "--position",
        "center",
        "--opacity",
        "100",
    ])
    .exits(EXIT_OK);
    let both = decode(&cli, "w.png");
    assert_eq!(bright_square(&both), Some((40, 40, 59, 59)));
    assert_eq!(pixel(&both, 41, 41), [255, 255, 255, 255]);
}

/// Covers: [F-T-13][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:127 (`--text`, default "Watermark", `--size`, `--rotation`, `--margin`,
/// `--opacity`) and packages/core/src/features/watermark/watermark.ts:106-123,144-170,176-190 (text, rotation, location).
#[test]
fn a_text_watermark_follows_its_text_size_rotation_margin_and_opacity() {
    let cli = Cli::new();
    cli.write("base.png", picture(300, 300, |_, _| [0, 0, 0, 255]));
    // Runs the tool with `flags` and returns the rectangle of the lit pixels and the brightest red level in it
    let mark = |flags: &[&str]| -> ((u32, u32, u32, u32), u8) {
        let mut args = vec!["image", "watermark", "base.png", "-o", "t.png"];
        args.extend_from_slice(flags);
        cli.run(&args).exits(EXIT_OK);
        let image = decode(&cli, "t.png");
        let area = bounds_of(&image, |p| p[0] > 20).expect("the text is drawn");
        let mut brightest = 0;
        // The brightest level inside the rectangle
        for y in area.1..=area.3 {
            for x in area.0..=area.2 {
                brightest = brightest.max(pixel(&image, x, y)[0]);
            }
        }
        (area, brightest)
    };
    let size = |area: (u32, u32, u32, u32)| (area.2 - area.0 + 1, area.3 - area.1 + 1);
    // The default text is the word "Watermark", at the bottom right (the default position, margin 10 from the edges), far
    // wider than one letter
    let (default_area, default_level) = mark(&[]);
    let (letter_area, _) = mark(&["--text", "I", "--opacity", "100", "--position", "center"]);
    assert!(
        size(default_area).0 > 3 * size(letter_area).0,
        "{default_area:?} {letter_area:?}"
    );
    assert!(
        default_area.2 >= 270 && default_area.3 >= 270 && default_area.1 > 200,
        "bottom right: {default_area:?}"
    );
    // The default opacity is 50 %: half of 255
    assert!(
        default_level.abs_diff(128) <= 3,
        "default opacity gave {default_level}"
    );
    // The size is the font size: four times the size is about four times the height
    let (small, _) = mark(&[
        "--text",
        "WWWW",
        "--size",
        "16",
        "--opacity",
        "100",
        "--position",
        "center",
    ]);
    let (large, _) = mark(&[
        "--text",
        "WWWW",
        "--size",
        "64",
        "--opacity",
        "100",
        "--position",
        "center",
    ]);
    assert!(size(large).1 > 2 * size(small).1, "{small:?} {large:?}");
    // 90 degrees swaps the width and the height of the text
    let (flat, _) = mark(&["--text", "WWWW", "--opacity", "100", "--position", "center"]);
    let (turned, _) = mark(&[
        "--text",
        "WWWW",
        "--rotation",
        "90",
        "--opacity",
        "100",
        "--position",
        "center",
    ]);
    assert!(
        size(flat).0 > 3 * size(flat).1,
        "unrotated text is wide: {flat:?}"
    );
    assert!(
        size(turned).1 > 3 * size(turned).0,
        "rotated text is tall: {turned:?}"
    );
    assert!(
        size(turned).1.abs_diff(size(flat).0) <= 3 && size(turned).0.abs_diff(size(flat).1) <= 3,
        "{flat:?} {turned:?}"
    );
    // The margin moves the text away from the bottom and right edges, one pixel per pixel
    let (edge, _) = mark(&["--text", "WWWW", "--opacity", "100", "--margin", "0"]);
    let (inset, _) = mark(&["--text", "WWWW", "--opacity", "100", "--margin", "40"]);
    assert_eq!(
        (edge.2 - inset.2, edge.3 - inset.3),
        (40, 40),
        "{edge:?} {inset:?}"
    );
    // The opacity is the alpha of the text over black
    let (_, quarter) = mark(&["--text", "WWWW", "--opacity", "25", "--position", "center"]);
    let (_, full) = mark(&["--text", "WWWW", "--opacity", "100", "--position", "center"]);
    assert!(quarter.abs_diff(64) <= 3 && full == 255, "{quarter} {full}");
}

/// Covers: [F-T-16][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/image.ts:152-154 (`--bits 8|32`, default 32) and
/// packages/core/src/formats/image/ico.ts:118-132 (the directory entry: size, planes 1, the bit depth).
#[test]
fn icon_bits_set_the_bit_count_of_every_directory_entry_and_other_depths_are_refused() {
    let cli = Cli::new();
    cli.write(
        "src.png",
        picture(64, 64, |x, y| {
            [
                u8::try_from(x * 4).unwrap_or(255),
                u8::try_from(y * 4).unwrap_or(255),
                7,
                255,
            ]
        }),
    );
    // No flag is 32 bits; 8 is the indexed palette
    for (flags, bits) in [
        (&[][..], 32),
        (&["--bits", "8"][..], 8),
        (&["--bits", "32"][..], 32),
    ] {
        let mut args = vec!["image", "icon", "src.png", "-o", "i.ico", "--sizes", "16,48,256"];
        args.extend_from_slice(flags);
        cli.run(&args).exits(EXIT_OK);
        let ico = cli.read("i.ico");
        // ICONDIR: reserved 0, type 1, three images
        assert_eq!(ico[..6], [0, 0, 1, 0, 3, 0], "{flags:?}");
        // Each 16-byte entry: the side (0 stands for 256), colour count 0, reserved 0, planes 1, then the bit count
        for (index, side) in [16_u8, 48, 0].into_iter().enumerate() {
            let entry = 6 + index * 16;
            assert_eq!(ico[entry], side, "{flags:?} entry {index} width");
            assert_eq!(ico[entry + 1], side, "{flags:?} entry {index} height");
            assert_eq!(le16(&ico, entry + 4), 1, "{flags:?} entry {index} planes");
            assert_eq!(le16(&ico, entry + 6), bits, "{flags:?} entry {index} bit count");
        }
    }
    // Only 8 and 32 exist
    cli.run(&["image", "icon", "src.png", "-o", "i.ico", "--bits", "16"])
        .usage_error("image")
        .stderr_has("--bits takes 8 or 32.");
}

/// The tree of the `index` cases: a visible file, a hidden file, a sub folder with a file and a hidden sub folder.
fn index_tree(cli: &Cli) {
    cli.write("tree/a.txt", "a");
    cli.write("tree/.secret", "s");
    cli.write("tree/sub/b.bin", "bb");
    cli.write("tree/.hid/h.txt", "h");
}

/// Replaces the stamp of a listing's footer (`2026-01-31 at 23:59:59 UTC`) by `<STAMP>` after checking that it is a UTC
/// stamp of one of `days` (the days before and after the run: a run may straddle midnight).
fn mask_stamp(listing: &str, days: &[String]) -> String {
    // The stamp follows the footer's name and " on "; it is 26 characters: `YYYY-MM-DD at HH:MM:SS UTC`
    let name = listing
        .find("ShareX Directory Indexer")
        .expect("the listing has a footer");
    let from = name + listing[name..].find(" on ").expect("the stamp follows ' on '") + 4;
    let stamp = &listing[from..from + 26];
    assert!(
        days.iter().any(|day| stamp.starts_with(day.as_str())),
        "{stamp} is not a stamp of {days:?}"
    );
    // The rest is ` at ` and a clock time with two digits per part, then ` UTC`
    assert_eq!(&stamp[10..14], " at ", "{stamp}");
    assert_eq!(&stamp[22..], " UTC", "{stamp}");
    let clock = &stamp.as_bytes()[14..22];
    assert!(
        clock.iter().enumerate().all(|(i, b)| if i == 2 || i == 5 {
            *b == b':'
        } else {
            b.is_ascii_digit()
        }),
        "{stamp} has no HH:MM:SS clock"
    );
    format!("{}<STAMP>{}", &listing[..from], &listing[from + 26..])
}

/// The names of today as the footer writes them (`2026-01-31`): the day before and the day after the run, which may straddle midnight.
fn days_around(run: impl FnOnce()) -> Vec<String> {
    let day = |(year, month, date): (i64, u32, u32)| format!("{year:04}-{month:02}-{date:02}");
    let before = utc_today();
    run();
    vec![day(before), day(utc_today())]
}

/// Covers: [F-T-08][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/index-folder.ts:25-34 (`--hidden`, `--no-sizes`, `--no-footer`, LF line ends, one
/// trailing newline) and packages/core/src/features/tools/indexer/indexer.ts:130-163 (the text listing and its footer).
#[test]
fn index_text_options_show_hidden_files_sizes_and_the_footer_with_todays_date_and_one_final_newline() {
    let cli = Cli::new();
    index_tree(&cli);
    // The footer line is 129 characters (41 + the 26 of the stamp + 62): the rule above it is as long
    let rule = "_".repeat(129);
    let footer = "Generated by ShareX Directory Indexer on <STAMP>. Latest version can be downloaded from: https://getsharex.com";
    let mut default = None;
    let days = days_around(|| default = Some(cli.run(&["index", "tree", "--format", "txt"])));
    let default = default.expect("the run happened");
    default.exits(EXIT_OK);
    // The stamp is today's; then the whole text is compared: folders first, sizes, no hidden file, the rule, the
    // footer, LF line ends and exactly one newline at the end
    assert_eq!(
        mask_stamp(&default.stdout, &days),
        format!("tree [3 B]\n|___sub [2 B]\n|___|___b.bin [2 B]\n|___a.txt [1 B]\n{rule}\n{footer}\n"),
        "{}",
        default.describe()
    );
    // Each option on its own, without the footer: hidden files and their sizes, no sizes at all
    let rows: [(&[&str], &str); 3] = [
        (
            &[],
            "tree [3 B]\n|___sub [2 B]\n|___|___b.bin [2 B]\n|___a.txt [1 B]\n",
        ),
        (
            &["--hidden"],
            "tree [5 B]\n|___.hid [1 B]\n|___|___h.txt [1 B]\n|___sub [2 B]\n|___|___b.bin [2 B]\n|___.secret [1 B]\n|___a.txt [1 B]\n",
        ),
        (&["--no-sizes"], "tree\n|___sub\n|___|___b.bin\n|___a.txt\n"),
    ];
    // One run per option
    for (flags, expected) in rows {
        let mut args = vec!["index", "tree", "--format", "txt", "--no-footer"];
        args.extend_from_slice(flags);
        cli.run(&args).exits(EXIT_OK).stdout_is(expected);
    }
    // To a file the text is written as it is, without the newline that standard output adds (index-folder.ts:34-35)
    cli.run(&[
        "index",
        "tree",
        "--format",
        "txt",
        "--no-footer",
        "--output",
        "list.txt",
    ])
    .exits(EXIT_OK)
    .stdout_is("Saved list.txt\n");
    assert_eq!(
        cli.read("list.txt"),
        b"tree [3 B]\n|___sub [2 B]\n|___|___b.bin [2 B]\n|___a.txt [1 B]"
    );
}

/// Covers: [F-T-08][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/index-folder.ts:25-34 and packages/core/src/features/tools/indexer/indexer.ts:165-226
/// (the HTML listing: size spans, folder counts, the footer div with the stamp).
#[test]
fn index_html_options_show_sizes_hidden_files_and_the_footer_with_todays_date() {
    let cli = Cli::new();
    index_tree(&cli);
    // Default: sizes on the folder heading and the file, the footer as the last block before the body ends
    let mut default = None;
    let days = days_around(|| default = Some(cli.run(&["index", "tree"])));
    let default = default.expect("the run happened");
    default.exits(EXIT_OK);
    let page = mask_stamp(&default.stdout, &days);
    assert!(
        page.contains("<h1>tree <span class=\"FolderInfo\">3 B (2 files, 1 folder)</span></h1>\n"),
        "{page}"
    );
    assert!(
        page.contains("<li>a.txt <span class=\"FileSize\">1 B</span></li>\n"),
        "{page}"
    );
    assert!(!page.contains(".secret") && !page.contains(".hid"), "{page}");
    // LF line ends, the footer, and exactly one newline after the closing tag
    assert!(!page.contains('\r'), "{page}");
    assert!(
        page.ends_with(
            "</div>\n<div>Generated by <a href=\"https://getsharex.com\">ShareX Directory Indexer</a> on <STAMP></div>\n</body>\n</html>\n"
        ),
        "{page}"
    );
    // Hidden files join, and their sizes with them; without sizes only the counts stay; without the footer the body ends
    let hidden = cli.run(&["index", "tree", "--hidden", "--no-footer"]);
    hidden.exits(EXIT_OK);
    assert!(
        hidden
            .stdout
            .contains("<li>.secret <span class=\"FileSize\">1 B</span></li>\n"),
        "{}",
        hidden.describe()
    );
    assert!(
        hidden.stdout.contains("5 B (4 files, 2 folders)"),
        "{}",
        hidden.describe()
    );
    // The hidden folder is listed too, as a second level heading with its own counts
    assert!(
        hidden
            .stdout
            .contains("<h2>.hid <span class=\"FolderInfo\">1 B (1 file)</span></h2>\n"),
        "{}",
        hidden.describe()
    );
    let plain = cli.run(&["index", "tree", "--no-sizes", "--no-footer"]);
    plain.exits(EXIT_OK);
    assert!(
        plain
            .stdout
            .contains("<h1>tree <span class=\"FolderInfo\">(2 files, 1 folder)</span></h1>\n"),
        "{}",
        plain.describe()
    );
    assert!(plain.stdout.contains("<li>a.txt</li>\n"), "{}", plain.describe());
    assert!(
        plain.stdout.ends_with("</div>\n</body>\n</html>\n"),
        "{}",
        plain.describe()
    );
    assert!(!plain.stdout.contains("Generated by"), "{}", plain.describe());
}

/// Covers: [F-T-08][F-CLI]
/// BUG (red): the Rust program prints an empty root name for `index tree/` and keeps `..` as a name.
/// Spec: `$TS` apps/cli/src/context.ts:25 (`resolve` is Node's `path.resolve`: it drops a trailing separator and
/// resolves `.` and `..`), so every spelling of the folder gives the listing of the plain name, title included.
#[test]
fn a_folder_spelled_with_a_trailing_slash_or_dot_segments_gives_the_listing_of_its_plain_name() {
    let cli = Cli::new();
    index_tree(&cli);
    let mut differing = Vec::new();
    // Each format names the root: the text row and the page title
    for format in ["txt", "html"] {
        let plain = cli.run(&["index", "tree", "--format", format, "--no-footer"]);
        plain.exits(EXIT_OK);
        // The reference itself names the root "tree"
        assert!(plain.stdout.contains("tree"), "{}", plain.describe());
        // Each other spelling of the same folder
        for spelling in ["tree/", "tree//", "./tree", "tree/sub/.."] {
            let run = cli.run(&["index", spelling, "--format", format, "--no-footer"]);
            // Collect every spelling that differs, so one failure lists them all
            if run.stdout != plain.stdout {
                differing.push(format!(
                    "{spelling} ({format}): {:?}",
                    run.stdout.lines().next().unwrap_or_default()
                ));
            }
        }
    }
    assert!(
        differing.is_empty(),
        "listings that differ from `index tree`: {differing:#?}"
    );
}

/// The text for the platform this test runs on: `$TS` gives `process.platform` to the name parser.
fn per_os(windows: &'static str, macos: &'static str, linux: &'static str) -> &'static str {
    // Exactly one platform is compiled in
    if cfg!(windows) {
        windows
    } else if cfg!(target_os = "macos") {
        macos
    } else {
        linux
    }
}

/// Covers: [F-NAME][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/name.ts:15-18,25,31 (`--type`, default filename, `--title` is `%t`) and
/// packages/core/src/formats/name-pattern/evaluate.ts:72-79,212,264-282 and domain/rules/file-names.ts:14-23 (what each
/// parser type keeps, strips or encodes; Windows strips `<>:"/\|?*`, macOS `:` and `/`, Linux `/`).
#[test]
fn name_types_decide_what_is_kept_stripped_or_encoded_and_the_title_fills_the_window_token() {
    let cli = Cli::new();
    // A pattern with a new-line token, a colon, a slash, a space and an angle bracket: each type treats them its way
    let pattern = "a%nb:c/d e<f";
    let by_type = per_os("a%nbcd ef", "a%nbcd e<f", "a%nb:cd e<f");
    let by_path = per_os("a%nbc/d ef", "a%nbc/d e<f", "a%nb:c/d e<f");
    // A window title with a space, a colon and a slash; file types also clean it
    let title = "My App: v1/2";
    let titled = per_os("My_App_v12", "My_App_v12", "My_App:_v12");
    // (--type, pattern, --title, expected output)
    let rows: [(Option<&str>, &str, Option<&str>, &str); 9] = [
        (Some("default"), pattern, None, "a%nb:c/d e<f"),
        (Some("text"), pattern, None, "a\nb:c/d e<f"),
        (Some("filename"), pattern, None, by_type),
        // No --type is the file name type
        (None, pattern, None, by_type),
        (Some("filepath"), pattern, None, by_path),
        // The type is read in any letter case
        (Some("URL"), pattern, None, "a%nb:c/d%20e<f"),
        (Some("default"), "%t", Some(title), "My_App:_v1/2"),
        (Some("filename"), "%t", Some(title), titled),
        (Some("filepath"), "%t", Some(title), titled),
    ];
    // One run per row of the table
    for (kind, text, window, expected) in rows {
        let mut args = vec!["name", text];
        // The optional flags, in the order the usage shows them
        if let Some(kind) = kind {
            args.extend(["--type", kind]);
        }
        // The window title is optional
        if let Some(window) = window {
            args.extend(["--title", window]);
        }
        cli.run(&args).exits(EXIT_OK).stdout_is(&format!("{expected}\n"));
    }
}

/// Covers: [F-T-02][F-CLI]
/// Spec: `$TS` apps/cli/src/commands/qr.ts:36,46-51 (the extension, in any case, picks the encoder: `jpg` and `jpeg` a JPEG
/// at quality 100, `bmp` a BMP, anything else a PNG) and packages/core/src/features/tools/qr/encode.ts:51-62 (the side).
#[test]
fn qr_encode_writes_a_quality_100_jpeg_for_jpg_and_jpeg_a_bmp_for_bmp_and_a_png_for_anything_else() {
    let cli = Cli::new();
    let text = "https://getsharex.com";
    // One output file per extension
    for name in ["q.jpg", "q.jpeg", "Q.JPG", "q.bmp", "q.xyz"] {
        cli.run(&["qr", "encode", text, "--output", name, "--size", "200"])
            .exits(EXIT_OK);
        let bytes = cli.read(name);
        // The header of the format the extension asks for
        match name {
            // A JPEG whose every quantization step is 1: the encoder ran at quality 100
            "q.jpg" | "q.jpeg" | "Q.JPG" => {
                assert_eq!(bytes[..3], [0xff, 0xd8, 0xff], "{name}");
                let steps = quantization_steps(&bytes);
                assert!(
                    !steps.is_empty() && steps.iter().all(|step| *step == 1),
                    "{name}: {steps:?}"
                );
            }
            // A BMP: `BM`, then the picture's width and height (the height is negative for a top-down bitmap) at 18 and 22
            "q.bmp" => {
                assert_eq!(bytes[..2], *b"BM", "{name}");
                let side =
                    |at: usize| i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
                assert_eq!((side(18), side(22).abs()), (200, 200), "{name}");
            }
            // The rest is a PNG
            _ => assert_eq!(bytes[..4], PNG_MAGIC, "{name}"),
        }
        // Whatever the format, the code in it reads back as the text
        cli.run(&["qr", "decode", name])
            .exits(EXIT_OK)
            .stdout_is(&format!("{text}\n"));
    }
}
