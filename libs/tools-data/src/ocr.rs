//! OCR: the language-pack catalogue, the pack download service, the service links and the OCR service over
//! injected IO. The recognition engine itself (Tesseract) is behind [`OcrEngine`].
//!
//! Original: `OCRHelper`, `OCROptions`, `TaskHelpers.OCRImage`.
//! Ported from: `$TS packages/core/src/features/ocr/{language-packs,scale,service-links}.ts` and
//! `packages/core/src/services/{ocr-packs-service,ocr-service}.ts`.

use crate::analyze_image::encode_component;

/// One Tesseract `tessdata_fast` model (Apache-2.0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrLanguagePack {
    /// The Tesseract code; the file is `<code>.traineddata`.
    pub tesseract: &'static str,
    /// The BCP-47 tag the options store.
    pub tag: &'static str,
    /// The display name.
    pub name: &'static str,
    /// Lower-case hex SHA-256 of the file.
    pub sha256: &'static str,
    /// The file size in bytes.
    pub size: u64,
}

/// Where the models come from; a pack's URL is this plus its file name.
pub const OCR_PACK_BASE_URL: &str = "https://github.com/tesseract-ocr/tessdata_fast/raw/main/";

/// Shorthand for one catalogue row.
const fn pack(
    tesseract: &'static str,
    tag: &'static str,
    name: &'static str,
    sha256: &'static str,
    size: u64,
) -> OcrLanguagePack {
    OcrLanguagePack {
        tesseract,
        tag,
        name,
        sha256,
        size,
    }
}

