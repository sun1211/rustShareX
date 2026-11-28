//! The editor's host services (F-ED-02, F-ED-03): save, save as, open, clipboard, print, pin, upload and the URL
//! download, over the `sx-platform` traits so the window never touches the OS.
//!
//! Original: `ImageEditorForm` save/open/print handlers. Ported from: `$TS apps/desktop/src/editor-host.ts`.
use crate::session::encode_editor_image;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::fs::FileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};
use sx_platform::print::{PrintSettings, Printer};
use sx_raster::RgbaImage;

/// Extensions the editor opens (the picture files of the original open dialog).
const PICTURE_EXTENSIONS: [&str; 10] = [
    "png", "jpg", "jpeg", "jpe", "jfif", "gif", "bmp", "tif", "tiff", "webp",
];

/// The pieces of the platform the host uses.
#[derive(Clone)]
pub struct EditorPlatform {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// Open and save pickers.
    pub dialogs: Arc<dyn Dialogs>,
    /// Clipboard.
    pub clipboard: Arc<dyn Clipboard>,
    /// Printing.
    pub printer: Arc<dyn Printer>,
    /// The URL download.
    pub http: Arc<dyn HttpClient>,
}

/// What the app answers for the host: the name pattern, pinning and the upload job.
pub trait EditorServices: Send + Sync {
    /// The path the screenshot name pattern gives a picture of this size (Screenshots folder + pattern).
    fn default_save_path(&self, width: u32, height: u32) -> String;
    /// Pins the picture to the screen; false when it could not be.
    fn pin(&self, image: &RgbaImage) -> bool;
    /// Starts the upload workflow for a PNG.
    fn upload(&self, png: &[u8]);
}

/// A picture the editor loaded and where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    /// The file it was read from; `None` for the clipboard bitmap or a download.
    pub path: Option<String>,
    /// The pixels.
    pub image: RgbaImage,
}

/// One save.
pub struct SaveRequest {
    /// What to write.
    pub image: RgbaImage,
    /// The file the picture belongs to, if known.
    pub path: Option<String>,
    /// Ask where to save even when the path is known.
    pub save_as: bool,
}

/// A host step that failed; the text is shown in the editor's notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostError(pub String);

/// Why the URL download did not give a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadError {
    /// Not an http or https URL.
    InvalidUrl,
    /// The answer was not a picture.
    NotAnImage,
    /// The request or its status failed.
    Failed(String),
}

/// The lower-case extension of a path or name, empty when there is none.
fn extension_of(path: &str) -> String {
    // The text after the last dot of the last path segment
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((_, ext)) => ext.to_ascii_lowercase(),
        None => String::new(),
    }
}

/// The format name of a path's extension; an unknown one reads as PNG.
#[must_use]
pub fn format_of_path(path: &str) -> &'static str {
    // Known extensions map to the original's format names
    match extension_of(path).as_str() {
        "jpg" | "jpeg" | "jpe" | "jfif" => "jpeg",
        "gif" => "gif",
        "bmp" => "bmp",
        "tif" | "tiff" => "tiff",
        "webp" => "webp",
        _ => "png",
    }
}

/// The encoder a save uses: only the formats the editor writes, everything else PNG.
#[must_use]
pub fn save_format_of_path(path: &str) -> &'static str {
    // The tiff and webp encoders are not offered by Save, so they fall back to PNG
    match format_of_path(path) {
        "jpeg" => "jpeg",
        "gif" => "gif",
        "bmp" => "bmp",
        _ => "png",
    }
}

/// True when the file name is a picture the editor opens (RF-24: nothing else is ever read).
#[must_use]
pub fn is_picture_path(path: &str) -> bool {
    PICTURE_EXTENSIONS.contains(&extension_of(path).as_str())
}

/// The folder and name of a path for a dialog's start.
fn split_path(path: &str) -> (Option<PathBuf>, Option<String>) {
    let p = Path::new(path);
    (
        p.parent().map(Path::to_path_buf),
        p.file_name().map(|n| n.to_string_lossy().into_owned()),
    )
}

/// The picture as the platform's image type.
fn to_contract(image: &RgbaImage) -> sx_contracts::image::RgbaImage {
    sx_contracts::image::RgbaImage {
        width: image.width(),
        height: image.height(),
        data: Arc::from(image.data()),
    }
}

/// The editor's host.
pub struct EditorHost {
    platform: EditorPlatform,
    services: Arc<dyn EditorServices>,
}

impl EditorHost {
    /// A host over `platform` and the app `services`.
    pub fn new(platform: EditorPlatform, services: Arc<dyn EditorServices>) -> Self {
        Self { platform, services }
    }

