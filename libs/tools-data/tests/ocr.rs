//! OCR: language packs, the pack service, service links, the scale size and the OCR service over fake IO.
//!
//! Ported from: `$TS packages/core/test/services/ocr-service.test.ts`.

use std::cell::RefCell;
use std::collections::BTreeMap;

use sx_tools_data::ocr::{
    DEFAULT_OCR_SERVICE_LINKS, EngineOptions, OCR_LANGUAGE_PACKS, OcrClipboard, OcrEngine, OcrOptions,
    OcrOptionsStore, OcrOverrides, OcrPackService, OcrPackStatus, OcrRunResult, OcrService, OcrSound,
    PackDownload, PackFs, PackHasher, PackHttp, ServiceLink, TextFileWriter, new_service_link, ocr_pack_url,
    ocr_scaled_size, pack_for_tag, selection_after_removal, service_link_url,
};

/// The English pack.
fn eng() -> &'static sx_tools_data::ocr::OcrLanguagePack {
    // English is the first entry of the catalogue
    &OCR_LANGUAGE_PACKS[0]
}

/// Fake disk, network and hasher for the pack service.
struct PackFakes {
    /// Files by `folder/name`.
    files: RefCell<BTreeMap<String, Vec<u8>>>,
    /// Requested URLs.
    urls: RefCell<Vec<String>>,
    /// Status of the scripted download.
    status: u16,
    /// Body of the scripted download.
    body: Vec<u8>,
    /// Fail like being offline.
    fail: bool,
    /// The digest the hasher reports.
    digest: String,
}

impl PackFakes {
    /// The defaults of the `$TS` `packsSetup`: a correct 200 answer.
    fn new() -> Self {
        Self {
            files: RefCell::new(BTreeMap::new()),
            urls: RefCell::new(Vec::new()),
            status: 200,
            body: vec![0; eng().size as usize],
            fail: false,
            digest: eng().sha256.to_owned(),
        }
    }

    /// The service over these fakes.
    fn service(&self) -> OcrPackService<'_> {
        OcrPackService::new("/t", self, self, self)
    }
}

impl PackFs for PackFakes {
    fn size_of(&self, path: &str) -> Option<u64> {
        self.files.borrow().get(path).map(|b| b.len() as u64)
    }
    fn write(&self, path: &str, data: &[u8]) {
        self.files.borrow_mut().insert(path.into(), data.to_vec());
    }
    fn rename(&self, from: &str, to: &str) {
        let mut files = self.files.borrow_mut();
        // Renaming a missing file is a no-op
        if let Some(bytes) = files.remove(from) {
            files.insert(to.into(), bytes);
        }
    }
    fn remove(&self, path: &str) {
        self.files.borrow_mut().remove(path);
    }
}

impl PackHttp for PackFakes {
    fn download(&self, url: &str, on_progress: &mut dyn FnMut(u64, u64)) -> Result<PackDownload, String> {
        // Record the url and report full progress at once
        self.urls.borrow_mut().push(url.into());
        on_progress(self.body.len() as u64, self.body.len() as u64);
        // The fake can be offline
        if self.fail {
            // Offline: fail the download
            return Err("offline".into());
        }
        Ok(PackDownload {
            status: self.status,
            body: self.body.clone(),
        })
    }
}

