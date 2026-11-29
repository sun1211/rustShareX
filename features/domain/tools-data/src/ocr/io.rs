//! What the OCR host needs from the outside: the OCR service, pickers, files and the packs. One trait so tests script
//! the whole edge and the app implements it over the platform (`real::PlatformOcrIo`).
//!
//! Original: `TaskHelpers.OCRImage`. Ported from: `$TS apps/desktop/src/main/ocr-host.ts` (`OcrHostDeps`).

use sx_tools_data::ocr::{
    OcrLanguageChoice, OcrLanguagePack, OcrOptions, OcrOverrides, OcrPackState, OcrPackStatus, OcrRunResult,
};

/// The outside of the OCR host.
pub trait OcrIo: Send + Sync {
    /// The saved OCR options (service links restored when the list is empty).
    fn options(&self) -> OcrOptions;
    /// Saves the options.
    fn set_options(&self, options: OcrOptions);
    /// Every language with its installed state.
    fn languages(&self) -> Vec<OcrLanguageChoice>;
    /// Recognizes a PNG with `overrides` on the saved options; downloads a missing pack first.
    fn recognize(
        &self,
        png: &[u8],
        overrides: &OcrOverrides,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> OcrRunResult;
    /// Silent mode: recognize, copy and write `<file>.txt`.
    fn run_silent(&self, png: &[u8], file_path: Option<&str>) -> OcrRunResult;
    /// The URL of service link `index` for `text`; `None` when unusable.
    fn service_url(&self, index: usize, text: &str) -> Option<String>;
    /// A region picked in the overlay as PNG; `None` when cancelled.
    fn region_png(&self) -> Option<Vec<u8>>;
    /// The native file dialog for a picture; `None` when cancelled.
    fn pick_image(&self) -> Option<String>;
    /// Reads a file; `None` when it cannot be read.
    fn read_file(&self, path: &str) -> Option<Vec<u8>>;
    /// Writes a UTF-8 text file.
    fn write_text(&self, path: &str, text: &str);
    /// Converts any picture file to PNG bytes; `None` when it is not a picture.
    fn to_png(&self, bytes: &[u8]) -> Option<Vec<u8>>;
    /// Opens a web address.
    fn open_url(&self, url: &str);
    /// Shows a message where silent mode has no window.
    fn message(&self, text: &str);
    /// Copies text to the clipboard.
    fn copy(&self, text: &str);
    /// Every language pack with its installed state.
    fn packs(&self) -> Vec<OcrPackState>;
    /// Makes sure a pack is on disk, downloading it when it is not.
    fn ensure_pack(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus;
    /// Deletes a pack.
    fn remove_pack(&self, pack: &OcrLanguagePack);
    /// Opens the OCR help page.
    fn open_help(&self);
    /// Takes the OCR options of the task that started the job (`captureSettings.ocrOptions`); nothing by default.
    fn apply_task_settings(&self, _task_settings: &serde_json::Value) {}
}

/// The outcome of a pack download as the manager shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackOutcome {
    /// The pack is on disk.
    Done,
    /// It could not be fetched; the reason is for the row.
    Failed(String),
}
