//! The desktop side of OCR (Original: `TaskHelpers.OCRImage`): the OCR job arrives here with a picture; silent mode
//! recognizes straight away, otherwise the OCR window opens on the picture. The window asks for the session,
//! recognizes, picks a new region or image, opens a service link and, when it closes with text, the text is written
//! next to the picture.
//!
//! Ported from: `$TS apps/desktop/src/main/ocr-host.ts`.

use super::hub::{DownloadTicket, OcrHub};
use super::io::{OcrIo, PackOutcome};
use std::sync::Arc;
use sx_tools_data::ocr::{
    OCR_LANGUAGE_PACKS, OcrOptions, OcrOverrides, OcrPackState, OcrRunResult, text_path_for,
};

/// The message of a file that is no picture.
pub const NOT_A_PICTURE: &str = "The file is not a picture that can be read.";
/// The message of a recognition without a picture.
pub const NO_IMAGE: &str = "There is no image to recognize.";

/// The OCR host over its hub and its outside.
#[derive(Clone)]
pub struct OcrHost {
    hub: OcrHub,
    io: Arc<dyn OcrIo>,
}

impl OcrHost {
    /// A host that keeps its session in `hub` and reaches the world through `io`.
    pub fn new(hub: OcrHub, io: Arc<dyn OcrIo>) -> Self {
        Self { hub, io }
    }

    /// The hub the windows read.
    pub fn hub(&self) -> &OcrHub {
        &self.hub
    }

    /// The outside (the windows read the options and languages through it).
    pub fn io(&self) -> &Arc<dyn OcrIo> {
        &self.io
    }

    /// Starts OCR on a picture (a file path lets the result be saved next to it).
    pub fn start(&self, png: Vec<u8>, file_path: Option<&str>) {
        // Silent mode has no window: recognize, copy and save at once; a failure is shown as a message
        if self.io.options().silent {
            // A failed silent run has no window to show the reason, so it becomes a message
            if let OcrRunResult::Failed { message } = self.io.run_silent(&png, file_path) {
                self.io.message(&message);
            }
            // A silent run is over once its text is delivered: no window opens
            return;
        }
        // Otherwise the window opens on the picture
        self.hub.open(Some(png), file_path.map(str::to_owned));
    }

    /// Starts OCR on a picture file; `false` when the file is no picture (a message says so).
    pub fn start_from_file(&self, path: &str) -> bool {
        let converted = self.io.read_file(path).and_then(|bytes| self.io.to_png(&bytes));
        // A file that is not a picture ends the job
        let Some(png) = converted else {
            self.io.message(NOT_A_PICTURE);
            return false;
        };
        self.start(png, Some(path));
        true
    }

    /// Starts OCR on a region the user selects, without waiting for the selection: the overlay waits for the user and is
    /// drawn by the UI thread, so the pick runs on its own thread and the picture arrives through the hub (R-03). A
    /// cancelled selection ends quietly: no window, no message.
    pub fn begin_region(&self) {
        let host = self.clone();
        // Silent mode recognizes on this thread too, so the UI never waits for the engine either
        std::thread::spawn(move || {
            // The outcome is the host's own: a window, a copy or a message; nothing is left to report here
            let _ = host.start_from_region();
        });
    }

    /// Starts OCR on a region the user selects; `false` when the selection was cancelled.
    pub fn start_from_region(&self) -> bool {
        // A cancelled selection ends the job
        let Some(region) = self.io.region_png() else {
            return false;
        };
        self.start(region, None);
        true
    }

    /// The saved options.
    pub fn options(&self) -> OcrOptions {
        self.io.options()
    }

    /// Recognizes the session picture; the overrides are the window's controls.
    pub fn recognize(&self, overrides: &OcrOverrides) -> OcrRunResult {
        // No picture, nothing to read
        let Some(png) = self.hub.session().and_then(|s| s.png) else {
            return OcrRunResult::Failed {
                message: NO_IMAGE.to_owned(),
            };
        };
        let hub = self.hub.clone();
        let result = self.io.recognize(&png, overrides, &mut |received, total| {
            hub.set_progress(Some((received, total)));
        });
        // The progress ends with the run, however it ends
        self.hub.set_progress(None);
        result
    }

    /// Replaces the picture with a selected region; `None` (and no change) when cancelled.
    pub fn select_region(&self) -> Option<Vec<u8>> {
        let region = self.io.region_png()?;
        self.hub.replace_picture(region.clone(), None);
        Some(region)
    }

    /// Replaces the picture with a picked image; `None` (and no change) when cancelled or unreadable.
    pub fn select_image(&self) -> Option<Vec<u8>> {
        // A cancelled dialog keeps the current picture
        let path = self.io.pick_image()?;
        // An unreadable file keeps the current picture
        let png = self
            .io
            .read_file(&path)
            .and_then(|bytes| self.io.to_png(&bytes))?;
        self.hub.replace_picture(png.clone(), Some(path));
        Some(png)
    }

    /// Opens service link `index` with `text`; `false` when the link has no usable URL.
    pub fn open_service_link(&self, index: usize, text: &str) -> bool {
        // A link without a usable URL opens nothing
        let Some(url) = self.io.service_url(index, text) else {
            return false;
        };
        self.io.open_url(&url);
        true
    }

    /// The window closed: a non-empty text with a known picture path is saved as `<name>.txt`, and the picture is
    /// forgotten (Original: after `ShowOCRWindowAsync`).
    pub fn finish(&self, text: &str) {
        let session = self.hub.close();
        // Text from a picture that came from a file is saved beside it
        if let Some(path) = session.and_then(|s| s.source).filter(|_| !text.is_empty()) {
            self.io.write_text(&text_path_for(&path), text);
        }
    }

    /// Every pack with its installed state.
    pub fn packs(&self) -> Vec<OcrPackState> {
        self.io.packs()
    }

    /// Downloads a pack by its Tesseract code, reporting progress in the hub; a second call while it runs joins it.
    pub fn download_pack(&self, code: &str) -> PackOutcome {
        // A code outside the catalogue cannot be downloaded
        let Some(pack) = OCR_LANGUAGE_PACKS.iter().find(|p| p.tesseract == code) else {
            return PackOutcome::Failed(format!("There is no language pack \"{code}\"."));
        };
        // The same pack is never downloaded twice at once
        if let DownloadTicket::Join(running) = self.hub.begin_download(code) {
            return running.wait();
        }
        let hub = self.hub.clone();
        let code_owned = code.to_owned();
        let status = self.io.ensure_pack(pack, &mut |received, total| {
            hub.set_pack_progress(&code_owned, received, total);
        });
        // The pack service outcome becomes the row's final state
        let outcome = match status {
            sx_tools_data::ocr::OcrPackStatus::Ready { .. } => PackOutcome::Done,
            sx_tools_data::ocr::OcrPackStatus::Failed { message } => PackOutcome::Failed(message),
        };
        self.hub.finish_download(code, outcome.clone());
        outcome
    }

    /// Deletes a pack; an unknown code has nothing on disk.
    pub fn remove_pack(&self, code: &str) {
        // An unknown code has nothing to remove
        if let Some(pack) = OCR_LANGUAGE_PACKS.iter().find(|p| p.tesseract == code) {
            self.io.remove_pack(pack);
        }
    }
}
