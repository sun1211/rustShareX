//! D5: the native macOS `Platform` has a real OCR engine (Apple Vision, `accurate` level, no packs).
//!
//! Spec (cited per test): `docs/adr/0014-ocr-engines-per-os.md`, `docs/reseach/spikes-rust/RS6-ocr-ml.md`, the RS6 spike
//! (`git show c3201780^:spikes/rs6-ocr-ml/...`), the `OcrEngine` trait in `crates/platform/src/ocr.rs` and the `$TS`
//! OCR contract (`git show 6f1119d1:apps/desktop/test/tesseract-ocr.test.ts`).
//! Needs a macOS desktop session. Run: `cargo test -p sx-platform --features native-tests --test native_macos_ocr`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::{Arc, OnceLock};
use sx_contracts::cancel::CancelToken;
use sx_contracts::image::{EncodedImage, ImageFormat};
use sx_platform::bundle::Platform;
use sx_platform::contract;
use sx_platform::error::PlatformError;
use sx_platform::native::platform::{NativeConfig, platform};
use sx_platform::ocr::{OcrEngine, OcrOptions};

/// The picture of the `$TS` OCR test and of RS6 (`ts-ocr-hello`); its ground truth is in `HELLO_TEXT`.
const HELLO_PNG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/ocr/ocr-hello.png");

/// RS6 `fixtures/truth.json`, key `ts-ocr-hello`: `"text": "Hello ShareX\nOCR test 123"` (Vision accurate: 100.0 %).
/// The `$TS` Tesseract adapter test shows the same shape: lines joined by `\n`, no trailing newline.
const HELLO_TEXT: &str = "Hello ShareX\nOCR test 123";

/// The bundle is built once: only one global hotkey manager can exist in a process.
static PLATFORM: OnceLock<Platform> = OnceLock::new();

/// The OCR engine of the native macOS platform bundle.
fn ocr() -> &'static dyn OcrEngine {
    // The immutable bundle is cached (one hotkey manager per process, so it cannot be rebuilt per test)
    let bundle = PLATFORM.get_or_init(|| {
        platform(&NativeConfig {
            user_name: "tester".to_owned(),
            secure_service: "ShareX-native-ocr-test".to_owned(),
            instance_id: "native-ocr-test".to_owned(),
            history_db: None,
            guard: None,
        })
        .expect("the macOS platform builds")
    });
    bundle.ocr.as_ref()
}

/// A PNG file as an encoded picture.
fn png(bytes: Vec<u8>) -> EncodedImage {
    EncodedImage {
        bytes: Arc::from(bytes),
        format: ImageFormat::Png,
    }
}

/// The fixture picture.
fn hello() -> EncodedImage {
    png(std::fs::read(Path::new(HELLO_PNG)).unwrap())
}

/// The code the engine lists for a language whose primary BCP-47 subtag is `primary` (`en` for `en-US`).
fn code_of(primary: &str) -> Option<String> {
    // `OcrLanguage::code` is a BCP-47 code (crates/platform/src/ocr.rs:11); the primary subtag is before the `-`
    ocr()
        .languages()
        .unwrap()
        .into_iter()
        .map(|l| l.code)
        .find(|code| {
            code.split('-')
                .next()
                .is_some_and(|p| p.eq_ignore_ascii_case(primary))
        })
}

/// Options that read `language` and nothing else.
fn read_as(language: &str) -> OcrOptions {
    OcrOptions {
        language: language.to_owned(),
        ..OcrOptions::default()
    }
}

/// English, as the engine names it.
fn english() -> String {
    code_of("en").expect("the engine lists English")
}

/// Covers: [D5][F-OCR-CONTRACT] ADR 0014 Decision (docs/adr/0014-ocr-engines-per-os.md:17): "macOS Apple Vision
/// `accurate` (... no packs)"; the native macOS platform does not answer `Unsupported` for OCR any more.
#[test]
fn native_ocr_does_not_answer_unsupported() {
    // The languages are a list, not the `Unsupported` answer of the placeholder backend
    let languages = ocr().languages();
    assert!(
        !matches!(languages, Err(PlatformError::Unsupported(_))),
        "the native macOS platform still answers Unsupported for OCR languages: {languages:?}"
    );
    // Reading a picture is a result, not the `Unsupported` answer either
    let read = ocr().recognize(&hello(), &read_as("en-US"), &CancelToken::default());
    assert!(
        !matches!(read, Err(PlatformError::Unsupported(_))),
        "the native macOS platform still answers Unsupported for OCR recognition: {read:?}"
    );
}

/// Covers: [D5][F-OCR-CONTRACT] D5 (docs/plan/v3/06-parity-map-and-next-steps.md:610): "contract suites pass
/// natively"; the generic suite of `contract::ocr_engine` (languages unique and non-empty, the wanted language is
/// offered, confidence within 0..=1, an unknown language is `Invalid`, a cancelled run is `Cancelled`).
#[test]
fn native_ocr_passes_the_contract_suite() {
    // The suite takes the picture and one language from the engine's own list
    contract::ocr_engine(ocr(), &hello(), &english());
}

