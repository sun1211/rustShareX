//! Pure rules of the task actions (open, copy, link formats). The commands run the effects.
//!
//! Original: `TaskHelpers`, `TaskThumbnailPanel` context menu actions. Ported from: `$TS packages/core/src/services/
//! task-actions-service.ts` (`LINK_FORMATS`, `copyTexts`).

use crate::model::TaskRecord;
use sx_tokens::{
    FORUM_IMAGE, FORUM_LINK, FORUM_LINKED_IMAGE, HTML_IMAGE, HTML_LINK, HTML_LINKED_IMAGE, MARKDOWN_IMAGE,
    MARKDOWN_LINK, MARKDOWN_LINKED_IMAGE, UploadInfoInput, UploadResult, format_upload_info,
};

/// Image extensions of an image URL (original: `FileHelpers.IsImageFile`).
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "bmp", "webp"];

/// True when `url` ends in an image extension (query and fragment ignored).
pub fn is_image_url(url: &str) -> bool {
    // Cut the query and fragment first.
    let path = url.split(['?', '#']).next().unwrap_or("");
    // The extension is what follows the last dot of the last segment.
    let last = path.rsplit('/').next().unwrap_or("");
    // Only a known extension marks an image.
    match last.rsplit_once('.') {
        Some((_, ext)) => IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}

/// The text of a link-format action for `rec`; `None` when the action does not apply.
pub fn link_text(action: &str, rec: &TaskRecord) -> Option<String> {
    // Pattern and what it needs: an image URL, a thumbnail URL.
    let (pattern, needs_image, needs_thumb) = match action {
        "copy-html-link" => (HTML_LINK, false, false),
        "copy-html-image" => (HTML_IMAGE, true, false),
        "copy-html-linked-image" => (HTML_LINKED_IMAGE, true, true),
        "copy-forum-link" => (FORUM_LINK, false, false),
        "copy-forum-image" => (FORUM_IMAGE, true, false),
        "copy-forum-linked-image" => (FORUM_LINKED_IMAGE, true, true),
        "copy-markdown-link" => (MARKDOWN_LINK, false, false),
        "copy-markdown-image" => (MARKDOWN_IMAGE, true, false),
        "copy-markdown-linked-image" => (MARKDOWN_LINKED_IMAGE, true, true),
        // Unknown actions are not link formats.
        _ => return None,
    };
    let url = rec.result.url.as_deref().filter(|u| !u.is_empty())?;
    // An image format needs an image URL.
    if needs_image && !is_image_url(url) {
        return None;
    }
    // A linked image needs a thumbnail URL.
    if needs_thumb && rec.result.thumbnail_url.as_deref().is_none_or(str::is_empty) {
        return None;
    }
    let info = UploadInfoInput {
        result: Some(UploadResult {
            url: rec.result.url.clone(),
            shortened_url: rec.result.shortened_url.clone(),
            thumbnail_url: rec.result.thumbnail_url.clone(),
            deletion_url: rec.result.deletion_url.clone(),
        }),
        ..UploadInfoInput::default()
    };
    Some(format_upload_info(pattern, &info))
}

/// The file name without its extension.
pub fn without_extension(name: &str) -> &str {
    match name.rsplit_once('.') {
        // A leading dot is a hidden file, not an extension.
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

/// The last path segment (either separator).
pub fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The folder part of a path.
pub fn dir_name(path: &str) -> &str {
    match path.rsplit_once(['/', '\\']) {
        Some(("", _)) => "/",
        Some((dir, _)) => dir,
        None => "",
    }
}

/// Joins texts one per line with CRLF, as the original's `CopyTexts` does.
pub fn join_lines(texts: &[String]) -> String {
    texts.join("\r\n")
}
