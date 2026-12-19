//! The state of the QR window (S-TOOL-11): the content, the size, the code and the status line, and what each action
//! does. Ported from: `$TS packages/ui-dom/src/tools/qr-code/qr-code-window.tsx`.

use crate::data_tools::{DataTools, Tool};
use crate::qr::service::QrGenerated;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_tools_data::qr::{QrStatusKey, ScanDescription};

/// The preview area's smaller side, used when the size is automatic (0).
pub const AVAILABLE_SIZE: i32 = 256;

/// What the user asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum QrAction {
    /// Scan the screen.
    ScanScreen,
    /// Scan a region of the screen.
    ScanRegion,
    /// Scan a picked image file.
    ScanImage,
    /// Copy the code image.
    Copy,
    /// Save the code (asks where).
    Save,
    /// Hand the code to the upload workflow.
    Upload,
    /// The content text changed.
    Text(String),
    /// The size changed.
    Size(f64),
}

/// The status line: a key and the number of decoded values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Status {
    key: QrStatusKey,
    count: usize,
}

/// What the window draws.
#[derive(Clone, Debug, PartialEq)]
pub struct QrView {
    /// The content text.
    pub text: String,
    /// The chosen size in pixels (0 is automatic).
    pub size: f64,
    /// Whether a code exists (Copy, Save and Upload need one).
    pub has_code: bool,
    /// The translated status line, empty for none.
    pub status: String,
}

/// The code on screen.
struct Shown {
    png: Arc<Vec<u8>>,
    texture: TextureHandle,
}

/// The state of the QR window.
pub struct QrState {
    tools: DataTools,
    text: String,
    size: f64,
    seen: u64,
    png: Option<Arc<Vec<u8>>>,
    status: Option<Status>,
    generated_for: Option<(String, i64)>,
    shown: Option<Shown>,
    /// The region scan the overlay is picking for; the answer is what it read, `None` for a cancel.
    scanning: Option<Receiver<Option<ScanDescription>>>,
}

/// Whether a status is an error of the generator (the only statuses a new code clears).
fn is_generator_error(key: QrStatusKey) -> bool {
    matches!(key, QrStatusKey::ContentTooLarge | QrStatusKey::UnableGenerate)
}

/// The status after a generation: the generator's error replaces it, a valid code only clears an earlier error.
fn next_status(current: Option<Status>, generated: Option<QrStatusKey>) -> Option<Status> {
    // The generator reports an error: show it
    if let Some(key) = generated {
        return Some(Status { key, count: 0 });
    }
    // No error now: drop an old generator error, keep anything else (a scan or save message stays)
    current.filter(|s| !is_generator_error(s.key))
}

impl QrState {
    /// A window state over `tools`.
    pub fn new(tools: DataTools) -> Self {
        Self {
            tools,
            text: String::new(),
            size: 256.0,
            seen: 0,
            png: None,
            status: None,
            generated_for: None,
            shown: None,
            scanning: None,
        }
    }

    /// Whether the window waits for the region overlay and must look for its answer.
    pub fn is_scanning(&self) -> bool {
        self.scanning.is_some()
    }

    /// Whether the window is wanted.
    pub fn is_open(&self) -> bool {
        self.tools.hub().is_open(Tool::Qr)
    }

    /// The content text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Takes over a new opening request, or forgets everything after a close.
    pub fn sync(&mut self) {
        let slot = self.tools.hub().slot(Tool::Qr);
        // A closed window forgets its content so the next opening starts fresh
        let Some(slot) = slot.filter(|s| s.open) else {
            self.forget();
            return;
        };
        // The same request is not handled twice
        if slot.id == self.seen {
            return;
        }
        self.seen = slot.id;
        self.open_with(slot.arg.as_deref());
        self.regenerate();
    }

    /// Clears the window after it closed.
    fn forget(&mut self) {
        // Only a window that was open has something to clear
        if self.seen == 0 {
            return;
        }
        // A region still being picked has no window to arrive in: the new state starts without it
        *self = Self {
            shown: None,
            ..Self::new(self.tools.clone())
        };
    }

    /// Starts from the opening argument: a scan, a file to scan, or the text to encode.
    fn open_with(&mut self, arg: Option<&str>) {
        // A scan of a saved file, a scan request, or text (the clipboard when there is none)
        match arg {
            Some(file) if file.starts_with("scan:file:") => {
                let description = self.tools.qr().scan_image(&file["scan:file:".len()..]);
                self.apply_scan(Some(description));
            }
            Some("scan:screen") => self.scan_screen(),
            Some("scan:region") => self.scan_region(),
            other => {
                // The given text or valid clipboard text fills the box
                if let Some(start) = self.tools.qr().initial_text(other) {
                    self.text = start;
                }
            }
        }
    }

    /// Applies a scan: the decoded text replaces the content and the status counts the values.
    fn apply_scan(&mut self, description: Option<ScanDescription>) {
        // A cancelled scan changes nothing
        let Some(found) = description else {
            return;
        };
        // Only a scan that found codes replaces the text
        if found.count > 0 {
            self.text = found.text;
        }
        self.status = Some(Status {
            key: found.status,
            count: found.count,
        });
    }

    fn scan_screen(&mut self) {
        let result = self.tools.qr().scan_screen();
        self.apply_scan(result);
    }

    /// Opens the region overlay on a worker thread: it waits for the user and the UI thread draws it, so the window must
    /// not wait for it (R-03). The answer is taken by `poll`.
    fn scan_region(&mut self) {
        // One selection at a time: a second request while the overlay is up would only replace the first
        if self.scanning.is_some() {
            return;
        }
        let (sender, receiver) = channel();
        self.scanning = Some(receiver);
        let qr = self.tools.qr().clone();
        std::thread::spawn(move || {
            // A cancelled overlay answers `None` and changes nothing
            let _ = sender.send(qr.scan_region());
        });
    }

