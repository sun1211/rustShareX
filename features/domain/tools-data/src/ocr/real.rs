//! The OCR host's edge over the platform traits: engine, files, HTTP packs, clipboard, sound, launcher and dialogs.
//! The OCR rules (`OcrService`, `OcrPackService`) come from `sx_tools_data::ocr`; this only adapts the IO.
//!
//! Original: `OCRHelper`, `TaskHelpers.OCRImage`. Ported from: `$TS apps/desktop/src/main/adapters/tesseract-ocr.ts`.

use super::io::OcrIo;
use serde_json::Value;
use std::cell::OnceCell;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use sx_contracts::cancel::Cancel;
use sx_contracts::image::{EncodedImage, ImageFormat};
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_platform::ocr::{OcrEngine as PlatformEngine, OcrLanguage};
use sx_platform::sound::{Sound, SoundPlayer};
use sx_tools_data::hash::{HashType, digest_bytes};
use sx_tools_data::ocr::{
    EngineOptions, OCR_LANGUAGE_PACKS, OcrClipboard, OcrEngine, OcrLanguageChoice, OcrLanguagePack,
    OcrOptions, OcrOptionsStore, OcrOverrides, OcrPackService, OcrPackState, OcrPackStatus, OcrPacks,
    OcrRunResult, OcrService, OcrSound, PackDownload, PackFs, PackHasher, PackHttp, ServiceLink,
    TextFileWriter,
};

/// Where a region comes from (the overlay in the app; nothing in a headless build).
pub trait RegionPng: Send + Sync {
    /// The selected region as PNG; `None` when cancelled or unavailable.
    fn region_png(&self) -> Option<Vec<u8>>;
}

/// A source that never selects anything.
pub struct NoRegion;

impl RegionPng for NoRegion {
    fn region_png(&self) -> Option<Vec<u8>> {
        None
    }
}

/// The URL of the OCR help page (Original: the OCR page of the ShareX documentation).
pub const OCR_HELP_URL: &str = "https://getsharex.com/docs/ocr";

/// A token that is never set: recognition has no cancel button.
struct NeverCancel;

impl Cancel for NeverCancel {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Locks, treating poison as still usable.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The code `listed` spells for a language tag of the pack catalogue (`en`, `zh-CN`), `None` when the engine does not
/// list the language. The same order as the catalogue's own match: an exact tag, the Chinese script, the base language
/// (`en` finds `en-US`).
fn listed_code<'a>(listed: &'a [OcrLanguage], tag: &str) -> Option<&'a str> {
    let tag = tag.replacen('_', "-", 1).to_lowercase();
    // The code of a listed language, lower case
    let lower = |l: &OcrLanguage| l.code.replacen('_', "-", 1).to_lowercase();
    // 1. An exact tag needs no further matching
    if let Some(exact) = listed.iter().find(|l| lower(l) == tag) {
        return Some(&exact.code);
    }
    let base = tag.split('-').next().unwrap_or("");
    // 2. Chinese: the script or region picks the traditional or the simplified code, as the pack catalogue does
    if base == "zh" {
        let traditional = ["zh-hant", "zh-tw", "zh-hk", "zh-mo"]
            .iter()
            .any(|prefix| tag.starts_with(prefix));
        // The script the engine writes in its codes (`zh-Hant`, `zh-Hans`)
        let script = if traditional { "zh-hant" } else { "zh-hans" };
        return listed
            .iter()
            .find(|l| lower(l).starts_with(script))
            .map(|l| l.code.as_str());
    }
    // 3. The base language: the first listed code with the same primary subtag
    listed
        .iter()
        .find(|l| lower(l).split('-').next() == Some(base))
        .map(|l| l.code.as_str())
}

/// The languages the platform engine lists (ADR 0014: those need no pack), asked on first use because only a
/// recognition needs them.
struct EngineLanguages<'a> {
    engine: &'a dyn PlatformEngine,
    listed: OnceCell<Vec<OcrLanguage>>,
}

impl<'a> EngineLanguages<'a> {
    fn new(engine: &'a dyn PlatformEngine) -> Self {
        Self {
            engine,
            listed: OnceCell::new(),
        }
    }

    /// The engine's own code for a catalogue tag; `None` when it does not list the language.
    fn code_for(&self, tag: &str) -> Option<String> {
        // An engine that cannot list (no native engine on this OS yet) lists nothing
        let listed = self
            .listed
            .get_or_init(|| self.engine.languages().unwrap_or_default());
        listed_code(listed, tag).map(str::to_owned)
    }
}

