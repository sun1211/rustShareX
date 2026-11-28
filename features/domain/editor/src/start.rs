//! The start screen (S-ED-02) and the New image dialog (S-ED-03): drafts, the URL box and the error line.
//!
//! Original: `StartScreenDialogViewModel` and `NewImageDialogViewModel`. Ported from:
//! `$TS packages/ui-dom/src/editor/session/dialogs.tsx`. Pure state; the screens are in `ui::start`.
use crate::host::DownloadError;
use crate::session::{BlankImage, parse_hex};

/// The New image dialog's fields as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewImageDraft {
    /// Width text (1 to 10000).
    pub width: String,
    /// Height text (1 to 10000).
    pub height: String,
    /// Solid colour instead of transparent.
    pub solid: bool,
    /// The colour text of the solid background.
    pub color: String,
}

impl Default for NewImageDraft {
    fn default() -> Self {
        Self {
            width: "1920".to_owned(),
            height: "1080".to_owned(),
            solid: false,
            color: "#FFFFFFFF".to_owned(),
        }
    }
}

/// One side as a whole number from 1 to 10000.
fn side(text: &str) -> Option<f64> {
    // Only whole numbers in range are sizes
    let value: u32 = text.trim().parse().ok()?;
    (1..=10_000).contains(&value).then_some(f64::from(value))
}

impl NewImageDraft {
    /// The picture OK makes; `None` keeps OK disabled.
    #[must_use]
    pub fn blank(&self) -> Option<BlankImage> {
        let (width, height) = (side(&self.width)?, side(&self.height)?);
        // A solid background must be a readable colour; transparent ignores the text
        let background = if self.solid {
            parse_hex(&self.color)?;
            self.color.trim().to_owned()
        } else {
            "Transparent".to_owned()
        };
        Some(BlankImage {
            width,
            height,
            background,
        })
    }
}

/// True for an absolute http or https URL without spaces and with a host.
#[must_use]
pub fn valid_http_url(text: &str) -> bool {
    let url = text.trim();
    // The scheme decides what remains: a host must follow it
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && !url.contains(char::is_whitespace))
}

/// What the start screen's error line says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    /// "Failed to load image from clipboard."
    ClipboardFailed,
    /// "Clipboard does not contain an image."
    ClipboardEmpty,
    /// "The URL does not point to a valid image."
    UrlNotImage,
    /// "Please enter a valid HTTP or HTTPS URL."
    InvalidUrl,
    /// "Failed to download image: {0}"
    DownloadFailed(String),
    /// "The file no longer exists. {0}"
    FileMissing(String),
    /// "Failed to load image file. {0}"
    FileLoadFailed(String),
}

impl StartError {
    /// The message key in the editor catalog.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        // One key per error
        match self {
            Self::ClipboardFailed => "editor-start-error-clipboard",
            Self::ClipboardEmpty => "editor-start-error-clipboard-empty",
            Self::UrlNotImage => "editor-start-error-url-image",
            Self::InvalidUrl => "editor-start-error-url",
            Self::DownloadFailed(_) => "editor-start-error-download",
            Self::FileMissing(_) => "editor-start-error-missing",
            Self::FileLoadFailed(_) => "editor-start-error-load",
        }
    }

    /// The detail the message carries, empty when it has none.
    #[must_use]
    pub fn detail(&self) -> &str {
        // Only the download, missing-file and load errors name something
        match self {
            Self::DownloadFailed(d) | Self::FileMissing(d) | Self::FileLoadFailed(d) => d,
            Self::ClipboardFailed | Self::ClipboardEmpty | Self::UrlNotImage | Self::InvalidUrl => "",
        }
    }
}

/// The error of a failed download.
#[must_use]
pub fn error_for_download(error: &DownloadError) -> StartError {
    // Each host failure has its own line
    match error {
        DownloadError::InvalidUrl => StartError::InvalidUrl,
        DownloadError::NotAnImage => StartError::UrlNotImage,
        DownloadError::Failed(detail) => StartError::DownloadFailed(detail.clone()),
    }
}

/// The error of a recent file that did not open: gone, or present but not a readable picture.
#[must_use]
pub fn error_for_file(path: &str, exists: bool) -> StartError {
    // A file that is still there but fails to decode is a load error
    if exists {
        StartError::FileLoadFailed(path.to_owned())
    } else {
        StartError::FileMissing(path.to_owned())
    }
}

/// The inline URL box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UrlBox {
    /// The typed URL.
    pub text: String,
    /// A download is running (progress shows).
    pub busy: bool,
}

/// The start screen's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartScreen {
    /// The error line.
    pub error: Option<StartError>,
    /// The inline URL box, when open.
    pub url: Option<UrlBox>,
}

impl StartScreen {
    /// Shows the URL box, prefilled when the clipboard text is a URL.
    pub fn open_url_box(&mut self, clipboard_text: Option<&str>) {
        self.error = None;
        // Only a URL is worth prefilling
        let text = clipboard_text
            .filter(|t| valid_http_url(t))
            .map(|t| t.trim().to_owned())
            .unwrap_or_default();
        self.url = Some(UrlBox { text, busy: false });
    }

    /// Hides the URL box (Cancel).
    pub fn close_url_box(&mut self) {
        self.url = None;
    }

    /// Load: the URL to fetch, or `None` with the error line set when it is not an http(s) URL.
    pub fn begin_download(&mut self) -> Option<String> {
        let url = self.url.as_mut()?;
        // A bad URL never reaches the network
        if !valid_http_url(&url.text) {
            self.error = Some(StartError::InvalidUrl);
            return None;
        }
        url.busy = true;
        self.error = None;
        Some(url.text.trim().to_owned())
    }

    /// Shows an error; a running download ends.
    pub fn fail(&mut self, error: StartError) {
        // The box stays open so the URL can be corrected
        if let Some(url) = self.url.as_mut() {
            url.busy = false;
        }
        self.error = Some(error);
    }

    /// Clears the error line (the next action starts).
    pub fn clear_error(&mut self) {
        self.error = None;
    }
}