/// Every pack, English first.
pub const OCR_LANGUAGE_PACKS: [OcrLanguagePack; 27] = [
    pack(
        "eng",
        "en",
        "English",
        "7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2",
        4_113_088,
    ),
    pack(
        "ara",
        "ar",
        "Arabic",
        "e3206d3dc87fd50c24a0fb9f01838615911d25168f4e64415244b67d2bb3e729",
        1_432_056,
    ),
    pack(
        "ces",
        "cs",
        "Czech",
        "934bcaf97ef3348413263331131c9fa7f55f30db333c711929c124fb635f7e1b",
        3_795_684,
    ),
    pack(
        "dan",
        "da",
        "Danish",
        "acb1fd074487a31d1294fcdfd7d7c673467ffd8aeacb2ccd61ebcbf04eb4e2fa",
        2_580_059,
    ),
    pack(
        "nld",
        "nl",
        "Dutch",
        "ced0e5e046a84c908a6aa7accbef9a232c4a5d9a8276691b81c6ee64d02963f6",
        6_050_296,
    ),
    pack(
        "fra",
        "fr",
        "French",
        "ced037562e8c80c13122dece28dd477d399af80911a28791a66a63ac1e3445ca",
        1_130_365,
    ),
    pack(
        "deu",
        "de",
        "German",
        "19d219bbb6672c869d20a9636c6816a81eb9a71796cb93ebe0cb1530e2cdb22d",
        1_525_436,
    ),
    pack(
        "heb",
        "he",
        "Hebrew",
        "11f9e43ab227f786352a50f75c94c2e9906f1baba86d93276da19da7ce0904db",
        961_404,
    ),
    pack(
        "hin",
        "hi",
        "Hindi",
        "4c73ffc59d497c186b19d1e90f5d721d678ea6b2e277b719bee4e2af12271825",
        1_122_751,
    ),
    pack(
        "hun",
        "hu",
        "Hungarian",
        "35067e7cfe102dcdc953f9a758fdfaa6296b17a1ee6d874ee780fa306430b9fb",
        5_296_273,
    ),
    pack(
        "ind",
        "id",
        "Indonesian",
        "69786901da87ab8766c1ea7fbb10b28f2110c14da3f6c8f2735df131fba95d88",
        1_122_661,
    ),
    pack(
        "ita",
        "it",
        "Italian",
        "b8f89e1e785118dac4d51ae042c029a64edb5c3ee42ef73027a6d412748d8827",
        2_701_314,
    ),
    pack(
        "jpn",
        "ja",
        "Japanese",
        "1f5de9236d2e85f5fdf4b3c500f2d4926f8d9449f28f5394472d9e8d83b91b4d",
        2_471_260,
    ),
    pack(
        "kor",
        "ko",
        "Korean",
        "6b85e11d9bbf07863b97b3523b1b112844c43e713df8b66418a081fd1060b3b2",
        1_677_415,
    ),
    pack(
        "spa",
        "es",
        "Spanish",
        "6f2e04d02774a18f01bed44b1111f2cd7f3ba7ac9dc4373cd3f898a40ea6b464",
        2_294_433,
    ),
    pack(
        "fas",
        "fa",
        "Persian",
        "db1c0a91208aff00d3cf1ed2c1d23f76419afd5f024688b4f71adc3f2ce4a505",
        431_500,
    ),
    pack(
        "pol",
        "pl",
        "Polish",
        "c4476cdbc0e33d898d32345122b7be1cbf85ace15f920f06c7714756e1ef79b2",
        4_765_518,
    ),
    pack(
        "por",
        "pt",
        "Portuguese",
        "c4932b937207a9514b7514d518b931a99938c02a28a5a5a553f8599ed58b7deb",
        1_982_756,
    ),
    pack(
        "ron",
        "ro",
        "Romanian",
        "9adfde6b51ba4b97efd10ea37c3070fd3fc2bad7815e81f5c3c198cd96216cc9",
        2_376_323,
    ),
    pack(
        "rus",
        "ru",
        "Russian",
        "e16e5e036cce1d9ec2b00063cf8b54472625b9e14d893a169e2b0dedeb4df225",
        3_861_738,
    ),
    pack(
        "chi_sim",
        "zh-CN",
        "Chinese (Simplified)",
        "a5fcb6f0db1e1d6d8522f39db4e848f05984669172e584e8d76b6b3141e1f730",
        2_469_156,
    ),
    pack(
        "chi_tra",
        "zh-TW",
        "Chinese (Traditional)",
        "529c5b5797d64b126065cd55f2bb4c7fd7b15790798091b1ff259941a829330b",
        2_366_642,
    ),
    pack(
        "swe",
        "sv",
        "Swedish",
        "f7304988d41f833efebcc2d529df54b1903ecebbc3da1faabd19a0fddd4fe586",
        4_167_034,
    ),
    pack(
        "tha",
        "th",
        "Thai",
        "294227cc2d1292b0acb28d61d4115c88252b96d466ca90b417cf4cf0c67bf07c",
        1_072_600,
    ),
    pack(
        "tur",
        "tr",
        "Turkish",
        "7393381111e1152420fc4092cb44eef4237580d21b92bf30d7d221aad192c6b7",
        4_550_554,
    ),
    pack(
        "ukr",
        "uk",
        "Ukrainian",
        "d59e53e2bded32f4445f124b4b00240fcac7e8044c003ab822ccb94f0b3db59b",
        3_825_102,
    ),
    pack(
        "vie",
        "vi",
        "Vietnamese",
        "79df64caf7bcfb2a27df5042ecb6121e196eada34da774956995747636d5bfa1",
        531_275,
    ),
];

/// The download URL of a pack.
pub fn ocr_pack_url(pack: &OcrLanguagePack) -> String {
    format!("{OCR_PACK_BASE_URL}{}.traineddata", pack.tesseract)
}

/// The pack for a stored language tag: an exact tag, Chinese script rules (Hans / CN / SG → simplified,
/// Hant / TW / HK / MO → traditional), then the base language (en-US → en). `None` when no pack covers it.
pub fn pack_for_tag(tag: &str) -> Option<&'static OcrLanguagePack> {
    let lower = tag.replacen('_', "-", 1).to_lowercase();
    // 1. An exact tag needs no further matching
    if let Some(exact) = OCR_LANGUAGE_PACKS.iter().find(|p| p.tag.to_lowercase() == lower) {
        return Some(exact);
    }
    // 2. Chinese: the script or region picks the pack
    if lower.starts_with("zh") {
        let traditional = ["zh-hant", "zh-tw", "zh-hk", "zh-mo"]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
        // Traditional script or region picks chi_tra, otherwise simplified
        let wanted = if traditional { "chi_tra" } else { "chi_sim" };
        // The pack of that script, when the catalogue has it
        return OCR_LANGUAGE_PACKS.iter().find(|p| p.tesseract == wanted);
    }
    // 3. The base language
    let base = lower.split('-').next().unwrap_or("");
    OCR_LANGUAGE_PACKS.iter().find(|p| p.tag.to_lowercase() == base)
}

