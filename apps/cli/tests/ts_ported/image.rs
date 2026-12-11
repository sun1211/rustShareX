//! `sharex image <tool>`: combine, split, resize, convert, watermark, thumbnail, compare and icon on files.
//!
//! Ported from: `$TS` `apps/cli/test/image.test.ts` (5 cases).

use crate::support::{Cli, EXIT_FAILED, EXIT_NOT_FOUND, EXIT_OK, magic, number, png};
use serde_json::json;

/// The signature of a PNG file.
const PNG_MAGIC: [u8; 4] = [0x89, 0x50, 0x4e, 0x47];

/// Covers: [F-T-09][F-CLI]
/// Ported: $TS apps/cli/test/image.test.ts:12
/// "combine joins images into one PNG and needs two inputs and --output"
#[test]
fn combine_joins_images_into_one_png_and_needs_two_inputs_and_output() {
    // Scenario: two images, then one, then no output
    let cli = Cli::new();
    cli.write("a.png", png(10, 10, 255, 0, 0));
    cli.write("b.png", png(10, 10, 0, 0, 255));
    // Two inputs combine into the output; --json reports the file and the count, exactly
    let done = cli.run(&[
        "image",
        "combine",
        "a.png",
        "b.png",
        "-o",
        "out.png",
        "--horizontal",
        "--space",
        "2",
        "--json",
    ]);
    done.ok();
    assert_eq!(
        done.json(),
        json!({ "output": "out.png", "images": 2 }),
        "{}",
        done.describe()
    );
    assert_eq!(magic(&cli, "out.png", 4), PNG_MAGIC);
    // One picture combines into nothing
    cli.run(&["image", "combine", "a.png", "-o", "x.png"])
        .usage_error("image");
    // No --output is a usage error
    cli.run(&["image", "combine", "a.png", "b.png"])
        .usage_error("image");
    // Only start, center and end align
    cli.run(&[
        "image", "combine", "a.png", "b.png", "-o", "x.png", "--align", "middle",
    ])
    .usage_error("image");
}

/// Covers: [F-T-11][F-T-12][F-T-14][F-CLI]
/// Ported: $TS apps/cli/test/image.test.ts:27
/// "resize writes PNG or JPEG at the asked size; convert changes format; thumbnail writes a JPEG"
#[test]
fn resize_writes_png_or_jpeg_convert_changes_format_and_thumbnail_writes_a_jpeg() {
    // Scenario: each single-file tool
    let cli = Cli::new();
    cli.write("a.png", png(40, 20, 10, 20, 30));
    // Resize to a JPEG at the asked size
    cli.run(&[
        "image", "resize", "a.png", "-o", "r.jpg", "--width", "20", "--height", "10", "--format", "jpeg",
        "--mode", "stretch",
    ])
    .exits(EXIT_OK);
    assert_eq!(magic(&cli, "r.jpg", 2), [0xff, 0xd8]);
    // Convert to a BMP
    cli.run(&["image", "convert", "a.png", "-o", "c.bmp", "--format", "bmp"])
        .exits(EXIT_OK);
    assert_eq!(magic(&cli, "c.bmp", 2), [0x42, 0x4d]);
    // Convert to a lossless WebP
    cli.run(&[
        "image",
        "convert",
        "a.png",
        "-o",
        "c.webp",
        "-f",
        "webp",
        "--lossless",
    ])
    .exits(EXIT_OK);
    // The thumbnail is a JPEG
    cli.run(&[
        "image",
        "thumbnail",
        "a.png",
        "-o",
        "t.jpg",
        "--width",
        "8",
        "--height",
        "8",
    ])
    .exits(EXIT_OK);
    assert_eq!(magic(&cli, "t.jpg", 2), [0xff, 0xd8]);
    // A resize mode, a converter format and a size the tools do not have are usage errors
    cli.run(&["image", "resize", "a.png", "-o", "x.png", "--mode", "zoom"])
        .usage_error("image");
    cli.run(&["image", "convert", "a.png", "-o", "x", "--format", "tiff"])
        .usage_error("image");
    cli.run(&["image", "resize", "a.png", "-o", "x.png", "--width", "wide"])
        .usage_error("image");
}