/// Covers: [D5] RS6 (docs/reseach/spikes-rust/RS6-ocr-ml.md:23): "Vision supports 33 languages (en, fr, it, de, es, pt,
/// zh-Hans/Hant, yue, ko, ja, ru, uk, th, vi, ar, ...hi, mr)"; RS6:15 "all scripts incl. ar, th, hi, zh, ja, ko".
#[test]
fn lists_the_languages_vision_reads() {
    // Every language of the RS6 fixtures (en fr ru ja ko zh ar th hi) plus de, a Latin script from the list
    for primary in ["en", "fr", "de", "ru", "ja", "ko", "zh", "ar", "th", "hi"] {
        // The primary subtag must be among the engine's codes
        assert!(code_of(primary).is_some(), "{primary} is not listed");
    }
}

/// Covers: [D5] RS6 truth.json `ts-ocr-hello` = "Hello ShareX\nOCR test 123" (Vision accurate 100.0 %); ADR 0014:23
/// "Vision \"fast\" level is never used" (RS6 ocrbench.log: `ts-ocr-hello` fast 95.2 % reads `Hello Sharex`, so an exact
/// match also rejects the `fast` level).
#[test]
fn reads_the_fixture_picture_exactly() {
    // The exact text of the picture, lines top to bottom joined by "\n"
    let result = ocr()
        .recognize(&hello(), &read_as(&english()), &CancelToken::default())
        .unwrap();
    assert_eq!(result.text, HELLO_TEXT);
    // A confidence is optional; when reported it is a probability
    if let Some(confidence) = result.confidence {
        assert!((0.0..=1.0).contains(&confidence), "{confidence}");
    }
}

/// Covers: [D5] ADR 0014:23 "Vision \"fast\" level is never used (37 %)"; RS6:16 "Vision fast ... 0 % on low-contrast
/// English" and ocrbench.log `en-lowcontrast-18`: accurate 100.0 %, fast 0.0 %. The picture is the fixture with the
/// RS6 low-contrast colours (text 150, background 185), so only the `accurate` level reads it.
#[test]
fn reads_a_low_contrast_picture_so_the_level_is_accurate() {
    // 1. Decode the fixture (8-bit RGB, 400 x 120)
    let source = std::fs::read(Path::new(HELLO_PNG)).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(source))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(
        (frame.color_type, frame.bit_depth),
        (png::ColorType::Rgb, png::BitDepth::Eight)
    );
    pixels.truncate(frame.buffer_size());
    // 2. Map black (0) to 150 and white (255) to 185 on every channel: `150 + v * 35 / 255`, rounded
    for value in &mut pixels {
        *value = u8::try_from(150 + (u32::from(*value) * 35 + 127) / 255).unwrap();
    }
    // 3. Encode it again as a PNG
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    // 4. The same two lines come back exactly
    let result = ocr()
        .recognize(&png(bytes), &read_as(&english()), &CancelToken::default())
        .unwrap();
    assert_eq!(result.text, HELLO_TEXT);
}

/// Covers: [D5][FS-15-01] a picture without text gives empty text, not an error: the result text is "possibly empty"
/// (libs/tools-data/src/ocr.rs:650), "no text clears the clipboard" (`$TS packages/core/src/services/ocr-service.ts:80`)
/// and the RS6 Vision code returns `Ok("")` when there are no observations (spike `vision::recognize`).
#[test]
fn a_blank_picture_gives_empty_text_not_an_error() {
    // 1. A white 200 x 80 RGB picture
    let (width, height) = (200u32, 80u32);
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&vec![255; usize::try_from(width * height * 3).unwrap()])
        .unwrap();
    // 2. Reading it succeeds and finds nothing
    let result = ocr()
        .recognize(&png(bytes), &read_as(&english()), &CancelToken::default())
        .unwrap();
    assert_eq!(result.text, "");
}

/// Covers: [D5] failure path: `$TS tesseract-ocr.test.ts` "an unreadable picture is an error" (`The image could not be
/// read.`); the platform trait names no variant for it, so any error except `Unsupported` is accepted, never a result.
#[test]
fn an_unreadable_picture_is_an_error() {
    // Bytes that are no PNG at all
    let result = ocr().recognize(
        &png(b"this is not a picture".to_vec()),
        &read_as(&english()),
        &CancelToken::default(),
    );
    // It must fail, and with the engine's own error rather than the placeholder's
    assert!(
        matches!(&result, Err(e) if !matches!(e, PlatformError::Unsupported(_))),
        "{result:?}"
    );
}

/// Covers: [D5][F-OCR-CONTRACT] `OcrEngine::recognize` (crates/platform/src/ocr.rs:41): "an unknown language is
/// `Invalid`", asserted on a real picture.
#[test]
fn an_unknown_language_is_invalid() {
    // A language no engine lists is the caller's mistake, not a blank result and not `Unsupported`
    let unknown = ocr().recognize(&hello(), &read_as("xx-nolang"), &CancelToken::default());
    assert!(matches!(unknown, Err(PlatformError::Invalid(_))), "{unknown:?}");
}
