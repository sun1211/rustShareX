//! The app side of a browser message (Original: `TaskHelpers.HandleNativeMessagingInput`, flow 18 §2).
//!
//! Ported from `$TS packages/core/src/services/native-messaging-service.ts`.
use crate::{NativeMessagingIntent, parse_native_message, plan_native_message};
// Arithmetic here is on bounded indexes and uses `%`, which cannot overflow for a non-zero divisor

/// Picture formats a `data:image/<type>;base64,` URL can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    /// `image/png`.
    Png,
    /// `image/jpeg` and its `image/jpg` alias.
    Jpeg,
    /// `image/gif`.
    Gif,
    /// `image/bmp`.
    Bmp,
    /// `image/webp`.
    Webp,
    /// `image/tiff`.
    Tiff,
}

/// A picture decoded from a data URL or downloaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedImage {
    /// The encoded picture bytes.
    pub bytes: Vec<u8>,
    /// Their format.
    pub format: ImageFormat,
}

/// What happened to one message file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeMessagingOutcome {
    /// An upload, download or shorten was started.
    Handled,
    /// A valid message with nothing to do, or whose picture could not be read.
    Ignored,
    /// The file was missing, not JSON, or not a message object.
    Unreadable,
}

/// Everything the handler needs from the app; the caller supplies the real effects.
pub trait NativeMessagingDeps {
    /// Reads the temp file; `None` when it is missing.
    fn read_file(&mut self, path: &str) -> Option<Vec<u8>>;
    /// Deletes the temp file.
    fn delete_file(&mut self, path: &str);
    /// `TaskSettings.AdvancedSettings.ProcessImagesDuringExtensionUpload`.
    fn process_images(&self) -> bool;
    /// Uploads the text.
    fn upload_text(&mut self, text: &str);
    /// Downloads a file and, when `upload` is set, uploads it.
    fn download_file(&mut self, url: &str, upload: bool);
    /// Shortens the link.
    fn shorten_url(&mut self, url: &str);
    /// Runs a picture through the image pipeline.
    fn run_image_task(&mut self, image: DecodedImage);
    /// Downloads a URL's bytes; `None` when it fails.
    fn download_bytes(&mut self, url: &str) -> Option<Vec<u8>>;
    /// The action-completed sound.
    fn play_sound(&mut self);
}

/// Decodes `data:image/<type>;base64,<data>`; `None` for anything else.
pub fn decode_image_data_url(data_url: &str) -> Option<DecodedImage> {
    // The scheme and media-type prefix match case-insensitively; anything else is not an image data URL
    let (head, payload) = data_url.split_once(',')?;
    let head = head.to_ascii_lowercase();
    let kind = head.strip_prefix("data:image/")?.strip_suffix(";base64")?;
    // Unknown image types cannot be handled
    let format = match kind {
        "png" => ImageFormat::Png,
        "jpeg" | "jpg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "bmp" => ImageFormat::Bmp,
        "webp" => ImageFormat::Webp,
        "tiff" => ImageFormat::Tiff,
        // Anything but a known image type is no image
        _ => return None,
    };
    Some(DecodedImage {
        bytes: decode_base64(payload)?,
        format,
    })
}

/// Value of one base64 alphabet character.
fn base64_value(c: u8) -> Option<u32> {
    // Standard alphabet: A-Z, a-z, 0-9, + and /
    match c {
        b'A'..=b'Z' => Some(u32::from(c.wrapping_sub(b'A'))),
        b'a'..=b'z' => Some(u32::from(c.wrapping_sub(b'a')).saturating_add(26)),
        b'0'..=b'9' => Some(u32::from(c.wrapping_sub(b'0')).saturating_add(52)),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Forgiving base64 like JavaScript's `atob`: ASCII whitespace is dropped, padding is optional.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut chars: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    // Up to two trailing `=` pads are allowed, and only when the length is a multiple of four
    if chars.len().is_multiple_of(4) {
        // Two pad slots at most
        for _ in 0..2 {
            // Drop one trailing pad
            if chars.last() == Some(&b'=') {
                chars.pop();
            }
        }
    }
    // One leftover character cannot encode a whole byte
    if chars.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(chars.len());
    // Four characters make three bytes; the final group may be shorter
    for group in chars.chunks(4) {
        let mut bits: u32 = 0;
        // Pack six bits per character, left aligned in a 24-bit word
        for (i, c) in group.iter().enumerate() {
            let shift = 18u32.saturating_sub(u32::try_from(i).ok()?.saturating_mul(6));
            bits |= base64_value(*c)? << shift;
        }
        // A group of n characters yields n - 1 bytes
        for i in 0..group.len().saturating_sub(1) {
            let shift = 16u32.saturating_sub(u32::try_from(i).ok()?.saturating_mul(8));
            out.push(u8::try_from((bits >> shift) & 0xFF).ok()?);
        }
    }
    Some(out)
}

/// Reads and deletes the message file, then acts on the planned intent.
pub fn handle_native_messaging_input(
    file: &str,
    deps: &mut dyn NativeMessagingDeps,
) -> NativeMessagingOutcome {
    // 1. Read and always delete the temp file
    let bytes = deps.read_file(file);
    deps.delete_file(file);
    // A missing file has no message
    let Some(bytes) = bytes else {
        return NativeMessagingOutcome::Unreadable;
    };
    // Malformed JSON is not a message
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return NativeMessagingOutcome::Unreadable;
    };
    // Valid JSON that is not a message object
    let Some(input) = parse_native_message(&json) else {
        return NativeMessagingOutcome::Unreadable;
    };
    // 2. The action-completed sound, then the planned intent
    deps.play_sound();
    let intent = plan_native_message(&input, deps.process_images());
    // One branch per planned intent
    match intent {
        NativeMessagingIntent::UploadImageDataUrl { data_url } => {
            // A data URL that is not a readable image is ignored
            let Some(image) = decode_image_data_url(&data_url) else {
                return NativeMessagingOutcome::Ignored;
            };
            deps.run_image_task(image);
            NativeMessagingOutcome::Handled
        }
        NativeMessagingIntent::UploadImageUrl { url, .. } => {
            // A failed download ends the message
            let Some(bytes) = deps.download_bytes(&url) else {
                return NativeMessagingOutcome::Ignored;
            };
            // Ported: the downloaded picture is treated as PNG, as `$TS` does
            deps.run_image_task(DecodedImage {
                bytes,
                format: ImageFormat::Png,
            });
            NativeMessagingOutcome::Handled
        }
        NativeMessagingIntent::DownloadAndUpload { url } => {
            deps.download_file(&url, true);
            NativeMessagingOutcome::Handled
        }
        NativeMessagingIntent::UploadText { text } => {
            deps.upload_text(&text);
            NativeMessagingOutcome::Handled
        }
        NativeMessagingIntent::ShortenUrl { url } => {
            deps.shorten_url(&url);
            NativeMessagingOutcome::Handled
        }
        NativeMessagingIntent::Ignore => NativeMessagingOutcome::Ignored,
    }
}
