//! `sharex ocr`: the text of a picture.
//!
//! Ported from: `$TS` `apps/cli/test/ocr.test.ts` (3 cases; the third needs a real recognition engine).

use crate::support::{Cli, EXIT_FAILED, EXIT_NOT_FOUND};
use serde_json::json;
use std::path::PathBuf;

/// The fixture picture of the OCR tests: the text `Hello ShareX` over `OCR test 123`
/// (`$TS` `apps/desktop/test/fixtures/ocr-hello.png`, kept as `fixtures/ocr/ocr-hello.png`).
fn hello_png() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ocr/ocr-hello.png");
    std::fs::read(&path)
        .map_err(|e| format!("{}: {e}", path.display()))
        .expect("the OCR fixture picture")
}

/// Covers: [F-T-01][FS-15-01]
/// Ported: $TS apps/cli/test/ocr.test.ts:11
/// "needs an image, a scale from 1 to 4 and an existing file"
#[test]
fn needs_an_image_a_scale_from_1_to_4_and_an_existing_file() {
    // Scenario: usage errors and a missing file
    let cli = Cli::new();
    // Each wrong argument ends with its exit code: no image, a scale above 4, a scale that is no number
    cli.run(&["ocr"]).usage_error("ocr");
    cli.run(&["ocr", "a.png", "--scale", "9"]).usage_error("ocr");
    cli.run(&["ocr", "a.png", "--scale", "x"]).usage_error("ocr");
    // A file that does not exist is a missing input that says so
    cli.run(&["ocr", "nope.png"])
        .exits(EXIT_NOT_FOUND)
        .stderr_has("could not be found");
}

/// Covers: [F-T-01][FS-15-01]
/// Ported: $TS apps/cli/test/ocr.test.ts:23
/// "an unknown language is a failure that names it, without downloading anything"
#[test]
fn an_unknown_language_is_a_failure_that_names_it() {
    // Scenario: --lang xx
    let cli = Cli::new();
    cli.write("hello.png", hello_png());
    // `xx` is no language of the pack list: exit 1 naming it (the answer comes before any download)
    cli.run(&["ocr", "hello.png", "--lang", "xx"])
        .exits(EXIT_FAILED)
        .stderr_has("The language \"xx\" is not available");
}

/// Covers: [F-T-01][FS-15-01]
/// Ported: $TS apps/cli/test/ocr.test.ts:36
/// "reads the fixture picture as text and as JSON" (the `$TS` case runs when an English pack is available)
#[test]
fn reads_the_fixture_picture_as_text_and_as_json_with_a_real_engine() {
    // Scenario: the engine is the OS's own on macOS (no pack needed); anywhere else the English pack must be
    // pre-seeded into the personal folder, as `$TS` does, so nothing is downloaded
    let cli = Cli::new();
    cli.write("hello.png", hello_png());
    // `SHAREX_OCR_PACKS` names a folder with `eng.traineddata`
    if let Ok(packs) = std::env::var("SHAREX_OCR_PACKS") {
        let pack = PathBuf::from(packs).join("eng.traineddata");
        cli.write(
            "personal/Tessdata/eng.traineddata",
            std::fs::read(&pack).expect("eng.traineddata in SHAREX_OCR_PACKS"),
        );
    } else {
        // NOT VERIFIED off macOS: a missing engine is reported, never skipped
        let native_engine = cfg!(target_os = "macos");
        assert!(
            native_engine,
            "NOT VERIFIED: no native OCR engine here; set SHAREX_OCR_PACKS=<folder with eng.traineddata>"
        );
    }
    // The text output holds the picture's words
    let text = cli.run(&["ocr", "hello.png", "--scale", "1"]);
    text.ok();
    assert!(
        text.stdout.to_lowercase().contains("hello sharex"),
        "{}",
        text.describe()
    );
    // --json names the language
    cli.run(&["ocr", "hello.png", "--scale", "1", "--json"])
        .json_matches(&json!({ "language": "en" }));
}
