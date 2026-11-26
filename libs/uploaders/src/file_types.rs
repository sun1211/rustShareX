//! File kind by extension.
//!
//! Original: `FileHelpers.IsImageFile / IsTextFile / IsVideoFile`. Ported from: `$TS uploaders/file-types.ts`.

/// Video extensions.
pub const VIDEO_FILE_EXTENSIONS: [&str; 20] = [
    "mp4", "webm", "mkv", "avi", "vob", "ogv", "ogg", "mov", "qt", "wmv", "m4p", "m4v", "mpg", "mp2", "mpeg",
    "mpe", "mpv", "m2v", "flv", "f4v",
];

/// Original: `FileHelpers.ImageFileExtensions`.
pub const IMAGE_FILE_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "ico"];

/// Original: `FileHelpers.TextFileExtensions`.
pub const TEXT_FILE_EXTENSIONS: [&str; 30] = [
    "txt", "log", "nfo", "c", "cpp", "cc", "cxx", "h", "hpp", "hxx", "cs", "vb", "html", "htm", "xhtml",
    "xht", "xml", "css", "js", "php", "bat", "java", "lua", "py", "pl", "cfg", "ini", "dart", "go", "gohtml",
];

/// The text after the last dot of the last path segment, as written; empty when there is none.
pub(crate) fn raw_extension(file_name: &str) -> &str {
    // No dot: no extension
    let Some((_, tail)) = file_name.rsplit_once('.') else {
        return "";
    };
    // A separator after the dot means the dot belongs to a folder name
    if tail.contains(['/', '\\']) {
        return "";
    }
    tail
}

/// The text after the last dot, lower case; empty when there is none.
pub fn extension_of(file_name: &str) -> String {
    raw_extension(file_name).to_lowercase()
}

/// Whether the file name has a video extension.
pub fn is_video_file_name(file_name: &str) -> bool {
    VIDEO_FILE_EXTENSIONS.contains(&extension_of(file_name).as_str())
}

/// Whether the file name has an image extension.
pub fn is_image_file_name(file_name: &str) -> bool {
    IMAGE_FILE_EXTENSIONS.contains(&extension_of(file_name).as_str())
}

/// Whether the file name has a text extension.
pub fn is_text_file_name(file_name: &str) -> bool {
    TEXT_FILE_EXTENSIONS.contains(&extension_of(file_name).as_str())
}

/// Original: `Path.GetFileNameWithoutExtension`: the name up to its last dot (a leading dot is part of the name).
pub fn file_name_without_extension(file_name: &str) -> String {
    // The last path segment, split at either kind of separator
    let name = file_name.rsplit(['/', '\\']).next().unwrap_or("");
    // A dot after the first character starts the extension; none (or only a leading one) leaves the name whole
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.get(..dot).unwrap_or(name).to_owned(),
        _ => name.to_owned(),
    }
}