/// The recognition engine of the platform behind the library's engine trait.
struct EngineAdapter<'a> {
    engine: &'a dyn PlatformEngine,
    /// Where the downloaded packs are.
    folder: &'a str,
    languages: &'a EngineLanguages<'a>,
}

impl OcrEngine for EngineAdapter<'_> {
    fn recognize(&self, png: &[u8], options: &EngineOptions) -> Result<String, String> {
        let image = EncodedImage {
            bytes: Arc::from(png),
            format: ImageFormat::Png,
        };
        // The service names the language by its Tesseract code (`eng`); an engine that lists the language reads it
        // under its own code (`en-US`), any other language keeps the Tesseract code
        let language = OCR_LANGUAGE_PACKS
            .iter()
            .find(|pack| pack.tesseract == options.language)
            .and_then(|pack| self.languages.code_for(pack.tag))
            .unwrap_or_else(|| options.language.clone());
        let asked = sx_platform::ocr::OcrOptions {
            language,
            scale_factor: Some(options.scale_factor),
            single_line: options.single_line,
            data_folder: Some(self.folder.into()),
        };
        // The platform's failure is the window's message
        self.engine
            .recognize(&image, &asked, &NeverCancel)
            .map(|r| r.text)
            .map_err(|e| e.to_string())
    }
}

/// The pack service for a recognition: a language the platform engine lists needs no pack (ADR 0014), every other
/// language keeps its download-once pack.
struct NativeFirstPacks<'a> {
    packs: &'a OcrPackService<'a>,
    languages: &'a EngineLanguages<'a>,
    folder: &'a str,
}

impl OcrPacks for NativeFirstPacks<'_> {
    fn installed(&self, pack: &OcrLanguagePack) -> bool {
        self.packs.installed(pack)
    }

    fn ensure(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus {
        // The engine reads this language itself: nothing to download
        if self.languages.code_for(pack.tag).is_some() {
            return OcrPackStatus::Ready {
                folder: self.folder.to_owned(),
            };
        }
        // Otherwise the pack is downloaded on first use
        self.packs.ensure(pack, on_progress)
    }
}

/// The pack files on the platform's file system.
struct FsAdapter<'a>(&'a dyn FileSystem);

impl PackFs for FsAdapter<'_> {
    fn size_of(&self, path: &str) -> Option<u64> {
        self.0.stat(Path::new(path)).ok().map(|s| s.size)
    }

    fn write(&self, path: &str, data: &[u8]) {
        // A failed write leaves the `.part` file missing, which the rename step then reports as not installed
        let _ = self.0.write_atomic(Path::new(path), data, false);
    }

    fn rename(&self, from: &str, to: &str) {
        let _ = self.0.rename(Path::new(from), Path::new(to));
    }

    fn remove(&self, path: &str) {
        let _ = self.0.delete(Path::new(path));
    }
}

/// Pack downloads over the platform's HTTP client.
struct HttpAdapter<'a>(&'a dyn HttpClient);

impl PackHttp for HttpAdapter<'_> {
    fn download(&self, url: &str, on_progress: &mut dyn FnMut(u64, u64)) -> Result<PackDownload, String> {
        let request = HttpRequest {
            method: "GET".to_owned(),
            url: url.to_owned(),
            headers: Vec::new(),
            body: Vec::new().into(),
            timeout_ms: None,
            follow_redirects: true,
        };
        // The platform reports progress through a shared callback; keep the latest and forward it after the call
        let seen: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());
        let record = |received: u64, total: Option<u64>| {
            lock(&seen).push((received, total.unwrap_or(0)));
        };
        let options = HttpOptions {
            on_download_progress: Some(&record),
            ..HttpOptions::default()
        };
        let response = self.0.request(&request, &options).map_err(|e| e.to_string())?;
        // Progress reaches the window after the body arrived, in order
        for (received, total) in lock(&seen).iter() {
            on_progress(*received, *total);
        }
        Ok(PackDownload {
            status: response.status,
            body: response.body,
        })
    }
}

/// SHA-256 of the library's digests as lower-case hex.
struct HashAdapter;

impl PackHasher for HashAdapter {
    fn sha256_hex(&self, data: &[u8]) -> String {
        digest_bytes(HashType::Sha256, data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

/// The clipboard behind the library's trait.
struct ClipAdapter<'a>(&'a dyn Clipboard);

impl OcrClipboard for ClipAdapter<'_> {
    fn write_text(&self, text: &str) {
        let _ = self.0.write_text(text);
    }

    fn clear(&self) {
        let _ = self.0.clear();
    }
}

/// Writes text files on the platform's file system.
struct TextAdapter<'a>(&'a dyn FileSystem);

