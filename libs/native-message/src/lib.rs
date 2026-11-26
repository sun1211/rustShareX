//! Browser native-messaging host: framing, message validation, intent planning and host manifests.
//! Original: `NativeMessagingHost.Read/Write`, `NativeMessageInput`, `host-manifest-*.json`.
#![deny(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use serde_json::{Map, Value};

mod host;
mod input;

pub use host::{HostIo, run_host};
pub use input::{
    DecodedImage, ImageFormat, NativeMessagingDeps, NativeMessagingOutcome, decode_image_data_url,
    handle_native_messaging_input,
};

/// Larger messages are refused instead of buffered.
pub const MAX_NATIVE_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

/// Wraps a message in the browser's frame: 4-byte little-endian length plus UTF-8.
pub fn encode_native_frame(text: &str) -> Vec<u8> {
    let body = text.as_bytes();
    // A body beyond u32 cannot be framed; the cap keeps real messages far below it
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    let mut frame = Vec::with_capacity(body.len().saturating_add(4));
    // Length first, little-endian, then the body
    frame.extend_from_slice(&length.to_le_bytes());
    frame.extend_from_slice(body);
    frame
}

/// Result of reading the first frame out of the bytes received so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeFrame {
    /// A complete message and how many bytes it used.
    Message {
        /// The decoded UTF-8 body.
        text: String,
        /// Bytes used by prefix and body.
        consumed: usize,
    },
    /// More bytes are needed.
    Incomplete,
    /// The length is zero or too large.
    Invalid,
}

/// Reads the first frame out of the bytes received so far.
pub fn decode_native_frame(bytes: &[u8]) -> NativeFrame {
    // The length prefix has not fully arrived
    let Some(prefix) = bytes.get(..4).and_then(|p| <[u8; 4]>::try_from(p).ok()) else {
        return NativeFrame::Incomplete;
    };
    let length = usize::try_from(u32::from_le_bytes(prefix)).unwrap_or(usize::MAX);
    // Original: a zero length yields no input; absurd lengths are refused
    if length == 0 || length > MAX_NATIVE_MESSAGE_BYTES {
        return NativeFrame::Invalid;
    }
    // The length is capped above, so the sum cannot overflow
    let consumed = length.saturating_add(4);
    // The body has not fully arrived
    let Some(body) = bytes.get(4..consumed) else {
        return NativeFrame::Incomplete;
    };
    NativeFrame::Message {
        text: String::from_utf8_lossy(body).into_owned(),
        consumed,
    }
}

/// The action a browser extension asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeMessagingAction {
    /// No or unknown action.
    None,
    /// Upload a picture.
    UploadImage,
    /// Upload a video.
    UploadVideo,
    /// Upload audio.
    UploadAudio,
    /// Upload text.
    UploadText,
    /// Shorten a link.
    ShortenUrl,
}

impl NativeMessagingAction {
    /// The name the extension sends in `Action`.
    fn name(self) -> &'static str {
        // One name per action, as the original enum spells them
        match self {
            Self::None => "None",
            Self::UploadImage => "UploadImage",
            Self::UploadVideo => "UploadVideo",
            Self::UploadAudio => "UploadAudio",
            Self::UploadText => "UploadText",
            Self::ShortenUrl => "ShortenURL",
        }
    }
}

/// A validated browser message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeMessagingInput {
    /// What to do.
    pub action: NativeMessagingAction,
    /// The link, when sent.
    pub url: Option<String>,
    /// The text, when sent.
    pub text: Option<String>,
}

/// What the app does with a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeMessagingIntent {
    /// Upload the picture carried by a `data:` URL.
    UploadImageDataUrl {
        /// The `data:` URL.
        data_url: String,
    },
    /// Download the picture and upload it as an image task.
    UploadImageUrl {
        /// Where to download from.
        url: String,
        /// Run the image pipeline on it.
        process_image: bool,
    },
    /// Download the file and upload it as is.
    DownloadAndUpload {
        /// Where to download from.
        url: String,
    },
    /// Upload the text.
    UploadText {
        /// The text.
        text: String,
    },
    /// Shorten the link.
    ShortenUrl {
        /// The link.
        url: String,
    },
    /// Nothing to do.
    Ignore,
}