/// The size a picture is enlarged to before recognition (Original: `Max(scaleFactor, 1)`); the resampling itself is
/// the raster's. A factor of 1 or less keeps the size; otherwise whole pixels, never below 1.
pub fn ocr_scaled_size(width: u32, height: u32, factor: f64) -> (u32, u32) {
    // No enlargement requested
    if factor <= 1.0 {
        return (width, height);
    }
    // Round to whole pixels (half up, like Math.Round for positive values) and keep at least one
    let scale = |side: u32| ((f64::from(side) * factor).round() as u32).max(1);
    (scale(width), scale(height))
}

/// One "open the text in a web service" link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceLink {
    /// The name shown in the list.
    pub name: String,
    /// The address; `{0}` is where the encoded text goes.
    pub url: String,
}

/// Original: `DefaultServiceLinks`.
pub static DEFAULT_OCR_SERVICE_LINKS: std::sync::LazyLock<Vec<ServiceLink>> =
    std::sync::LazyLock::new(|| {
        [
            (
                "Google Translate",
                "https://translate.google.com/?sl=auto&tl=en&text={0}&op=translate",
            ),
            ("Google Search", "https://www.google.com/search?q={0}"),
            ("Google Images", "https://www.google.com/search?q={0}&tbm=isch"),
            ("Bing", "https://www.bing.com/search?q={0}"),
            ("DuckDuckGo", "https://duckduckgo.com/?q={0}"),
            ("DeepL", "https://www.deepl.com/translator#auto/en/{0}"),
        ]
        .iter()
        .map(|(name, url)| ServiceLink {
            name: (*name).to_owned(),
            url: (*url).to_owned(),
        })
        .collect()
    });

/// The URL a link opens for a text, or `None` when the link has no usable URL.
pub fn service_link_url(link: Option<&ServiceLink>, text: &str) -> Option<String> {
    let template = link.map_or("", |l| l.url.as_str());
    // A link without a URL cannot be opened
    if template.is_empty() {
        return None;
    }
    // Every `{0}` becomes the encoded text (a plain replace keeps `$` in the text literal)
    let url = template.replace("{0}", &encode_component(text));
    let lower = url.to_lowercase();
    // Only web addresses are opened (the list is user-editable)
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(url)
    } else {
        None
    }
}

/// The New button of Edit services.
pub fn new_service_link() -> ServiceLink {
    ServiceLink {
        name: "Name".into(),
        url: "https://example.com/search?q={0}".into(),
    }
}

/// After removing the link at `removed`, the selection that stays valid (the previous one, else the first).
pub fn selection_after_removal(removed: usize, count: usize) -> usize {
    // The last index of what is left, never below the first
    removed.min(count.saturating_sub(1))
}

/// The pack files' disk.
pub trait PackFs {
    /// The size of a file, `None` when it does not exist.
    fn size_of(&self, path: &str) -> Option<u64>;
    /// Writes a file.
    fn write(&self, path: &str, data: &[u8]);
    /// Renames a file.
    fn rename(&self, from: &str, to: &str);
    /// Deletes a file (nothing when absent).
    fn remove(&self, path: &str);
}

/// The finished download of a pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackDownload {
    /// The HTTP status.
    pub status: u16,
    /// The body.
    pub body: Vec<u8>,
}

/// Downloads a pack.
pub trait PackHttp {
    /// GETs `url`, reporting `(received, total)`; `Err` is a transport failure.
    fn download(&self, url: &str, on_progress: &mut dyn FnMut(u64, u64)) -> Result<PackDownload, String>;
}

/// SHA-256.
pub trait PackHasher {
    /// Lower-case hex digest.
    fn sha256_hex(&self, data: &[u8]) -> String;
}

/// The outcome of making a pack available.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OcrPackStatus {
    /// The pack is on disk in `folder`.
    Ready {
        /// The Tessdata folder.
        folder: String,
    },
    /// It could not be fetched.
    Failed {
        /// The message to show.
        message: String,
    },
}