impl TextFileWriter for TextAdapter<'_> {
    fn write_text(&self, path: &str, text: &str) {
        // The text beside the picture is a courtesy: a failed write is not a failed recognition
        let _ = self.0.write_atomic(Path::new(path), text.as_bytes(), false);
    }
}

/// The "task completed" sound.
struct SoundAdapter<'a>(&'a dyn SoundPlayer);

impl OcrSound for SoundAdapter<'_> {
    fn play(&self) {
        let _ = self.0.play(&Sound::Builtin("taskCompleted".to_owned()));
    }
}

/// The saved options, kept in memory and seeded from the task that starts the job.
struct MemoryOptions(Mutex<OcrOptions>);

impl OcrOptionsStore for MemoryOptions {
    fn get(&self) -> OcrOptions {
        lock(&self.0).clone()
    }

    fn set(&self, options: OcrOptions) {
        *lock(&self.0) = options;
    }
}

/// Reads the OCR options of a task settings tree (`captureSettings.ocrOptions`) over `base`.
pub fn options_from_task_settings(settings: &Value, base: &OcrOptions) -> OcrOptions {
    let mut options = base.clone();
    // A task without OCR options keeps what is saved
    let Some(saved) = settings.pointer("/captureSettings/ocrOptions") else {
        return options;
    };
    // Each key overrides one field; a missing or mistyped key keeps the default
    if let Some(v) = saved.get("language").and_then(Value::as_str) {
        options.language = v.to_owned();
    }
    // A number replaces the default scale factor
    if let Some(v) = saved.get("scaleFactor").and_then(Value::as_f64) {
        options.scale_factor = v;
    }
    // Each boolean option is read by its saved key
    for (key, field) in [
        ("singleLine", &mut options.single_line),
        ("silent", &mut options.silent),
        ("autoCopy", &mut options.auto_copy),
        (
            "closeWindowAfterOpeningServiceLink",
            &mut options.close_window_after_opening_service_link,
        ),
    ] {
        // A boolean replaces the field
        if let Some(v) = saved.get(key).and_then(Value::as_bool) {
            *field = v;
        }
    }
    // A valid index selects the service link
    if let Some(v) = saved.get("selectedServiceLink").and_then(Value::as_u64) {
        options.selected_service_link = usize::try_from(v).unwrap_or(0);
    }
    // Links without a name and URL are dropped; an empty list falls back to the defaults in the service
    if let Some(list) = saved.get("serviceLinks").and_then(Value::as_array) {
        options.service_links = list
            .iter()
            .filter_map(|l| {
                Some(ServiceLink {
                    name: l.get("name")?.as_str()?.to_owned(),
                    url: l.get("url")?.as_str()?.to_owned(),
                })
            })
            .collect();
    }
    options
}

/// The OCR edge over the platform.
pub struct PlatformOcrIo {
    engine: Arc<dyn PlatformEngine>,
    fs: Arc<dyn FileSystem>,
    http: Arc<dyn HttpClient>,
    clipboard: Arc<dyn Clipboard>,
    sound: Arc<dyn SoundPlayer>,
    launcher: Arc<dyn Launcher>,
    dialogs: Arc<dyn Dialogs>,
    region: Arc<dyn RegionPng>,
    options: Arc<dyn OcrOptionsStore + Send + Sync>,
    tessdata: String,
    on_message: Box<dyn Fn(&str) + Send + Sync>,
}

impl PlatformOcrIo {
    /// The edge over `platform`; packs live in `tessdata`, regions come from `region`, and `on_message` shows what
    /// silent mode cannot show in a window.
    pub fn new(
        platform: &Platform,
        tessdata: &str,
        region: Arc<dyn RegionPng>,
        on_message: Box<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        Self {
            engine: Arc::clone(&platform.ocr),
            fs: Arc::clone(&platform.fs),
            http: Arc::clone(&platform.http),
            clipboard: Arc::clone(&platform.clipboard),
            sound: Arc::clone(&platform.sound),
            launcher: Arc::clone(&platform.launcher),
            dialogs: Arc::clone(&platform.dialogs),
            region,
            options: Arc::new(MemoryOptions(Mutex::new(OcrOptions::default()))),
            tessdata: tessdata.to_owned(),
            on_message,
        }
    }

    /// The same edge keeping its options in `store` (the app's settings document) instead of in memory.
    #[must_use]
    pub fn with_options(mut self, store: Arc<dyn OcrOptionsStore + Send + Sync>) -> Self {
        self.options = store;
        self
    }

