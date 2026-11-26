//! File extension → MIME type for uploads and the clipboard.
//!
//! Original: `HelpersLib/Helpers/MimeTypes.cs`. Ported from: `$TS packages/core/src/formats/http/content-types.ts`.

/// The type for unknown extensions.
pub const DEFAULT_MIME_TYPE: &str = "application/octet-stream";

/// Extension (lower case) → MIME type: the entries the uploaders and clipboard rely on.
const TABLE: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("bmp", "image/bmp"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("webp", "image/webp"),
    ("ico", "image/x-icon"),
    ("svg", "image/svg+xml"),
    ("avif", "image/avif"),
    ("heic", "image/heic"),
    ("mp4", "video/mp4"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("avi", "video/x-msvideo"),
    ("mov", "video/quicktime"),
    ("wmv", "video/x-ms-wmv"),
    ("mp3", "audio/mpeg"),
    ("wav", "audio/wav"),
    ("ogg", "audio/ogg"),
    ("flac", "audio/flac"),
    ("m4a", "audio/mp4"),
    ("txt", "text/plain"),
    ("html", "text/html"),
    ("htm", "text/html"),
    ("css", "text/css"),
    ("js", "text/javascript"),
    ("json", "application/json"),
    ("xml", "application/xml"),
    ("csv", "text/csv"),
    ("md", "text/markdown"),
    ("log", "text/plain"),
    ("pdf", "application/pdf"),
    ("zip", "application/zip"),
    ("gz", "application/gzip"),
    ("tar", "application/x-tar"),
    ("7z", "application/x-7z-compressed"),
    ("rar", "application/vnd.rar"),
    ("exe", "application/x-msdownload"),
    ("doc", "application/msword"),
    ("xls", "application/vnd.ms-excel"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
];

/// The MIME type of a file name or bare extension; [`DEFAULT_MIME_TYPE`] when unknown.
pub fn get_mime_type(file_name_or_extension: &str) -> &'static str {
    // The extension is what follows the last dot (or the whole text without a dot), compared in lower case
    let ext = file_name_or_extension
        .rsplit_once('.')
        .map_or(file_name_or_extension, |(_, ext)| ext)
        .to_lowercase();
    TABLE
        .iter()
        .find(|(known, _)| *known == ext)
        .map_or(DEFAULT_MIME_TYPE, |(_, mime)| mime)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn maps_mime_types() {
        // Ported: formats-http.test.ts "maps mime types"
        assert_eq!(get_mime_type("shot.PNG"), "image/png");
        assert_eq!(get_mime_type("x.unknown"), "application/octet-stream");
        // Edge: bare extension, empty, trailing dot, dotted directory
        assert_eq!(get_mime_type("mp4"), "video/mp4");
        assert_eq!(get_mime_type(""), DEFAULT_MIME_TYPE);
        assert_eq!(get_mime_type("name."), DEFAULT_MIME_TYPE);
        assert_eq!(get_mime_type("a.b/c"), DEFAULT_MIME_TYPE);
    }
}