    /// Writes the picture. Save to a known path or the pattern path writes at once; Save as (or a cancelled-free
    /// first ask) shows the dialog. `Ok(None)` is a cancelled dialog and nothing is written.
    pub fn save_image(&self, request: &SaveRequest) -> Result<Option<String>, HostError> {
        let start = request.path.clone().unwrap_or_else(|| {
            self.services
                .default_save_path(request.image.width(), request.image.height())
        });
        // Save as asks where, starting at the file or the pattern path
        let target = if request.save_as {
            let (directory, file_name) = split_path(&start);
            let options = FileDialogOptions {
                title: "Save as".to_owned(),
                directory,
                extensions: ["png", "jpg", "gif", "bmp"].map(str::to_owned).to_vec(),
                file_name,
            };
            // The dialog result: a path, a cancel or a failure
            match self.platform.dialogs.save_file(&options) {
                Ok(Some(chosen)) => chosen.to_string_lossy().into_owned(),
                // A cancelled dialog writes nothing
                Ok(None) => return Ok(None),
                Err(e) => return Err(HostError(e.to_string())),
            }
        } else {
            start
        };
        // The extension decides the encoder
        let bytes = encode_editor_image(&request.image, save_format_of_path(&target))
            .map_err(|e| HostError(e.to_string()))?;
        self.platform
            .fs
            .write_atomic(Path::new(&target), &bytes, false)
            .map_err(|e| HostError(e.to_string()))?;
        Ok(Some(target))
    }

    /// Asks for a picture file and reads it; `None` when cancelled or unreadable.
    pub fn open_file(&self) -> Option<Opened> {
        let options = FileDialogOptions {
            title: "Open image".to_owned(),
            directory: None,
            extensions: PICTURE_EXTENSIONS.map(str::to_owned).to_vec(),
            file_name: None,
        };
        let chosen = self.platform.dialogs.open_files(&options).ok()?;
        // Only the first chosen file opens
        let first = chosen.first()?;
        self.read_file(&first.to_string_lossy())
    }

    /// Whether the file exists (tells a missing recent file from one that does not decode).
    pub fn file_exists(&self, path: &str) -> bool {
        self.platform.fs.stat(Path::new(path)).is_ok()
    }

    /// Reads one picture file; `None` for a missing file, a non-picture or garbage (RF-24).
    pub fn read_file(&self, path: &str) -> Option<Opened> {
        // A path that is not a picture name is never read
        if !is_picture_path(path) {
            return None;
        }
        let bytes = self.platform.fs.read(Path::new(path)).ok()?;
        let image = sx_codecs::decode_image(&bytes, true).ok()?;
        Some(Opened {
            path: Some(path.to_owned()),
            image,
        })
    }

    /// Puts the picture on the clipboard as a PNG.
    pub fn copy_image(&self, image: &RgbaImage) -> Result<(), HostError> {
        let png = encode_editor_image(image, "png").map_err(|e| HostError(e.to_string()))?;
        self.platform
            .clipboard
            .write_image(&png)
            .map_err(|e| HostError(e.to_string()))
    }

    /// The picture on the clipboard: a copied picture file first, then the bitmap.
    pub fn read_clipboard_image(&self) -> Option<Opened> {
        // The first copied file that is a readable picture wins over the bitmap
        let files = self.platform.clipboard.read_files().unwrap_or_default();
        // Try each file of the list until one is a picture
        for file in files {
            // Non-pictures and missing files are skipped
            if let Some(opened) = self.read_file(&file.to_string_lossy()) {
                return Some(opened);
            }
        }
        // A file list with nothing readable still falls through to the bitmap
        let encoded = self.platform.clipboard.read_image().ok()??;
        let image = sx_codecs::decode_image(&encoded.bytes, false).ok()?;
        Some(Opened { path: None, image })
    }

    /// The clipboard text, for prefilling the URL box.
    pub fn read_clipboard_text(&self) -> Option<String> {
        self.platform.clipboard.read_text().ok().flatten()
    }

    /// Prints the picture with the default printer.
    pub fn print_image(&self, image: &RgbaImage) -> Result<(), HostError> {
        let settings = PrintSettings {
            printer: None,
            copies: 1,
            landscape: image.width() > image.height(),
            fit_to_page: true,
        };
        self.platform
            .printer
            .print(&to_contract(image), &settings)
            .map_err(|e| HostError(e.to_string()))
    }

    /// Pins the picture to the screen.
    pub fn pin_image(&self, image: &RgbaImage) -> bool {
        self.services.pin(image)
    }

    /// Hands the picture to the upload workflow.
    pub fn upload_image(&self, image: &RgbaImage) -> Result<(), HostError> {
        let png = encode_editor_image(image, "png").map_err(|e| HostError(e.to_string()))?;
        self.services.upload(&png);
        Ok(())
    }

    /// Downloads a picture from an http or https URL.
    pub fn download_image(&self, url: &str) -> Result<Opened, DownloadError> {
        let url = url.trim();
        // Only absolute http(s) URLs are fetched
        if !(url.starts_with("http://") || url.starts_with("https://")) || url.contains(char::is_whitespace) {
            return Err(DownloadError::InvalidUrl);
        }
        let request = HttpRequest {
            method: "GET".to_owned(),
            url: url.to_owned(),
            follow_redirects: true,
            ..HttpRequest::default()
        };
        let response = self
            .platform
            .http
            .request(&request, &HttpOptions::default())
            .map_err(|e| DownloadError::Failed(e.to_string()))?;
        // A failing status is reported with its number
        if !(200..300).contains(&response.status) {
            return Err(DownloadError::Failed(format!(
                "Response status code does not indicate success: {}.",
                response.status
            )));
        }
        let image = sx_codecs::decode_image(&response.body, true).map_err(|_| DownloadError::NotAnImage)?;
        Ok(Opened { path: None, image })
    }
}