    /// Takes the answer of the region overlay: what the picked region held replaces the content.
    pub fn poll(&mut self) {
        // No overlay is up
        let Some(receiver) = self.scanning.as_ref() else {
            return;
        };
        // A finished scan hands over its result; an empty channel keeps waiting
        let result = match receiver.try_recv() {
            Ok(result) => result,
            // The user is still choosing
            Err(TryRecvError::Empty) => return,
            // The worker died without an answer: nothing changes
            Err(TryRecvError::Disconnected) => None,
        };
        self.scanning = None;
        self.apply_scan(result);
        self.regenerate();
    }

    /// The chosen size as the generator takes it.
    fn chosen(&self) -> i32 {
        self.size.round() as i32
    }

    /// Generates the code again when the content or the size changed.
    fn regenerate(&mut self) {
        let key = (self.text.clone(), i64::from(self.chosen()));
        // The same content and size gives the same code
        if self.generated_for.as_ref() == Some(&key) {
            return;
        }
        let generated = self
            .tools
            .qr()
            .generate(&self.text, self.chosen(), AVAILABLE_SIZE);
        // A code replaces the picture; a refusal removes it and may say why
        let reason = match generated {
            QrGenerated::Code { png, .. } => {
                self.png = Some(Arc::new(png));
                None
            }
            QrGenerated::Refused(reason) => {
                self.png = None;
                reason
            }
        };
        self.status = next_status(self.status, reason);
        self.generated_for = Some(key);
    }

    /// Applies one action.
    pub fn apply(&mut self, action: QrAction) {
        let (text, size) = (self.text.clone(), self.chosen());
        // Each action maps to one service call or one field change
        match action {
            QrAction::ScanScreen => self.scan_screen(),
            QrAction::ScanRegion => self.scan_region(),
            QrAction::ScanImage => self.scan_picked_image(),
            QrAction::Copy => {
                self.tools.qr().copy(&text, size, AVAILABLE_SIZE);
            }
            QrAction::Save => self.save(),
            QrAction::Upload => {
                self.tools.qr().upload(&text, size, AVAILABLE_SIZE);
            }
            QrAction::Text(value) => self.text = value,
            QrAction::Size(value) => self.size = value,
        }
        self.regenerate();
    }

    /// Asks for an image file and scans it; a cancelled picker scans nothing.
    fn scan_picked_image(&mut self) {
        // Cancelling the picker scans nothing
        let Some(path) = self.tools.io().pick_file() else {
            return;
        };
        let description = self.tools.qr().scan_image(&path);
        self.apply_scan(Some(description));
    }

    /// Asks where to save and writes the code; a cancelled picker saves nothing.
    fn save(&mut self) {
        // Cancelling the picker saves nothing
        let Some(path) = self.tools.io().pick_save("qrcode.png") else {
            return;
        };
        let saved = self
            .tools
            .qr()
            .save(&self.text, self.chosen(), AVAILABLE_SIZE, &path);
        // Only the case that applies is handled
        let key = if saved {
            QrStatusKey::Saved
        } else {
            QrStatusKey::UnableGenerate
        };
        self.status = Some(Status { key, count: 0 });
    }

    /// The files the tools queued for upload since the last call.
    pub fn take_uploads(&self) -> Vec<String> {
        self.tools.hub().take_uploads()
    }

    /// What the window draws.
    pub fn view(&self, i18n: &I18n) -> QrView {
        QrView {
            text: self.text.clone(),
            size: self.size,
            has_code: self.png.is_some(),
            status: self.status.map(|s| status_text(i18n, s)).unwrap_or_default(),
        }
    }

    /// Drops the code's texture; `texture` uploads it again from the PNG.
    pub fn release(&mut self) {
        self.shown = None;
    }

    /// The texture of the code, uploaded when the picture changed.
    pub fn texture(&mut self, ctx: &Context) -> Option<&TextureHandle> {
        let current = self.png.clone();
        // The same picture is already uploaded
        if let (Some(shown), Some(png)) = (self.shown.as_ref(), current.as_ref())
            && Arc::ptr_eq(&shown.png, png)
        {
            // Nothing more to do here
            return self.shown.as_ref().map(|s| &s.texture);
        }
        self.shown = current.and_then(|png| {
            let image = sx_codecs::decode_image(&png, false).ok()?;
            let size = [image.width() as usize, image.height() as usize];
            let color = ColorImage::from_rgba_unmultiplied(size, image.data());
            let texture = ctx.load_texture("qr-code", color, TextureOptions::NEAREST);
            Some(Shown { png, texture })
        });
        self.shown.as_ref().map(|s| &s.texture)
    }
}

/// The translation key of a status.
fn status_key(key: QrStatusKey) -> &'static str {
    // One message per status
    match key {
        QrStatusKey::ContentTooLarge => "qr-status-too-large",
        QrStatusKey::DecodedOne | QrStatusKey::DecodedMany => "qr-status-decoded",
        QrStatusKey::NoQrCode => "qr-status-none",
        QrStatusKey::UnableGenerate => "qr-status-unable",
        QrStatusKey::Saved => "qr-status-saved",
    }
}

/// The status line as text.
fn status_text(i18n: &I18n, status: Status) -> String {
    let count = i64::try_from(status.count).unwrap_or(0);
    i18n.tr_args(status_key(status.key), &[("count", MessageArg::Int(count))], None)
}