/// One row of the language pack manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrPackState {
    /// The Tesseract code.
    pub code: &'static str,
    /// The BCP-47 tag.
    pub tag: &'static str,
    /// The display name.
    pub name: &'static str,
    /// The download size.
    pub size: u64,
    /// Whether the file is on disk with the expected size.
    pub installed: bool,
}

/// What the OCR service needs from a pack service.
pub trait OcrPacks {
    /// Whether the pack is installed.
    fn installed(&self, pack: &OcrLanguagePack) -> bool;
    /// Makes sure the pack is on disk, downloading it when it is not.
    fn ensure(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus;
}

/// Joins a folder and a file name with the folder's own separator style.
fn join_path(folder: &str, name: &str) -> String {
    // An empty folder leaves the name alone
    if folder.is_empty() {
        return name.to_owned();
    }
    // A folder that already ends with a separator needs none
    if folder.ends_with('/') || folder.ends_with('\\') {
        return format!("{folder}{name}");
    }
    // Backslash only when the folder uses backslashes exclusively
    let separator = if folder.contains('\\') && !folder.contains('/') {
        '\\'
    } else {
        '/'
    };
    format!("{folder}{separator}{name}")
}

/// The pack service: downloads a pack on first use, verifies it and keeps it in the Tessdata folder.
pub struct OcrPackService<'a> {
    /// The folder the packs live in.
    folder: String,
    /// The disk.
    fs: &'a dyn PackFs,
    /// The network.
    http: &'a dyn PackHttp,
    /// The hasher.
    hasher: &'a dyn PackHasher,
}

impl<'a> OcrPackService<'a> {
    /// A service over `folder` and the given IO.
    pub fn new(folder: &str, fs: &'a dyn PackFs, http: &'a dyn PackHttp, hasher: &'a dyn PackHasher) -> Self {
        Self {
            folder: folder.to_owned(),
            fs,
            http,
            hasher,
        }
    }

    /// The pack's file.
    fn file_of(&self, pack: &OcrLanguagePack) -> String {
        join_path(&self.folder, &format!("{}.traineddata", pack.tesseract))
    }

    /// Whether the pack file is present with the expected size.
    pub fn installed(&self, pack: &OcrLanguagePack) -> bool {
        self.fs.size_of(&self.file_of(pack)) == Some(pack.size)
    }

    /// Makes sure the pack is on disk; any failure is a message, never a half-written pack.
    pub fn ensure(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus {
        // 1. Already on disk
        if self.installed(pack) {
            return OcrPackStatus::Ready {
                folder: self.folder.clone(),
            };
        }
        // 2. Download; offline and HTTP errors end in a message
        let response = match self.http.download(&ocr_pack_url(pack), on_progress) {
            Ok(r) => r,
            Err(_) => {
                // The transport error is replaced by a fixed message so no URL detail leaks
                return OcrPackStatus::Failed {
                    message: format!(
                        "The {} language pack could not be downloaded. Check your internet connection.",
                        pack.name
                    ),
                };
            }
        };
        // A non-2xx answer is no pack
        if !(200..300).contains(&response.status) {
            return OcrPackStatus::Failed {
                message: format!(
                    "The {} language pack could not be downloaded (HTTP {}).",
                    pack.name, response.status
                ),
            };
        }
        // 3. A different digest or size means a damaged or substituted file
        if self.hasher.sha256_hex(&response.body) != pack.sha256 || response.body.len() as u64 != pack.size {
            return OcrPackStatus::Failed {
                message: format!(
                    "The downloaded {} language pack is corrupted and was discarded.",
                    pack.name
                ),
            };
        }
        // 4. Write through a temp name so an interrupted write never leaves a pack that looks complete
        let target = self.file_of(pack);
        let part = format!("{target}.part");
        self.fs.write(&part, &response.body);
        self.fs.rename(&part, &target);
        OcrPackStatus::Ready {
            folder: self.folder.clone(),
        }
    }

    /// Every known pack with its installed state, in catalogue order.
    pub fn list(&self) -> Vec<OcrPackState> {
        OCR_LANGUAGE_PACKS
            .iter()
            .map(|p| OcrPackState {
                code: p.tesseract,
                tag: p.tag,
                name: p.name,
                size: p.size,
                installed: self.installed(p),
            })
            .collect()
    }

    /// Deletes a pack; one that is not there is already removed.
    pub fn remove(&self, pack: &OcrLanguagePack) {
        self.fs.remove(&self.file_of(pack));
    }
}

impl OcrPacks for OcrPackService<'_> {
    fn installed(&self, pack: &OcrLanguagePack) -> bool {
        OcrPackService::installed(self, pack)
    }

