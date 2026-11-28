//! The document lifecycle of one editor window: start screen, unsaved changes, the exit confirmation, blank pictures and
//! the encoder of Save as.
//!
//! Ported from `$TS packages/ui-dom/src/editor/session/{editor-session-window.tsx,dialogs.tsx}` and
//! `packages/ui-dom/src/editor/options/color-picker.tsx` (`parseHex`).

use sx_codecs::{CodecError, PrepareSettings, prepare_image};
use sx_editor_core::EditorCore;
use sx_raster::RgbaImage;

/// The smallest side of a blank picture.
const MIN_SIDE: f64 = 1.0;
/// The largest side of a blank picture.
const MAX_SIDE: f64 = 10_000.0;

/// What a new blank picture is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct BlankImage {
    /// Width in pixels (rounded and clamped).
    pub width: f64,
    /// Height in pixels (rounded and clamped).
    pub height: f64,
    /// `Transparent`, `#RRGGBB` or `#AARRGGBB`.
    pub background: String,
}

/// Parses `#RRGGBB`, `#AARRGGBB` (the `#` is optional) or `Transparent` into `[r, g, b, a]`; `None` for anything else.
#[must_use]
pub fn parse_hex(text: &str) -> Option<[u8; 4]> {
    let value = text.trim();
    // The original's keyword for no colour
    if value.eq_ignore_ascii_case("transparent") {
        return Some([0, 0, 0, 0]);
    }
    let hex = value.strip_prefix('#').unwrap_or(value);
    // Only 6 or 8 hex digits are colours; unreadable values draw nothing
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    // #AARRGGBB carries the alpha first
    if hex.len() == 8 {
        return Some([byte(2)?, byte(4)?, byte(6)?, byte(0)?]);
    }
    Some([byte(0)?, byte(2)?, byte(4)?, 255])
}

/// A blank picture: transparent, or filled with the given colour; the size is clamped to 1..=10000.
#[must_use]
#[allow(clippy::expect_used)] // the 1x1 fallback is a constant valid buffer
pub fn make_blank_image(spec: &BlankImage) -> RgbaImage {
    let side = |value: f64| value.round().clamp(MIN_SIDE, MAX_SIDE) as u32;
    let (width, height) = (side(spec.width), side(spec.height));
    // Only a readable colour fills the picture
    let pixel = if spec.background == "Transparent" {
        None
    } else {
        parse_hex(&spec.background)
    };
    // A solid background fills every pixel; a transparent (or unreadable) one stays all zero
    let color = pixel.unwrap_or([0; 4]);
    let data: Vec<u8> = (0..width * height).flat_map(|_| color).collect();
    // The buffer is exactly width x height x 4 bytes
    // Cannot fail for an exact buffer; a 1x1 pixel keeps the editor usable otherwise
    RgbaImage::new(width, height, data)
        .or_else(|_| RgbaImage::new(1, 1, vec![0; 4]))
        .expect("a 1x1 RGBA buffer is valid")
}

/// Format of a save from the path's extension; PNG when there is no path yet.
#[must_use]
pub fn save_format_of(path: Option<&str>) -> &'static str {
    let extension = path
        .and_then(|p| p.rsplit('.').next())
        .map(str::to_ascii_lowercase);
    // JPEG files are written as JPEG, everything else as PNG
    match extension.as_deref() {
        Some("jpg" | "jpeg") => "jpeg",
        _ => "png",
    }
}

/// Encodes the picture for Save as: the pipeline's encoder with the format forced and auto-JPEG off, so an unknown name is PNG.
pub fn encode_editor_image(image: &RgbaImage, format: &str) -> Result<Vec<u8>, CodecError> {
    let settings = PrepareSettings {
        image_format: format.to_owned(),
        auto_use_jpeg: false,
        ..PrepareSettings::default()
    };
    prepare_image(image, &settings).map(|prepared| prepared.bytes)
}

/// The screen of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// S-ED-02: open a file, the clipboard, a URL or a new picture.
    Start,
    /// S-ED-01: the editor.
    Editor,
}

/// What Cancel does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelStep {
    /// Leave now.
    Finish,
    /// Show the exit confirmation (S-ED-04) first.
    AskExit,
}

/// The answer to the exit confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitAnswer {
    /// Stay in the editor.
    Cancel,
    /// Leave without the changes.
    No,
    /// Leave with the changes (save them, or continue the task with them).
    Yes,
}

/// What an answer leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitStep {
    /// The dialog closes and the editor stays.
    Stay,
    /// The window closes; `keep_changes` says whether the edits are kept.
    Close {
        /// Save the edits (standalone) or continue the task with them.
        keep_changes: bool,
    },
}

/// The state of one document: which screen, and whether the picture has unsaved changes.
#[derive(Clone, Copy, Debug)]
pub struct DocumentSession {
    screen: Screen,
    clean: bool,
}

impl DocumentSession {
    /// A session; a task session always has its picture, a standalone one starts at the start screen.
    #[must_use]
    pub const fn new(task_mode: bool) -> Self {
        // A task session always has its picture
        Self {
            // Task mode starts on the picture, otherwise on the start screen
            screen: if task_mode { Screen::Editor } else { Screen::Start },
            clean: true,
        }
    }

    /// The screen.
    #[must_use]
    pub const fn screen(&self) -> Screen {
        self.screen
    }

    /// A picture was loaded: the editor opens and the picture is clean.
    pub const fn picture_loaded(&mut self) {
        self.screen = Screen::Editor;
        self.clean = true;
    }

    /// The picture was saved or copied out: nothing is unsaved.
    pub const fn mark_saved(&mut self) {
        self.clean = true;
    }

    /// The editor changed the picture.
    pub const fn on_changed(&mut self) {
        self.clean = false;
    }

    /// There are changes worth asking about.
    #[must_use]
    pub fn is_dirty(&self, core: &EditorCore) -> bool {
        !self.clean && core.can_undo()
    }

    /// Cancel or close: asks first only with unsaved changes and the confirmation switched on.
    #[must_use]
    pub fn request_cancel(&self, core: &EditorCore, show_exit_confirmation: bool) -> CancelStep {
        // Ask only when something would be lost and the user wants to be asked
        if self.is_dirty(core) && show_exit_confirmation {
            CancelStep::AskExit
        } else {
            CancelStep::Finish
        }
    }

    /// What an answer of the exit confirmation leads to.
    #[must_use]
    pub const fn answer_exit(answer: ExitAnswer) -> ExitStep {
        match answer {
            ExitAnswer::Cancel => ExitStep::Stay,
            ExitAnswer::No => ExitStep::Close { keep_changes: false },
            ExitAnswer::Yes => ExitStep::Close { keep_changes: true },
        }
    }
}
