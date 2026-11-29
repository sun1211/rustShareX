//! What the clipboard viewer (S-TOOL-26) shows and does: the formats on the clipboard, the preview of the chosen
//! one, Refresh and Clear. Pure state over the clipboard viewer service.
//!
//! Original: `ClipboardViewerViewModel`. Ported from `$TS clipboard-monitor-windows.tsx` (`ClipboardViewerWindow`).

use super::widgets::Call;
use crate::host::ScreenToolsHost;
use crate::system::clipboard::{Preview, Snapshot, ViewerFormat};
use crate::system::hub::SystemTool;
use std::sync::Arc;

/// What the right side shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// Text in a read-only box.
    Text(String),
    /// A picture; `generation` changes whenever the bytes do.
    Image {
        /// The encoded bytes.
        bytes: Arc<[u8]>,
        /// Counts the reads, so a texture is made once per read.
        generation: u64,
    },
    /// The clipboard is empty or the format has no preview.
    Empty,
    /// A failure with its reason.
    Failure(String),
}

/// What the window shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardView {
    /// The formats in the list: `(id, name)`.
    pub formats: Vec<(&'static str, &'static str)>,
    /// The chosen format's index.
    pub selected: Option<usize>,
    /// The chosen format's name; `None` before a choice.
    pub title: Option<&'static str>,
    /// The chosen format's detail; `None` before a choice.
    pub detail: Option<String>,
    /// Whether the preview is unavailable.
    pub unavailable: bool,
    /// The preview.
    pub body: Body,
}

/// What the user did in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardAction {
    /// A format was chosen.
    Choose(usize),
    /// Read the clipboard again.
    Refresh,
    /// Empty the clipboard.
    Clear,
}

/// The state of the window.
pub struct ClipboardState {
    host: ScreenToolsHost,
    session: u64,
    revision: u64,
    generation: u64,
    snapshot: Snapshot,
    selected: Option<usize>,
    preview: Option<Preview>,
}

impl ClipboardState {
    /// A window state over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            host,
            session: 0,
            revision: u64::MAX,
            generation: 0,
            snapshot: Snapshot {
                formats: Vec::new(),
                error: None,
            },
            selected: None,
            preview: None,
        }
    }

    /// Whether the tool is open.
    pub fn is_open(&self) -> bool {
        self.host
            .system()
            .is_some_and(|s| s.hub.is_open(SystemTool::Clipboard))
    }

    /// Reads the clipboard again when a session started or the hub changed.
    pub fn sync(&mut self) {
        // Without the system tools there is nothing to read
        let Some(system) = self.host.system() else {
            return;
        };
        let session = system.hub.session(SystemTool::Clipboard);
        let revision = system.hub.revision();
        // Nothing moved since the last read
        if session == self.session && revision == self.revision {
            return;
        }
        self.session = session;
        self.revision = revision;
        self.snapshot = system.clipboard.snapshot();
        self.generation += 1;
        // The first format is shown at once; an empty clipboard clears the preview
        self.choose(0);
    }

    /// Chooses the format at `index` and reads its preview.
    fn choose(&mut self, index: usize) {
        // Without the system tools there is nothing to read a preview from
        let Some(system) = self.host.system() else {
            // Keep the current choice as it is
            return;
        };
        // A missing format clears the choice
        let Some(format) = self.snapshot.formats.get(index) else {
            self.selected = None;
            self.preview = None;
            // Nothing is chosen, so there is no preview to read
            return;
        };
        self.selected = Some(index);
        self.preview = Some(system.clipboard.preview(format.id));
        self.generation += 1;
    }

    /// The chosen format.
    fn current(&self) -> Option<&ViewerFormat> {
        self.selected.and_then(|i| self.snapshot.formats.get(i))
    }

    /// The right side for the preview.
    fn body(&self) -> Body {
        // A read failure shows its reason before anything else
        if let Some(error) = &self.snapshot.error {
            return Body::Failure(error.clone());
        }
        // Each kind of preview has its own body
        match &self.preview {
            Some(Preview::Text(text)) => Body::Text(text.clone()),
            Some(Preview::Image { bytes, .. }) => Body::Image {
                bytes: bytes.clone(),
                generation: self.generation,
            },
            Some(Preview::Failed(reason)) => Body::Failure(reason.clone()),
            Some(Preview::Empty(_)) | None => Body::Empty,
        }
    }

    /// What to show.
    pub fn view(&self) -> ClipboardView {
        let current = self.current();
        ClipboardView {
            formats: self.snapshot.formats.iter().map(|f| (f.id, f.name)).collect(),
            selected: self.selected,
            title: current.map(|f| f.name),
            detail: current.map(|f| f.detail.clone()),
            unavailable: matches!(self.preview, Some(Preview::Empty(_) | Preview::Failed(_))),
            body: self.body(),
        }
    }

    /// Applies what the user did; the command to run, if any.
    pub fn apply(&mut self, action: ClipboardAction) -> Option<Call> {
        // Choosing and refreshing are local; Clear changes the clipboard through a command
        match action {
            ClipboardAction::Choose(index) => {
                self.choose(index);
                None
            }
            ClipboardAction::Refresh => {
                self.revision = u64::MAX;
                None
            }
            ClipboardAction::Clear => Some(Call::bare("tools_screen.clipboard_viewer.clear")),
        }
    }
}
