//! The clipboard viewer: what the clipboard holds as formats, and the preview of one.
//!
//! Original: `ClipboardViewerViewModel`. Ported from: `$TS packages/core/src/services/clipboard-viewer-service.ts`.

use std::sync::Arc;
use sx_platform::clipboard::Clipboard;

/// The text of an empty clipboard.
const EMPTY: &str = "The clipboard is empty";

/// One format on the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerFormat {
    /// `text`, `image` or `files`.
    pub id: &'static str,
    /// The name in the list.
    pub name: &'static str,
    /// "Text / 12 characters", "Image / 640 × 480 px", "Files / 3 files".
    pub detail: String,
}

/// What a read found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The formats present.
    pub formats: Vec<ViewerFormat>,
    /// "Unable to read the clipboard\n{0}" when reading failed.
    pub error: Option<String>,
}

/// The preview of one format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    /// Text to show read-only.
    Text(String),
    /// A picture.
    Image {
        /// The encoded bytes.
        bytes: Arc<[u8]>,
        /// Width when known.
        width: Option<u32>,
        /// Height when known.
        height: Option<u32>,
    },
    /// Nothing there; the text says why.
    Empty(String),
    /// Reading failed; the text says why.
    Failed(String),
}

/// The size of a PNG from its header; `None` for any other encoding.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    // The signature, then the IHDR chunk with the width and the height
    let header = bytes.get(..24)?;
    // Any other signature is not a PNG, so its size is unknown
    if header.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let width = u32::from_be_bytes(header.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(header.get(20..24)?.try_into().ok()?);
    Some((width, height))
}

/// The clipboard viewer over the platform clipboard.
#[derive(Clone)]
pub struct ClipboardViewerService {
    clipboard: Arc<dyn Clipboard>,
}

impl ClipboardViewerService {
    /// A viewer over `clipboard`.
    pub fn new(clipboard: Arc<dyn Clipboard>) -> Self {
        Self { clipboard }
    }

    /// Reads the formats present.
    pub fn snapshot(&self) -> Snapshot {
        match self.read_formats() {
            Ok(formats) => Snapshot { formats, error: None },
            // Another program may hold the clipboard; the window shows the reason
            Err(e) => Snapshot {
                formats: Vec::new(),
                error: Some(format!("Unable to read the clipboard\n{e}")),
            },
        }
    }

    /// The formats present, or the platform's error text.
    fn read_formats(&self) -> Result<Vec<ViewerFormat>, String> {
        let mut formats = Vec::new();
        let text = self.clipboard.read_text().map_err(|e| e.to_string())?;
        // Non-empty text is the Text format
        if let Some(t) = text.filter(|t| !t.is_empty()) {
            formats.push(ViewerFormat {
                id: "text",
                name: "Text",
                detail: format!("Text / {} characters", t.chars().count()),
            });
        }
        let image = self.clipboard.read_image().map_err(|e| e.to_string())?;
        // An image shows its size when it can be read
        if let Some(image) = image {
            // Only PNG headers are read; any other encoding shows the bare name
            let detail = match png_size(&image.bytes) {
                Some((w, h)) => format!("Image / {w} × {h} px"),
                None => "Image".to_owned(),
            };
            formats.push(ViewerFormat {
                id: "image",
                name: "Image",
                detail,
            });
        }
        let files = self.clipboard.read_files().map_err(|e| e.to_string())?;
        // Files are listed by count
        if !files.is_empty() {
            let plural = if files.len() == 1 { "" } else { "s" };
            formats.push(ViewerFormat {
                id: "files",
                name: "Files",
                detail: format!("Files / {} file{plural}", files.len()),
            });
        }
        Ok(formats)
    }

    /// The preview of one format.
    pub fn preview(&self, id: &str) -> Preview {
        match self.read_preview(id) {
            Ok(preview) => preview,
            // Reading can fail between the snapshot and the preview
            Err(e) => Preview::Failed(format!("Unable to read the clipboard\n{e}")),
        }
    }

    /// The preview, or the platform's error text.
    fn read_preview(&self, id: &str) -> Result<Preview, String> {
        // Each format reads its own kind; an unknown id is an empty one
        match id {
            "text" => {
                let text = self.clipboard.read_text().map_err(|e| e.to_string())?;
                Ok(text
                    .filter(|t| !t.is_empty())
                    .map_or_else(|| Preview::Empty(EMPTY.to_owned()), Preview::Text))
            }
            "image" => {
                let image = self.clipboard.read_image().map_err(|e| e.to_string())?;
                Ok(image.map_or_else(
                    || Preview::Empty(EMPTY.to_owned()),
                    |i| {
                        let size = png_size(&i.bytes);
                        Preview::Image {
                            bytes: i.bytes,
                            width: size.map(|s| s.0),
                            height: size.map(|s| s.1),
                        }
                    },
                ))
            }
            "files" => {
                let files = self.clipboard.read_files().map_err(|e| e.to_string())?;
                // No files is an empty clipboard; otherwise the paths are the text
                if files.is_empty() {
                    return Ok(Preview::Empty(EMPTY.to_owned()));
                }
                let lines: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
                Ok(Preview::Text(lines.join("\n")))
            }
            _ => Ok(Preview::Empty(EMPTY.to_owned())),
        }
    }

    /// Puts text on the clipboard (Copy all of the inspect and network windows); `false` when it was refused.
    pub fn copy_text(&self, text: &str) -> bool {
        self.clipboard.write_text(text).is_ok()
    }

    /// Empties the clipboard; a failure is ignored (the next snapshot shows what is left).
    pub fn clear(&self) {
        let _ = self.clipboard.clear();
    }
}
