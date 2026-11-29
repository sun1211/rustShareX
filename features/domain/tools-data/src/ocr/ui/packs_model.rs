//! What the OCR language pack manager shows and how it reacts (S-NEW-09). No egui types: the drawing code only draws a
//! [`PacksView`] and reports [`PackAction`]s.
//!
//! Original: `TesseractLanguagePacks`. Ported from: `$TS packages/ui-dom/src/tools/ocr/ocr-packs-window.tsx`.

use super::model::format_pack_size;
use crate::ocr::host::OcrHost;
use crate::ocr::io::PackOutcome;
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_tools_data::ocr::OcrPackState;

/// What the user asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackAction {
    /// Download the pack with this Tesseract code.
    Download(String),
    /// Delete the pack with this Tesseract code.
    Remove(String),
}

/// The status column of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackStatus {
    /// A download runs, with its percentage.
    Downloading(u32),
    /// The pack is on disk.
    Installed,
    /// The pack is missing.
    NotInstalled,
}

/// One decided row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackRowView {
    /// The Tesseract code.
    pub code: String,
    /// The display name.
    pub name: String,
    /// The size as the list shows it.
    pub size: String,
    /// The status.
    pub status: PackStatus,
    /// The failure of the last download.
    pub error: Option<String>,
    /// The pack is on disk (Remove instead of Download).
    pub installed: bool,
    /// A download runs (the button is disabled).
    pub busy: bool,
}

impl PackRowView {
    /// The status text.
    pub fn status_text(&self, i18n: &I18n) -> String {
        match self.status {
            PackStatus::Downloading(percent) => i18n.tr_args(
                "ocrp-downloading",
                &[("percent", MessageArg::Int(i64::from(percent)))],
                None,
            ),
            PackStatus::Installed => i18n.tr("ocrp-installed"),
            PackStatus::NotInstalled => i18n.tr("ocrp-not-installed"),
        }
    }

    /// The id word of the button.
    pub fn action_id(&self) -> &'static str {
        // An installed pack can be removed
        if self.installed {
            return "remove";
        }
        "download"
    }

    /// The translation key of the button.
    pub fn action_key(&self) -> &'static str {
        // An installed pack can be removed
        if self.installed {
            return "ocrp-remove";
        }
        "ocrp-download"
    }

    /// The action of the button.
    pub fn action(&self) -> PackAction {
        // An installed pack can be removed
        if self.installed {
            return PackAction::Remove(self.code.clone());
        }
        PackAction::Download(self.code.clone())
    }
}

/// The decided manager.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PacksView {
    /// The list has not arrived yet.
    pub loading: bool,
    /// The rows.
    pub rows: Vec<PackRowView>,
}

/// The state behind the pack manager.
pub struct PacksState {
    host: OcrHost,
    rows: Option<Vec<OcrPackState>>,
    errors: HashMap<String, String>,
    running: Vec<(String, Receiver<PackOutcome>)>,
}

impl PacksState {
    /// A state over `host`.
    pub fn new(host: OcrHost) -> Self {
        Self {
            host,
            rows: None,
            errors: HashMap::new(),
            running: Vec::new(),
        }
    }

    /// Reads the list from disk.
    pub fn reload(&mut self) {
        self.rows = Some(self.host.packs());
    }

    /// Loads the list the first time and forgets it when the manager is closed.
    pub fn sync(&mut self, open: bool) {
        // Closed: the next opening reads the disk again
        if !open {
            self.rows = None;
            self.errors.clear();
            // Closed: nothing to show or poll
            return;
        }
        // First frame after opening
        if self.rows.is_none() {
            self.reload();
        }
    }

    /// Takes finished downloads.
    pub fn poll(&mut self) {
        let mut finished = Vec::new();
        // Check each running download without blocking
        for (index, (code, receiver)) in self.running.iter().enumerate() {
            // A finished download carries its outcome; a lost worker counts as a failure
            match receiver.try_recv() {
                Ok(outcome) => finished.push((index, code.clone(), outcome)),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => finished.push((
                    index,
                    code.clone(),
                    PackOutcome::Failed("The download stopped unexpectedly.".to_owned()),
                )),
            }
        }
        // Remove from the back so earlier indexes stay valid
        for (index, code, outcome) in finished.into_iter().rev() {
            self.running.remove(index);
            // A failure stays on the row; success clears it
            match outcome {
                PackOutcome::Done => {
                    self.errors.remove(&code);
                }
                PackOutcome::Failed(message) => {
                    self.errors.insert(code, message);
                }
            }
            self.reload();
        }
    }

    /// Whether a download runs (the window keeps repainting).
    pub fn is_busy(&self) -> bool {
        !self.running.is_empty()
    }

    /// Whether this pack downloads now.
    fn is_running(&self, code: &str) -> bool {
        self.running.iter().any(|(c, _)| c == code)
    }

    /// The decided view.
    pub fn view(&self) -> PacksView {
        // Until the list arrives one loading row stands in
        let Some(rows) = self.rows.as_ref() else {
            return PacksView {
                loading: true,
                rows: Vec::new(),
            };
        };
        PacksView {
            loading: false,
            rows: rows.iter().map(|r| self.row(r)).collect(),
        }
    }

    /// One decided row.
    fn row(&self, pack: &OcrPackState) -> PackRowView {
        let busy = self.is_running(pack.code);
        // A running download shows its percentage (0 before the first progress)
        let status = if busy {
            let percent = self.host.hub().pack_progress(pack.code).map_or(0, |(r, t)| {
                (r as f64 / t.max(1) as f64 * 100.0).round().clamp(0.0, 100.0) as u32
            });
            PackStatus::Downloading(percent)
        } else if pack.installed {
            PackStatus::Installed
        } else {
            PackStatus::NotInstalled
        };
        PackRowView {
            code: pack.code.to_owned(),
            name: pack.name.to_owned(),
            size: format_pack_size(pack.size),
            status,
            error: self.errors.get(pack.code).cloned(),
            installed: pack.installed,
            busy,
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: PackAction) {
        // One arm per action of the manager
        match action {
            PackAction::Download(code) => {
                // A second click on a running download does nothing
                if self.is_running(&code) {
                    return;
                }
                self.errors.remove(&code);
                let (sender, receiver) = channel();
                let host = self.host.clone();
                let asked = code.clone();
                self.running.push((code, receiver));
                // The download is slow: it runs off the UI thread and the window polls for its end
                std::thread::spawn(move || {
                    let _ = sender.send(host.download_pack(&asked));
                });
            }
            PackAction::Remove(code) => {
                self.host.remove_pack(&code);
                self.errors.remove(&code);
                self.reload();
            }
        }
    }
}
