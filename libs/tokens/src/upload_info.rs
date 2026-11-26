//! Upload-info tokens. Original: `UploadInfoParser.Parse`, applied after the name-pattern pass.

/// Original: `UploadResult` (the URL fields an uploader returned).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadResult {
    /// `$url`.
    pub url: Option<String>,
    /// `$shorturl`.
    pub shortened_url: Option<String>,
    /// `$thumbnailurl`.
    pub thumbnail_url: Option<String>,
    /// `$deletionurl`.
    pub deletion_url: Option<String>,
}

/// Everything the upload-info tokens can read; a missing value leaves its token untouched or empty as in the original.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadInfoInput {
    /// The uploader's result; without one the URL tokens stay as written.
    pub result: Option<UploadResult>,
    /// File name of the uploaded file.
    pub file_name: Option<String>,
    /// Full local path of the uploaded file.
    pub file_path: Option<String>,
    /// Full local path of the thumbnail file.
    pub thumbnail_file_path: Option<String>,
    /// Upload duration in milliseconds, when measured.
    pub upload_duration_ms: Option<u64>,
}

/// `<a href="$url">$url</a>`.
pub const HTML_LINK: &str = "<a href=\"$url\">$url</a>";
/// `<img src="$url">`.
pub const HTML_IMAGE: &str = "<img src=\"$url\">";
/// Image linking to the full URL.
pub const HTML_LINKED_IMAGE: &str = "<a href=\"$url\"><img src=\"$thumbnailurl\"></a>";
/// BBCode link.
pub const FORUM_LINK: &str = "[url]$url[/url]";
/// BBCode image.
pub const FORUM_IMAGE: &str = "[img]$url[/img]";
/// BBCode thumbnail linking to the full URL.
pub const FORUM_LINKED_IMAGE: &str = "[url=$url][img]$thumbnailurl[/img][/url]";
/// Wiki image.
pub const WIKI_IMAGE: &str = "[$url]";
/// Wiki thumbnail linking to the full URL.
pub const WIKI_LINKED_IMAGE: &str = "[$url $thumbnailurl]";
/// Markdown link.
pub const MARKDOWN_LINK: &str = "[$url]($url)";
/// Markdown image.
pub const MARKDOWN_IMAGE: &str = "![]($url)";
/// Markdown thumbnail linking to the full URL.
pub const MARKDOWN_LINKED_IMAGE: &str = "[![]($thumbnailurl)]($url)";

/// Index of the last `/` or `\` (either separator, whatever the OS), if any.
fn last_separator(path: &str) -> Option<usize> {
    // Windows and POSIX paths both occur in saved history, so accept both separators
    path.rfind(['/', '\\'])
}

/// The part after the last separator.
fn base_name(path: &str) -> &str {
    // No separator: the whole text is the name; otherwise everything after it (separators are 1 byte)
    match last_separator(path) {
        Some(at) => &path[at + 1..],
        None => path,
    }
}

/// The folder part of a path; a root-only path keeps its root and a bare name has no folder.
fn dir_name(path: &str) -> &str {
    match last_separator(path) {
        // A bare name has no folder
        None => "",
        // "/x" keeps its root separator
        Some(0) => &path[..1],
        // Otherwise cut before the last separator
        Some(at) => &path[..at],
    }
}

/// The name without its last extension; a leading dot is not an extension.
fn without_extension(name: &str) -> &str {
    let base = base_name(name);
    // Only a dot after the first character starts an extension (".gitignore" keeps its name)
    match base.rfind('.') {
        Some(dot) if dot > 0 => &base[..dot],
        _ => base,
    }
}

/// `derive(value)`, or empty when the value is empty (an empty path has no folder, name or stem).
fn derive(value: &str, derive: impl Fn(&str) -> &str) -> &str {
    // Empty input gives empty output
    if value.is_empty() { "" } else { derive(value) }
}

/// `UploadResult.ToString()` plus the file-path fallback: shortened URL, else URL, else the file path.
fn result_text(info: &UploadInfoInput, result: &UploadResult) -> String {
    let short = result.shortened_url.as_deref().unwrap_or("");
    // The shortened URL wins when it is not empty
    let text = if short.is_empty() {
        result.url.as_deref().unwrap_or("")
    } else {
        short
    };
    // An empty result falls back to the file path so a URL-less upload still copies something useful
    if text.is_empty() {
        info.file_path.clone().unwrap_or_default()
    } else {
        text.to_string()
    }
}

/// Replace every upload-info token of `pattern` (already through the name parser). Tokens are replaced one after
/// the other, in the original's order, so longer names come before the names they contain.
pub fn format_upload_info(pattern: &str, info: &UploadInfoInput) -> String {
    // Nothing to replace in an empty pattern
    if pattern.is_empty() {
        return String::new();
    }
    let mut out = pattern.to_string();
    // 1. URL tokens, only when the task produced a result
    if let Some(result) = &info.result {
        out = out.replace("$result", &result_text(info, result));
        out = out.replace("$url", result.url.as_deref().unwrap_or(""));
        out = out.replace("$shorturl", result.shortened_url.as_deref().unwrap_or(""));
        out = out.replace("$thumbnailurl", result.thumbnail_url.as_deref().unwrap_or(""));
        out = out.replace("$deletionurl", result.deletion_url.as_deref().unwrap_or(""));
    }
    // 2. File tokens; `$filenamenoext` before `$filename`, `$thumbnailfilenamenoext` before `$thumbnailfilename`
    let file_name = info.file_name.as_deref().unwrap_or("");
    let file_path = info.file_path.as_deref().unwrap_or("");
    let thumb = info.thumbnail_file_path.as_deref().unwrap_or("");
    out = out.replace("$filenamenoext", derive(file_name, without_extension));
    out = out.replace("$filename", file_name);
    out = out.replace("$filepath", file_path);
    out = out.replace("$folderpath", derive(file_path, dir_name));
    out = out.replace("$foldername", derive(file_path, |p| base_name(dir_name(p))));
    out = out.replace(
        "$thumbnailfilenamenoext",
        derive(thumb, |p| without_extension(base_name(p))),
    );
    out = out.replace("$thumbnailfilename", derive(thumb, base_name));
    // 3. Upload time in milliseconds, when the task measured it
    if let Some(ms) = info.upload_duration_ms {
        out = out.replace("$uploadtime", &ms.to_string());
    }
    out
}