/// Validates the JSON: strings only, a known action (unknown becomes `None`).
pub fn parse_native_message(json: &Value) -> Option<NativeMessagingInput> {
    // Only a plain JSON object is a message (null, arrays and primitives are rejected)
    let object: &Map<String, Value> = json.as_object()?;
    // A non-string or missing action is None; known actions match case-insensitively
    let raw_action = object.get("Action").and_then(Value::as_str).unwrap_or("None");
    let action = [
        NativeMessagingAction::None,
        NativeMessagingAction::UploadImage,
        NativeMessagingAction::UploadVideo,
        NativeMessagingAction::UploadAudio,
        NativeMessagingAction::UploadText,
        NativeMessagingAction::ShortenUrl,
    ]
    .into_iter()
    .find(|a| a.name().eq_ignore_ascii_case(raw_action))
    .unwrap_or(NativeMessagingAction::None);
    // Only non-empty strings count as a value
    let text_of = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    };
    Some(NativeMessagingInput {
        action,
        url: text_of("URL"),
        text: text_of("Text"),
    })
}

/// Decides what to do with a message.
pub fn plan_native_message(
    input: &NativeMessagingInput,
    process_images_during_extension_upload: bool,
) -> NativeMessagingIntent {
    let url = input.url.as_deref();
    let text = input.text.as_deref();
    // One arm per action; a missing value means nothing to do
    match input.action {
        NativeMessagingAction::UploadImage => match url {
            None => NativeMessagingIntent::Ignore,
            // A data: URL carries the pixels
            Some(u) if u.starts_with("data:") => NativeMessagingIntent::UploadImageDataUrl {
                data_url: u.to_owned(),
            },
            // Otherwise the image is downloaded, as an image task or as a plain file
            Some(u) if process_images_during_extension_upload => NativeMessagingIntent::UploadImageUrl {
                url: u.to_owned(),
                process_image: true,
            },
            Some(u) => NativeMessagingIntent::DownloadAndUpload { url: u.to_owned() },
        },
        // Video and audio always download the URL
        NativeMessagingAction::UploadVideo | NativeMessagingAction::UploadAudio => match url {
            None => NativeMessagingIntent::Ignore,
            Some(u) => NativeMessagingIntent::DownloadAndUpload { url: u.to_owned() },
        },
        // Text uploads the text
        NativeMessagingAction::UploadText => match text {
            None => NativeMessagingIntent::Ignore,
            Some(t) => NativeMessagingIntent::UploadText { text: t.to_owned() },
        },
        // Shorten needs a URL
        NativeMessagingAction::ShortenUrl => match url {
            None => NativeMessagingIntent::Ignore,
            Some(u) => NativeMessagingIntent::ShortenUrl { url: u.to_owned() },
        },
        // Unknown action: a URL downloads and uploads, else text uploads
        NativeMessagingAction::None => match (url, text) {
            (Some(u), _) => NativeMessagingIntent::DownloadAndUpload { url: u.to_owned() },
            (None, Some(t)) => NativeMessagingIntent::UploadText { text: t.to_owned() },
            (None, None) => NativeMessagingIntent::Ignore,
        },
    }
}

/// Which browser family a host manifest is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeMessagingBrowser {
    /// Chrome and Edge.
    Chrome,
    /// Firefox.
    Firefox,
}

/// Original host names: Chrome / Edge use `com.getsharex.sharex`, Firefox `ShareX`.
pub fn native_host_name(browser: NativeMessagingBrowser) -> &'static str {
    // Chrome and Edge share one name, Firefox has its own
    match browser {
        NativeMessagingBrowser::Chrome => "com.getsharex.sharex",
        NativeMessagingBrowser::Firefox => "ShareX",
    }
}

/// The host manifest the browser reads.
pub fn native_host_manifest(
    browser: NativeMessagingBrowser,
    host_path: &str,
    extension_ids: &[&str],
) -> Value {
    let mut manifest = Map::new();
    manifest.insert("name".to_owned(), Value::from(native_host_name(browser)));
    manifest.insert("description".to_owned(), Value::from("ShareX"));
    manifest.insert("path".to_owned(), Value::from(host_path));
    manifest.insert("type".to_owned(), Value::from("stdio"));
    // Chrome lists allowed origins, Firefox allowed add-on ids
    match browser {
        NativeMessagingBrowser::Chrome => {
            let origins: Vec<Value> = extension_ids
                .iter()
                .map(|id| Value::from(format!("chrome-extension://{id}/")))
                .collect();
            manifest.insert("allowed_origins".to_owned(), Value::Array(origins));
        }
        NativeMessagingBrowser::Firefox => {
            let ids: Vec<Value> = extension_ids.iter().map(|id| Value::from(*id)).collect();
            manifest.insert("allowed_extensions".to_owned(), Value::Array(ids));
        }
    }
    Value::Object(manifest)
}

/// The command line that hands a received message to the running app.
pub fn native_input_arguments(temp_file: &str) -> Vec<String> {
    vec!["-NativeMessagingInput".to_owned(), temp_file.to_owned()]
}
