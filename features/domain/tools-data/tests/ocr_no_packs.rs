//! D5: the OCR run downloads a language pack only for a language the platform engine lacks.
//!
//! Spec: `docs/adr/0014-ocr-engines-per-os.md` (macOS Apple Vision needs no packs; "Packs are downloaded only for
//! Tesseract languages"; "every language the native engine lacks (he, fa, hu) use Tesseract with the X8 pack
//! manifest"), the `OcrEngine` trait of `crates/platform/src/ocr.rs` ("Languages the engine has data for"; "Language
//! code from `OcrEngine::languages`") and `$TS packages/core/src/services/ocr-service.ts` ("1. The pack (downloaded on
//! first use)").
//!
//! The unit under test is the real edge `PlatformOcrIo` with the real `OcrService` and `OcrPackService`; only the
//! boundaries are fakes: the platform's OCR engine (`FakeOcr`), its file system and its HTTP client (the pack download).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_feature_tools_data::ocr::io::OcrIo;
use sx_feature_tools_data::ocr::real::{NoRegion, PlatformOcrIo};
use sx_kernel::testing::fake_platform;
use sx_platform::error::PlatformResult;
use sx_platform::fake::FakeOcr;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_tools_data::ocr::{OcrOverrides, OcrRunResult};

/// The picture of the `$TS` OCR test and of RS6 (`ts-ocr-hello`).
const HELLO_PNG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ocr/ocr-hello.png");

/// RS6 `fixtures/truth.json`, key `ts-ocr-hello`.
const HELLO_TEXT: &str = "Hello ShareX\nOCR test 123";

/// Where a pack comes from (`$TS ocr-service.test.ts`: `ocrPackUrl(eng)`, the same base for every pack).
const PACK_BASE: &str = "https://github.com/tesseract-ocr/tessdata_fast/raw/main/";

/// The pack download boundary: records every URL asked for and answers `404`.
#[derive(Default)]
struct RecordingHttp {
    urls: Mutex<Vec<String>>,
}

impl RecordingHttp {
    /// The URLs requested so far, in order.
    fn urls(&self) -> Vec<String> {
        self.urls.lock().unwrap().clone()
    }
}

impl HttpClient for RecordingHttp {
    fn request(&self, request: &HttpRequest, _: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // Record the URL, then refuse: no test here installs a pack
        self.urls.lock().unwrap().push(request.url.clone());
        Ok(HttpResponse {
            status: 404,
            headers: Vec::new(),
            body: Vec::new(),
            url: request.url.clone(),
        })
    }
}

/// The OCR edge over a platform whose engine reads `listed` and answers `HELLO_TEXT` for the fixture picture; the
/// returned client holds the pack downloads. No pack is on the (empty, in-memory) disk.
fn edge(listed: &[(&str, &str)], png: &[u8]) -> (PlatformOcrIo, Arc<RecordingHttp>) {
    // The engine of the platform reads the fixture picture only in the languages it lists
    let engine = FakeOcr::new(listed, "");
    engine.script(png, HELLO_TEXT);
    // Everything else of the platform is the shared fake bundle
    let mut bundle = fake_platform();
    bundle.ocr = Arc::new(engine);
    let http = Arc::new(RecordingHttp::default());
    bundle.http = http.clone();
    (
        PlatformOcrIo::new(&bundle, "/test/tessdata", Arc::new(NoRegion), Box::new(|_| {})),
        http,
    )
}

/// The overrides that read `language`.
fn in_language(language: &str) -> OcrOverrides {
    OcrOverrides {
        language: Some(language.to_owned()),
        ..OcrOverrides::default()
    }
}

/// Covers: [D5][F-T-01][FS-15-01] ADR 0014:17 "macOS Apple Vision `accurate` (... no packs)" and :24 "Packs are
/// downloaded only for Tesseract languages": a language the platform engine lists is read at once; the pack
/// downloader is never called and the engine's text is the result.
#[test]
fn a_language_the_engine_lists_downloads_no_pack() {
    // The engine lists English under its BCP-47 code, as the OS engines do
    let png = std::fs::read(HELLO_PNG).unwrap();
    let (io, http) = edge(&[("en", "English")], &png);
    // Recognise the fixture picture in English
    let result = io.recognize(&png, &in_language("en"), &mut |_, _| {});
    // No pack was asked for: not `eng.traineddata`, nothing at all
    assert_eq!(
        http.urls(),
        Vec::<String>::new(),
        "the pack downloader was called"
    );
    // The engine's text comes back unchanged
    assert_eq!(result, OcrRunResult::Text(HELLO_TEXT.to_owned()));
}

/// Covers: [D5][F-T-01][FS-15-01] ADR 0014:18-19 "every language the native engine lacks (he, fa, hu) use Tesseract
/// with the X8 pack manifest": a language the engine does not list still ensures its pack, exactly once, for the
/// requested language (Hebrew = `heb.traineddata`); a refused download is the window's message.
#[test]
fn a_language_the_engine_lacks_downloads_its_pack_once() {
    // The platform engine knows English only
    let png = std::fs::read(HELLO_PNG).unwrap();
    let (io, http) = edge(&[("en", "English")], &png);
    // Recognise in Hebrew, which Vision does not read (RS6: "not he, fa, hu")
    let result = io.recognize(&png, &in_language("he"), &mut |_, _| {});
    // One download, of the Hebrew pack, from the pack base
    assert_eq!(http.urls(), [format!("{PACK_BASE}heb.traineddata")]);
    // The 404 is reported as the pack service words it
    assert_eq!(
        result,
        OcrRunResult::Failed {
            message: "The Hebrew language pack could not be downloaded (HTTP 404).".to_owned()
        }
    );
}