    fn ensure(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus {
        OcrPackService::ensure(self, pack, on_progress)
    }
}

/// The OCR options (Original: `OCROptions`).
#[derive(Clone, Debug, PartialEq)]
pub struct OcrOptions {
    /// The BCP-47 language tag.
    pub language: String,
    /// Enlargement before recognition (clamped to 1–4).
    pub scale_factor: f64,
    /// Treat the picture as one line of text.
    pub single_line: bool,
    /// Silent mode.
    pub silent: bool,
    /// Copy the text automatically.
    pub auto_copy: bool,
    /// The service links; empty restores the defaults.
    pub service_links: Vec<ServiceLink>,
    /// Close the window after opening a link.
    pub close_window_after_opening_service_link: bool,
    /// The selected link.
    pub selected_service_link: usize,
}

impl Default for OcrOptions {
    /// Original: `createOCROptions`.
    fn default() -> Self {
        Self {
            language: "en".into(),
            scale_factor: 2.0,
            single_line: false,
            silent: false,
            auto_copy: false,
            service_links: DEFAULT_OCR_SERVICE_LINKS.clone(),
            close_window_after_opening_service_link: false,
            selected_service_link: 0,
        }
    }
}

/// What the engine is asked to do.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineOptions {
    /// The Tesseract code (`eng`).
    pub language: String,
    /// The clamped scale factor.
    pub scale_factor: f64,
    /// Single-line mode.
    pub single_line: bool,
}

/// The recognition engine.
pub trait OcrEngine {
    /// The text of a PNG; `Err` is a message for the window.
    fn recognize(&self, png: &[u8], options: &EngineOptions) -> Result<String, String>;
}

/// Where the OCR options are saved.
pub trait OcrOptionsStore {
    /// The current options.
    fn get(&self) -> OcrOptions;
    /// Replaces the options.
    fn set(&self, options: OcrOptions);
    /// Uses `options` for the runs from here on without saving them: the options a task starts the tool with. A store
    /// that keeps nothing beyond the session saves them like any other change.
    fn seed(&self, options: OcrOptions) {
        self.set(options);
    }
}

/// The clipboard.
pub trait OcrClipboard {
    /// Copies text.
    fn write_text(&self, text: &str);
    /// Empties the clipboard.
    fn clear(&self);
}

/// Writes a UTF-8 text file.
pub trait TextFileWriter {
    /// Writes `text` to `path`.
    fn write_text(&self, path: &str, text: &str);
}

/// The action-completed sound.
pub trait OcrSound {
    /// Plays it.
    fn play(&self);
}

/// Per-run overrides of the saved options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrOverrides {
    /// Language tag.
    pub language: Option<String>,
    /// Scale factor.
    pub scale_factor: Option<f64>,
    /// Single-line mode.
    pub single_line: Option<bool>,
}

/// One entry of the language picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OcrLanguageChoice {
    /// The BCP-47 tag.
    pub code: &'static str,
    /// The display name.
    pub name: &'static str,
    /// The pack is on disk (otherwise the first use downloads it).
    pub installed: bool,
}

/// The result of a recognition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OcrRunResult {
    /// The recognized text (possibly empty).
    Text(String),
    /// A message for the window.
    Failed {
        /// The message.
        message: String,
    },
}

/// Original: `Max(scaleFactor, 1)` and the 1–4 range of the window.
fn clamp_scale(scale: f64) -> f64 {
    scale.clamp(1.0, 4.0)
}

/// The OCR service over injected IO.
pub struct OcrService<'a> {
    /// The engine.
    engine: &'a dyn OcrEngine,
    /// The packs.
    packs: &'a dyn OcrPacks,
    /// The saved options.
    options: &'a dyn OcrOptionsStore,
    /// The clipboard.
    clipboard: &'a dyn OcrClipboard,
    /// The text file writer.
    files: &'a dyn TextFileWriter,
    /// The completion sound.
    sound: &'a dyn OcrSound,
}