/// Covers: [F-T-10][F-CLI]
/// Ported: $TS apps/cli/test/image.test.ts:45
/// "split writes numbered tiles beside the image or into --output-dir"
#[test]
fn split_writes_numbered_tiles_beside_the_image_or_into_the_output_dir() {
    // Scenario: 2 x 2 tiles
    let cli = Cli::new();
    cli.write("pic.png", png(20, 20, 1, 2, 3));
    let result = cli.run(&[
        "image",
        "split",
        "pic.png",
        "--rows",
        "2",
        "--columns",
        "2",
        "--output-dir",
        "tiles",
        "--json",
    ]);
    result.ok();
    // The files are absolute paths in the folder; shown relative to it, with forward slashes
    let files: Vec<String> = result.json()["files"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|f| {
                    let full = f.as_str().unwrap_or_default();
                    full.strip_prefix(&cli.dir().to_string_lossy().into_owned())
                        .unwrap_or(full)
                        .trim_start_matches(['/', '\\'])
                        .replace('\\', "/")
                })
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        files,
        [
            "tiles/pic1.png",
            "tiles/pic2.png",
            "tiles/pic3.png",
            "tiles/pic4.png"
        ],
        "{}",
        result.describe()
    );
    assert_eq!(magic(&cli, "tiles/pic4.png", 2), [0x89, 0x50]);
    // Without --output-dir the tiles land beside the image
    cli.run(&["image", "split", "pic.png"]).exits(EXIT_OK);
    assert!(!cli.read("pic1.png").is_empty());
}

/// Covers: [F-T-13][F-T-15][F-T-16][F-CLI]
/// Ported: $TS apps/cli/test/image.test.ts:58
/// "watermark with an image, compare (similarity, exit code, diff) and icon"
#[test]
fn watermark_with_an_image_compare_and_icon() {
    // Expectations: the watermark file exists, identical images exit 0, different ones exit 1 with a diff picture,
    // icons list their sizes
    let cli = Cli::new();
    // A black base, a white logo and a red picture to differ from the base
    cli.write("base.png", png(40, 40, 0, 0, 0));
    cli.write("logo.png", png(10, 10, 255, 255, 255));
    cli.write("other.png", png(40, 40, 250, 0, 0));
    cli.run(&[
        "image",
        "watermark",
        "base.png",
        "-o",
        "w.png",
        "--image",
        "logo.png",
        "--position",
        "top-left",
        "--opacity",
        "100",
    ])
    .exits(EXIT_OK);
    assert_eq!(magic(&cli, "w.png", 2), [0x89, 0x50]);
    // Only the nine named positions exist
    cli.run(&[
        "image",
        "watermark",
        "base.png",
        "-o",
        "w.png",
        "--position",
        "nowhere",
    ])
    .usage_error("image");
    // The same picture is 100 % similar: exit 0 and the percentage
    cli.run(&["image", "compare", "base.png", "base.png"])
        .exits(EXIT_OK)
        .stdout_is("Similarity: 100%\n");
    // A different picture exits 1, reports the numbers and writes the difference picture
    let different = cli.run(&[
        "image",
        "compare",
        "base.png",
        "other.png",
        "--diff",
        "d.png",
        "--json",
    ]);
    different.exits(EXIT_FAILED);
    let json = different.json();
    assert_eq!(number(&json["similarity"]), Some(0.0), "{}", different.describe());
    assert_eq!(
        number(&json["totalPixels"]),
        Some(1600.0),
        "{}",
        different.describe()
    );
    assert_eq!(magic(&cli, "d.png", 2), [0x89, 0x50]);
    // Compare needs two pictures
    cli.run(&["image", "compare", "base.png"]).usage_error("image");
    // The icon holds the sizes asked for: ICONDIR with type 1 and two images
    cli.run(&[
        "image", "icon", "base.png", "-o", "i.ico", "--sizes", "16,32", "--bits", "32",
    ])
    .exits(EXIT_OK);
    assert_eq!(magic(&cli, "i.ico", 6), [0, 0, 1, 0, 2, 0]);
    // A size the icon converter does not have is a usage error
    cli.run(&["image", "icon", "base.png", "-o", "i.ico", "--sizes", "17"])
        .usage_error("image");
}

/// Covers: [F-T-11][F-CLI]
/// Ported: $TS apps/cli/test/image.test.ts:83
/// "a missing input exits 3, an unreadable picture exits 1, an unknown tool or no arguments exits 2"
#[test]
fn a_missing_input_exits_3_an_unreadable_picture_exits_1_and_an_unknown_tool_exits_2() {
    // Scenario: error exits
    let cli = Cli::new();
    cli.write("text.png", "not a picture");
    // A missing input
    cli.run(&["image", "resize", "missing.png", "-o", "x.png"])
        .exits(EXIT_NOT_FOUND);
    // A file that is not a picture names its position
    cli.run(&["image", "resize", "text.png", "-o", "x.png"])
        .exits(EXIT_FAILED)
        .stderr_has("Unable to load image 1");
    // An unknown tool and no arguments are usage errors of `image`
    cli.run(&["image", "rotate", "text.png"]).usage_error("image");
    cli.run(&["image"]).usage_error("image");
}