    /// Runs `f` with an `OcrService` over this edge's adapters.
    fn with_service<R>(&self, f: impl FnOnce(&OcrService<'_>) -> R) -> R {
        // Every port of the services is an adapter over this edge's handles
        let (fs, http, hasher) = (
            FsAdapter(self.fs.as_ref()),
            HttpAdapter(self.http.as_ref()),
            HashAdapter,
        );
        let packs = OcrPackService::new(&self.tessdata, &fs, &http, &hasher);
        // The engine's own languages decide which languages need a pack and under which code it reads them
        let languages = EngineLanguages::new(self.engine.as_ref());
        let native_first = NativeFirstPacks {
            packs: &packs,
            languages: &languages,
            folder: &self.tessdata,
        };
        let engine = EngineAdapter {
            engine: self.engine.as_ref(),
            folder: &self.tessdata,
            languages: &languages,
        };
        let clipboard = ClipAdapter(self.clipboard.as_ref());
        let files = TextAdapter(self.fs.as_ref());
        let sound = SoundAdapter(self.sound.as_ref());
        let service = OcrService::new(
            &engine,
            &native_first,
            self.options.as_ref(),
            &clipboard,
            &files,
            &sound,
        );
        f(&service)
    }

    /// Runs `f` with the pack service.
    fn with_packs<R>(&self, f: impl FnOnce(&OcrPackService<'_>) -> R) -> R {
        let (fs, http, hasher) = (
            FsAdapter(self.fs.as_ref()),
            HttpAdapter(self.http.as_ref()),
            HashAdapter,
        );
        f(&OcrPackService::new(&self.tessdata, &fs, &http, &hasher))
    }
}

impl OcrIo for PlatformOcrIo {
    fn options(&self) -> OcrOptions {
        self.with_service(|s| s.options())
    }

    fn set_options(&self, options: OcrOptions) {
        self.with_service(|s| s.set_options(options));
    }

    fn languages(&self) -> Vec<OcrLanguageChoice> {
        self.with_service(|s| s.languages())
    }

    fn recognize(
        &self,
        png: &[u8],
        overrides: &OcrOverrides,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> OcrRunResult {
        self.with_service(|s| s.recognize(png, overrides, on_progress))
    }

    fn run_silent(&self, png: &[u8], file_path: Option<&str>) -> OcrRunResult {
        self.with_service(|s| s.run_silent(png, file_path))
    }

    fn service_url(&self, index: usize, text: &str) -> Option<String> {
        self.with_service(|s| s.service_url(index, text))
    }

    fn region_png(&self) -> Option<Vec<u8>> {
        self.region.region_png()
    }

    fn pick_image(&self) -> Option<String> {
        let options = FileDialogOptions {
            title: "Select image".to_owned(),
            directory: None,
            extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"]
                .map(str::to_owned)
                .to_vec(),
            file_name: None,
        };
        // A failed or cancelled dialog is a cancel
        let picked = self.dialogs.open_files(&options).ok()?;
        picked.first().map(|p| p.to_string_lossy().into_owned())
    }

    fn read_file(&self, path: &str) -> Option<Vec<u8>> {
        self.fs.read(Path::new(path)).ok()
    }

    fn write_text(&self, path: &str, text: &str) {
        TextAdapter(self.fs.as_ref()).write_text(path, text);
    }

    fn to_png(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        // A file that does not decode is no picture
        let image = sx_codecs::decode_image(bytes, true).ok()?;
        sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
            .ok()
            .and_then(|r| r.bytes)
    }

    fn open_url(&self, url: &str) {
        let _ = self.launcher.open_url(url);
    }

    fn message(&self, text: &str) {
        (self.on_message)(text);
    }

    fn copy(&self, text: &str) {
        let _ = self.clipboard.write_text(text);
    }

    fn packs(&self) -> Vec<OcrPackState> {
        self.with_packs(|p| p.list())
    }

    fn ensure_pack(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus {
        self.with_packs(|p| p.ensure(pack, on_progress))
    }

    fn remove_pack(&self, pack: &OcrLanguagePack) {
        self.with_packs(|p| p.remove(pack));
    }

    fn open_help(&self) {
        let _ = self.launcher.open_url(OCR_HELP_URL);
    }

    fn apply_task_settings(&self, task_settings: &Value) {
        let base = self.options.get();
        // The task's options are used for this run; they are not the user's saved choice
        self.options
            .seed(options_from_task_settings(task_settings, &base));
    }
}
