//! Text form of the two task flag sets (Newtonsoft `StringEnumConverter` flags: names joined by `", "` in bit order).

use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES, AfterCaptureTasks, AfterUploadTasks};

/// The set bit positions of `bits` as names of `names`, joined in bit order; `"None"` for the empty set.
fn encode(bits: u32, names: &[&str]) -> String {
    // Walk the names in bit order and keep the ones whose bit is set
    let set: Vec<&str> = names
        .iter()
        .enumerate()
        .filter(|(index, _)| bits & (1u32 << index) != 0)
        .map(|(_, name)| *name)
        .collect();
    // The empty set has its own name in the original
    if set.is_empty() {
        return "None".to_string();
    }
    set.join(", ")
}

/// The bits named in `text` (case-insensitive, unknown and blank names ignored).
fn decode(text: &str, names: &[&str]) -> u32 {
    let mut bits = 0u32;
    // Each comma-separated token is one flag name
    for token in text.split(',') {
        let token = token.trim();
        // Blank tokens carry nothing
        if token.is_empty() {
            continue;
        }
        // Unknown names (written by a newer version) are ignored
        if let Some(index) = names.iter().position(|name| name.eq_ignore_ascii_case(token)) {
            bits |= 1u32 << index;
        }
    }
    bits
}

/// The text form of an after-capture set.
#[must_use]
pub fn encode_after_capture(flags: AfterCaptureTasks) -> String {
    encode(flags.bits(), &AFTER_CAPTURE_NAMES)
}

/// Decodes the text form; unknown names are ignored.
#[must_use]
pub fn decode_after_capture(text: &str) -> AfterCaptureTasks {
    AfterCaptureTasks::from_bits_truncate(decode(text, &AFTER_CAPTURE_NAMES))
}

/// Decodes a numeric mask; unknown bits are dropped.
#[must_use]
pub fn decode_after_capture_mask(mask: u64) -> AfterCaptureTasks {
    // Bits above 32 cannot name a flag
    AfterCaptureTasks::from_bits_truncate(u32::try_from(mask & u64::from(u32::MAX)).unwrap_or(0))
}

/// The text form of an after-upload set.
#[must_use]
pub fn encode_after_upload(flags: AfterUploadTasks) -> String {
    encode(flags.bits(), &AFTER_UPLOAD_NAMES)
}

/// Decodes the text form; unknown names are ignored.
#[must_use]
pub fn decode_after_upload(text: &str) -> AfterUploadTasks {
    AfterUploadTasks::from_bits_truncate(decode(text, &AFTER_UPLOAD_NAMES))
}

/// Decodes a numeric mask; unknown bits are dropped.
#[must_use]
pub fn decode_after_upload_mask(mask: u64) -> AfterUploadTasks {
    // Bits above 32 cannot name a flag
    AfterUploadTasks::from_bits_truncate(u32::try_from(mask & u64::from(u32::MAX)).unwrap_or(0))
}
