//! What the text on the clipboard becomes: the decision of the `ClipboardUpload` job, free of effects (the command in the
//! parent module starts the task this names).
//!
//! Original: `UploadManager.ProcessTextUpload`. Ported from: `$TS upload-tasks-service.ts` `processText` (a URL is
//! downloaded, shortened or shared by the task's settings; a folder path is indexed; anything else is uploaded as text).

use serde_json::Value;
use sx_name_pattern::is_valid_url;

/// The longest folder path the clipboard upload indexes (original: `text.Length <= 260`, in UTF-16 units like `$TS`).
const MAX_FOLDER_PATH: usize = 260;

/// The members of the task settings' `UploadSettings` the decision reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipboardTextSettings {
    /// `ClipboardUploadURLContents`: a URL is downloaded and the file behind it uploaded.
    pub url_contents: bool,
    /// `ClipboardUploadShortenURL`: a URL is shortened.
    pub shorten_url: bool,
    /// `ClipboardUploadShareURL`: a URL is shared with the URL sharing service.
    pub share_url: bool,
    /// `ClipboardUploadAutoIndexFolder`: the path of a folder is indexed.
    pub auto_index_folder: bool,
}

impl ClipboardTextSettings {
    /// The members of `task_settings` (the document's spelling: `UploadSettings.ClipboardUploadShareURL`, ...); a member
    /// that is missing or not a switch is off, which is the original's default of all four.
    pub fn from_task_settings(task_settings: &Value) -> Self {
        // One switch of the upload settings, off when absent
        let switch = |name: &str| {
            task_settings
                .get("UploadSettings")
                .and_then(|upload| upload.get(name))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        Self {
            url_contents: switch("ClipboardUploadURLContents"),
            shorten_url: switch("ClipboardUploadShortenURL"),
            share_url: switch("ClipboardUploadShareURL"),
            auto_index_folder: switch("ClipboardUploadAutoIndexFolder"),
        }
    }
}

/// The task the clipboard text starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAction {
    /// Download the URL and upload the file (`DownloadAndUploadFile`).
    DownloadUrl,
    /// Shorten the URL (`ShortenURL`).
    ShortenUrl,
    /// Share the URL with the URL sharing service (`ShareURL`).
    ShareUrl,
    /// Index the folder and upload the index (`IndexFolder`).
    IndexFolder,
    /// Upload the text itself (`UploadText`).
    UploadText,
}

/// What `text` (not empty) becomes under `settings`; `is_folder` tells whether a path is an existing folder.
pub fn text_action(
    text: &str,
    settings: &ClipboardTextSettings,
    is_folder: &dyn Fn(&str) -> bool,
) -> TextAction {
    // 1. A valid URL (the trimmed text) takes the first of contents, shorten and share that is on, in that order
    if is_valid_url(text.trim()) {
        // Contents first
        if settings.url_contents {
            return TextAction::DownloadUrl;
        }
        // Then shorten
        if settings.shorten_url {
            return TextAction::ShortenUrl;
        }
        // Then share
        if settings.share_url {
            return TextAction::ShareUrl;
        }
    }
    // 2. A URL with none of the three on, or any other text, is a folder to index when asked and the path is one
    // (the untrimmed text is the path, as in the original)
    if settings.auto_index_folder && text.encode_utf16().count() <= MAX_FOLDER_PATH && is_folder(text) {
        return TextAction::IndexFolder;
    }
    // 3. Everything else is uploaded as text
    TextAction::UploadText
}

/// `text` inside the job's `TextCustom` wrapper: every `%input` of the wrapper becomes the text, HTML-encoded when
/// `TextCustomEncodeInput` is on; without a wrapper the text is unchanged.
///
/// Original: `UploadManager.UploadText` with `allowCustomText`. Ported from: `$TS upload-tasks-service.ts` `uploadText`.
pub fn wrap_custom_text(text: &str, task_settings: &Value) -> String {
    let advanced = task_settings.get("AdvancedSettings");
    // The wrapper; a missing or empty one leaves the text as it is
    let custom = advanced
        .and_then(|a| a.get("TextCustom"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    // Without a wrapper the text goes as it is
    if custom.is_empty() {
        // Nothing to wrap
        return text.to_owned();
    }
    // Only an explicit switch encodes (`$TS` reads `textCustomEncodeInput === true`)
    let encode = advanced
        .and_then(|a| a.get("TextCustomEncodeInput"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // The encoded text takes the placeholder's place when the switch is on
    let input = if encode {
        html_encode(text)
    } else {
        text.to_owned()
    };
    custom.replace("%input", &input)
}

/// HTML-encodes like the original (`HttpUtility.HtmlEncode`, then every character above 127 as `&#n;`).
fn html_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // One character at a time: the specials first, then the non-ASCII as numeric references
    for c in text.chars() {
        // One arm per special character
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            // Everything above ASCII becomes its code point
            c if u32::from(c) > 127 => out.push_str(&format!("&#{};", u32::from(c))),
            c => out.push(c),
        }
    }
    out
}