impl<'a> OcrService<'a> {
    /// A service over the given IO.
    pub fn new(
        engine: &'a dyn OcrEngine,
        packs: &'a dyn OcrPacks,
        options: &'a dyn OcrOptionsStore,
        clipboard: &'a dyn OcrClipboard,
        files: &'a dyn TextFileWriter,
        sound: &'a dyn OcrSound,
    ) -> Self {
        Self {
            engine,
            packs,
            options,
            clipboard,
            files,
            sound,
        }
    }

    /// The saved options with the default service links restored when the list is empty.
    pub fn options(&self) -> OcrOptions {
        let mut saved = self.options.get();
        // An empty list means "still the default"
        if saved.service_links.is_empty() {
            saved.service_links = DEFAULT_OCR_SERVICE_LINKS.clone();
        }
        saved
    }

    /// Saves the options.
    pub fn set_options(&self, options: OcrOptions) {
        self.options.set(options);
    }

    /// Every language with its installed state.
    pub fn languages(&self) -> Vec<OcrLanguageChoice> {
        OCR_LANGUAGE_PACKS
            .iter()
            .map(|p| OcrLanguageChoice {
                code: p.tag,
                name: p.name,
                installed: self.packs.installed(p),
            })
            .collect()
    }

    /// Recognizes a PNG with the overrides on the saved options; downloads a missing pack first.
    pub fn recognize(
        &self,
        png: &[u8],
        overrides: &OcrOverrides,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> OcrRunResult {
        let saved = self.options();
        let language = overrides.language.clone().unwrap_or(saved.language);
        // A language no pack covers cannot be recognized
        let Some(pack) = pack_for_tag(&language) else {
            return OcrRunResult::Failed {
                message: format!("The language \"{language}\" is not available for text recognition."),
            };
        };
        // 1. The pack (downloaded on first use); a failure is reported as is
        if let OcrPackStatus::Failed { message } = self.packs.ensure(pack, on_progress) {
            return OcrRunResult::Failed { message };
        }
        // 2. Recognize; an engine failure is shown in the window
        let options = EngineOptions {
            language: pack.tesseract.to_owned(),
            scale_factor: clamp_scale(overrides.scale_factor.unwrap_or(saved.scale_factor)),
            single_line: overrides.single_line.unwrap_or(saved.single_line),
        };
        // The engine's text or its failure message
        match self.engine.recognize(png, &options) {
            Ok(text) => OcrRunResult::Text(text),
            Err(message) => OcrRunResult::Failed { message },
        }
    }

    /// Silent mode: recognize with the saved options, copy (or clear the clipboard when nothing was found), write
    /// `<file>.txt` beside the picture and play the sound.
    pub fn run_silent(&self, png: &[u8], file_path: Option<&str>) -> OcrRunResult {
        let result = self.recognize(png, &OcrOverrides::default(), &mut |_, _| {});
        // A failed run changes nothing on the clipboard
        let OcrRunResult::Text(text) = &result else {
            return result;
        };
        // Empty text clears the clipboard, anything else is copied
        if text.is_empty() {
            self.clipboard.clear();
        } else {
            self.clipboard.write_text(text);
            // A picture on disk gets its text beside it
            if let Some(path) = file_path {
                self.files.write_text(&text_path_for(path), text);
            }
        }
        self.sound.play();
        result
    }

    /// The URL of a service link for a text (`None` when unusable).
    pub fn service_url(&self, index: usize, text: &str) -> Option<String> {
        service_link_url(self.options().service_links.get(index), text)
    }
}

/// `<dir>/<name without its last extension>.txt` of a picture path (either separator style).
pub fn text_path_for(path: &str) -> String {
    // The directory ends at the last separator of either style
    let split = path.rfind(['/', '\\']);
    // A leading separator makes the root the folder; no separator means no folder
    let (dir, name) = match split {
        Some(0) => (&path[..1], &path[1..]),
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    };
    // Strip the last dot and what follows it (a regex `\.[^.]*$`)
    let stem = name.rfind('.').map_or(name, |dot| &name[..dot]);
    join_path(dir, &format!("{stem}.txt"))
}