impl PackHasher for PackFakes {
    fn sha256_hex(&self, _data: &[u8]) -> String {
        self.digest.clone()
    }
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn manifest_lookups() {
    // Ported: "the manifest covers the tags the options store: exact, base language, Chinese scripts"
    let code = |tag: &str| pack_for_tag(tag).map(|p| p.tesseract);
    assert_eq!(code("en"), Some("eng"));
    assert_eq!(code("en-US"), Some("eng"));
    assert_eq!(code("fr_CA"), Some("fra"));
    assert_eq!(
        [code("zh-CN"), code("zh-Hans"), code("zh-Hant-TW"), code("zh-HK")],
        [Some("chi_sim"), Some("chi_sim"), Some("chi_tra"), Some("chi_tra")]
    );
    assert_eq!(code("xx"), None);
    // Every pack has a 64-digit lower-case hex SHA-256 and a real size
    assert!(OCR_LANGUAGE_PACKS.iter().all(|p| {
        p.sha256.len() == 64
            && p.sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && p.size > 100_000
    }));
    assert_eq!(OCR_LANGUAGE_PACKS.len(), 27);
    assert_eq!(
        ocr_pack_url(eng()),
        "https://github.com/tesseract-ocr/tessdata_fast/raw/main/eng.traineddata"
    );
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn missing_pack_is_downloaded_verified_and_kept() {
    // Ported: "a missing pack is downloaded, verified and kept; an installed pack is not downloaded again"
    let fakes = PackFakes::new();
    let service = fakes.service();
    assert!(!service.installed(eng()));
    assert_eq!(
        service.ensure(eng(), &mut |_, _| {}),
        OcrPackStatus::Ready { folder: "/t".into() }
    );
    assert!(service.installed(eng()));
    assert_eq!(fakes.size_of("/t/eng.traineddata"), Some(eng().size));
    // A second ensure finds it on disk
    service.ensure(eng(), &mut |_, _| {});
    assert_eq!(fakes.urls.borrow().len(), 1);
    // The temporary name never survives
    assert_eq!(fakes.size_of("/t/eng.traineddata.part"), None);
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn download_failures_leave_no_file() {
    // Ported: "progress is reported; a wrong checksum, a wrong size, an HTTP error and being offline are refused"
    let ok = PackFakes::new();
    let mut seen = Vec::new();
    ok.service().ensure(eng(), &mut |received, _| seen.push(received));
    assert_eq!(seen, [eng().size]);
    let failed = |m: &str| OcrPackStatus::Failed { message: m.into() };
    let mut corrupt = PackFakes::new();
    corrupt.digest = "00".into();
    assert_eq!(
        corrupt.service().ensure(eng(), &mut |_, _| {}),
        failed("The downloaded English language pack is corrupted and was discarded.")
    );
    assert_eq!(corrupt.size_of("/t/eng.traineddata"), None);
    // A body of the wrong size is refused even with a matching digest
    let mut short = PackFakes::new();
    short.body = vec![0; 10];
    assert!(matches!(
        short.service().ensure(eng(), &mut |_, _| {}),
        OcrPackStatus::Failed { .. }
    ));
    assert_eq!(short.size_of("/t/eng.traineddata"), None);
    let mut not_found = PackFakes::new();
    not_found.status = 404;
    assert_eq!(
        not_found.service().ensure(eng(), &mut |_, _| {}),
        failed("The English language pack could not be downloaded (HTTP 404).")
    );
    let mut offline = PackFakes::new();
    offline.fail = true;
    assert_eq!(
        offline.service().ensure(eng(), &mut |_, _| {}),
        failed("The English language pack could not be downloaded. Check your internet connection.")
    );
}

/// Covers: [F-T-01] [S-NEW-09]
#[test]
fn pack_manager_lists_and_removes() {
    // Ported: "lists every pack with code, tag, name, size and installed state, and removes a pack (twice is harmless)"
    let fakes = PackFakes::new();
    let service = fakes.service();
    service.ensure(eng(), &mut |_, _| {});
    let rows = service.list();
    assert_eq!(rows.len(), OCR_LANGUAGE_PACKS.len());
    assert_eq!(
        (
            rows[0].code,
            rows[0].tag,
            rows[0].name,
            rows[0].size,
            rows[0].installed
        ),
        ("eng", "en", "English", eng().size, true)
    );
    // Every other pack is still not installed
    assert!(rows[1..].iter().all(|r| !r.installed));
    service.remove(eng());
    assert_eq!(fakes.size_of("/t/eng.traineddata"), None);
    assert!(!service.list()[0].installed);
    // A pack that is not there is already removed
    service.remove(eng());
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn service_link_urls() {
    // Ported: "the text is URL-encoded into {0}; unusable links give no URL"
    assert_eq!(
        service_link_url(DEFAULT_OCR_SERVICE_LINKS.get(1), "a b&c").as_deref(),
        Some("https://www.google.com/search?q=a%20b%26c")
    );
    let link = |url: &str| ServiceLink {
        name: "x".into(),
        url: url.into(),
    };
    assert_eq!(
        service_link_url(Some(&link("https://x.y/{0}/{0}")), "$&").as_deref(),
        Some("https://x.y/%24%26/%24%26")
    );
    assert_eq!(service_link_url(Some(&link("")), "t"), None);
    assert_eq!(service_link_url(None, "t"), None);
    // Only web addresses are opened
    assert_eq!(service_link_url(Some(&link("file:///{0}")), "t"), None);
    assert_eq!(
        service_link_url(Some(&link("HTTP://x/{0}")), "é").as_deref(),
        Some("HTTP://x/%C3%A9")
    );
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn new_link_and_selection_after_removal() {
    // Ported: "New makes the placeholder entry and removing keeps a valid selection"
    assert_eq!(
        new_service_link(),
        ServiceLink {
            name: "Name".into(),
            url: "https://example.com/search?q={0}".into()
        }
    );
    assert_eq!(
        [
            selection_after_removal(2, 2),
            selection_after_removal(0, 3),
            selection_after_removal(0, 0)
        ],
        [1, 0, 0]
    );
    let names: Vec<&str> = DEFAULT_OCR_SERVICE_LINKS
        .iter()
        .map(|l| l.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Google Translate",
            "Google Search",
            "Google Images",
            "Bing",
            "DuckDuckGo",
            "DeepL"
        ]
    );
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn scaled_size_rules() {
    // Ported: scale.ts `scaleForOcr` (the size part; resampling is the raster's job)
    // A factor of 1 or less changes nothing
    assert_eq!(ocr_scaled_size(100, 50, 1.0), (100, 50));
    assert_eq!(ocr_scaled_size(100, 50, 0.3), (100, 50));
    assert_eq!(ocr_scaled_size(100, 50, 2.0), (200, 100));
    // Rounded to whole pixels and never below one
    assert_eq!(ocr_scaled_size(3, 3, 1.5), (5, 5));
    assert_eq!(ocr_scaled_size(0, 0, 4.0), (1, 1));
}

/// Fakes of the OCR service.
struct OcrFakes {
    /// Effect log.
    calls: RefCell<Vec<String>>,
    /// Text the engine returns.
    text: String,
    /// The engine fails.
    engine_fails: bool,
    /// Saved options.
    options: RefCell<OcrOptions>,
    /// Files written.
    files: RefCell<BTreeMap<String, String>>,
}

impl OcrFakes {
    /// The defaults of the `$TS` `ocrSetup` (no saved links, so defaults are restored).
    fn new() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            text: "hello".into(),
            engine_fails: false,
            options: RefCell::new(OcrOptions {
                service_links: Vec::new(),
                ..OcrOptions::default()
            }),
            files: RefCell::new(BTreeMap::new()),
        }
    }

    /// The service over these fakes and a pack stub.
    fn service<'a>(&'a self, packs: &'a PackStub) -> OcrService<'a> {
        OcrService::new(self, packs, self, self, self, self)
    }
}

/// A pack service double: ensure succeeds or fails like the script says.
struct PackStub {
    /// Whether ensure succeeds.
    ok: bool,
}

impl sx_tools_data::ocr::OcrPacks for PackStub {
    fn installed(&self, _pack: &sx_tools_data::ocr::OcrLanguagePack) -> bool {
        false
    }
    fn ensure(
        &self,
        _pack: &sx_tools_data::ocr::OcrLanguagePack,
        _on_progress: &mut dyn FnMut(u64, u64),
    ) -> OcrPackStatus {
        // The fake pack is either ready or failed
        if self.ok {
            OcrPackStatus::Ready { folder: "/t".into() }
        } else {
            OcrPackStatus::Failed {
                message: "offline".into(),
            }
        }
    }
}

impl OcrEngine for OcrFakes {
    fn recognize(&self, _png: &[u8], options: &EngineOptions) -> Result<String, String> {
        self.calls.borrow_mut().push(format!(
            "ocr {} x{} line={}",
            options.language, options.scale_factor, options.single_line
        ));
        // The fake engine can break
        if self.engine_fails {
            // Broken engine: report the failure
            return Err("engine broke".into());
        }
        Ok(self.text.clone())
    }
}

impl OcrOptionsStore for OcrFakes {
    fn get(&self) -> OcrOptions {
        self.options.borrow().clone()
    }
    fn set(&self, options: OcrOptions) {
        *self.options.borrow_mut() = options;
    }
}

impl OcrClipboard for OcrFakes {
    fn write_text(&self, text: &str) {
        self.calls.borrow_mut().push(format!("copy {text}"));
    }
    fn clear(&self) {
        self.calls.borrow_mut().push("clear".into());
    }
}

impl TextFileWriter for OcrFakes {
    fn write_text(&self, path: &str, text: &str) {
        self.files.borrow_mut().insert(path.into(), text.into());
    }
}

impl OcrSound for OcrFakes {
    fn play(&self) {
        self.calls.borrow_mut().push("sound".into());
    }
}

/// Covers: [F-T-01] [FS-15-01] [S-TOOL-10]
#[test]
fn recognize_with_saved_options_and_clamped_scale() {
    // Ported: "recognizes with the saved options (scale 2) and overrides, clamping the scale to 1-4"
    let fakes = OcrFakes::new();
    let packs = PackStub { ok: true };
    let service = fakes.service(&packs);
    assert_eq!(
        service.recognize(&[1], &OcrOverrides::default(), &mut |_, _| {}),
        OcrRunResult::Text("hello".into())
    );
    service.recognize(
        &[1],
        &OcrOverrides {
            language: Some("fr".into()),
            scale_factor: Some(9.0),
            single_line: Some(true),
        },
        &mut |_, _| {},
    );
    service.recognize(
        &[1],
        &OcrOverrides {
            scale_factor: Some(0.2),
            ..OcrOverrides::default()
        },
        &mut |_, _| {},
    );
    assert_eq!(
        *fakes.calls.borrow(),
        [
            "ocr eng x2 line=false",
            "ocr fra x4 line=true",
            "ocr eng x1 line=false"
        ]
    );
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn failures_come_back_as_messages() {
    // Ported: "an unknown language, a failed pack download and an engine error come back as messages"
    let failed = |m: &str| OcrRunResult::Failed { message: m.into() };
    let ok = PackStub { ok: true };
    let unknown = OcrFakes::new();
    let xx = OcrOverrides {
        language: Some("xx".into()),
        ..OcrOverrides::default()
    };
    assert_eq!(
        unknown.service(&ok).recognize(&[1], &xx, &mut |_, _| {}),
        failed("The language \"xx\" is not available for text recognition.")
    );
    let offline = PackStub { ok: false };
    let fakes = OcrFakes::new();
    assert_eq!(
        fakes
            .service(&offline)
            .recognize(&[1], &OcrOverrides::default(), &mut |_, _| {}),
        failed("offline")
    );
    // The engine is never asked once the pack is missing
    assert!(fakes.calls.borrow().is_empty());
    let mut broken = OcrFakes::new();
    broken.engine_fails = true;
    assert_eq!(
        broken
            .service(&ok)
            .recognize(&[1], &OcrOverrides::default(), &mut |_, _| {}),
        failed("engine broke")
    );
}

/// Covers: [F-T-01] [FS-15-01] [S-TOOL-10]
#[test]
fn silent_mode_copies_writes_txt_and_plays_sound() {
    // Ported: "silent mode copies the text, writes <name>.txt next to the picture and plays the sound"
    let packs = PackStub { ok: true };
    let mut t = OcrFakes::new();
    t.text = "found".into();
    t.service(&packs).run_silent(&[1], Some("/p/shot.png"));
    assert_eq!(
        *t.calls.borrow(),
        ["ocr eng x2 line=false", "copy found", "sound"]
    );
    assert_eq!(
        t.files.borrow().get("/p/shot.txt").map(String::as_str),
        Some("found")
    );
    // No file path: no txt
    let mut no_file = OcrFakes::new();
    no_file.text = "x".into();
    no_file.service(&packs).run_silent(&[1], None);
    assert!(no_file.files.borrow().is_empty());
    // No text clears the clipboard and writes nothing
    let mut empty = OcrFakes::new();
    empty.text = String::new();
    empty.service(&packs).run_silent(&[1], Some("/p/a.png"));
    assert_eq!(*empty.calls.borrow(), ["ocr eng x2 line=false", "clear", "sound"]);
    assert!(empty.files.borrow().is_empty());
    // A failed run touches nothing and plays no sound
    let mut failed = OcrFakes::new();
    failed.engine_fails = true;
    let result = failed.service(&packs).run_silent(&[1], None);
    assert!(matches!(result, OcrRunResult::Failed { .. }));
    assert!(!failed.calls.borrow().contains(&"sound".to_owned()));
    // A path with a dotted folder and Windows separators still gets the txt beside it
    let mut win = OcrFakes::new();
    win.text = "w".into();
    win.service(&packs).run_silent(&[1], Some("C:\\a.b\\pic.tar.png"));
    assert!(win.files.borrow().contains_key("C:\\a.b\\pic.tar.txt"));
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn empty_links_fall_back_to_defaults() {
    // Ported: "empty service links fall back to the defaults, and a link opens with the encoded text"
    let packs = PackStub { ok: true };
    let t = OcrFakes::new();
    let service = t.service(&packs);
    assert_eq!(service.options().service_links.len(), 6);
    assert_eq!(
        service.service_url(3, "a b").as_deref(),
        Some("https://www.bing.com/search?q=a%20b")
    );
    assert_eq!(service.service_url(99, "a"), None);
    let mut edited = service.options();
    edited.service_links = vec![ServiceLink {
        name: "Mine".into(),
        url: "https://m.n/{0}".into(),
    }];
    service.set_options(edited);
    assert_eq!(service.service_url(0, "q").as_deref(), Some("https://m.n/q"));
}

/// Covers: [F-T-01] [FS-15-01]
#[test]
fn language_list_marks_installed_packs() {
    // Ported: "the language list marks which packs are installed"
    let packs = PackStub { ok: true };
    let t = OcrFakes::new();
    let list = t.service(&packs).languages();
    assert_eq!(list.len(), 27);
    assert_eq!(
        (list[0].code, list[0].name, list[0].installed),
        ("en", "English", false)
    );
}
