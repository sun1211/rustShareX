//! Parsers of FFmpeg's text output: progress, devices, encoders, version and media info.
//!
//! Original: `FFmpegCLIManager` (`DataReceived`/`ParseOutput`, `GetDirectShowDevices`, `GetVideoInfo`).
//! Ported from: `$TS packages/core/src/formats/ffmpeg/{progress,device-list,encoders,version,media-info}-parser.ts`.
//!
//! Every parser takes hostile text (a child process's stdout/stderr): none panics, none allocates from a size it
//! reads, and the incremental progress parser bounds its line buffer.

use std::sync::OnceLock;

use regex::Regex;

pub mod devices;
pub mod encoders;
pub mod media;
pub mod progress;
pub mod version;

pub use devices::{
    IndexedDevice, MediaDevices, PulseSource, find_avfoundation_screen_index, parse_avfoundation_devices,
    parse_dshow_devices, parse_pulse_sources,
};
pub use encoders::parse_encoders;
pub use media::{MediaInfo, count_audio_tracks, parse_media_info};
pub use progress::parse_input_start;
pub use progress::{
    FfmpegProgress, MAX_LINE_BYTES, ProgressStreamParser, encode_percentage, parse_stderr_duration,
    parse_stderr_time,
};
pub use version::{FfmpegVersion, parse_ffmpeg_version};

/// Compiles `pattern` once into `cell` and returns it; `None` only if the pattern itself were invalid.
pub(crate) fn cached(cell: &'static OnceLock<Option<Regex>>, pattern: &str) -> Option<&'static Regex> {
    // The compiled regex is an immutable cache, so a OnceLock is allowed (convention §7)
    cell.get_or_init(|| Regex::new(pattern).ok()).as_ref()
}

/// Parses the leading integer of `text` like JavaScript's `parseInt` (`"12abc"` → 12); `None` when there is none.
pub(crate) fn parse_int_prefix(text: &str) -> Option<i64> {
    let text = text.trim_start();
    // Optional sign, then at least one digit; everything after the digits is ignored
    let sign_len = usize::from(text.starts_with(['-', '+']));
    let digits = text
        .get(sign_len..)?
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    // No digit: not a number (JavaScript gives NaN)
    if digits == 0 {
        return None;
    }
    text.get(..sign_len.checked_add(digits)?)?.parse().ok()
}

/// Parses the leading decimal number of `text` like JavaScript's `parseFloat` (no exponents, no `inf`/`nan`).
pub(crate) fn parse_float_prefix(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    let mut end = usize::from(text.starts_with(['-', '+']));
    // Integer digits, then an optional fraction; the number ends at the first other character
    let int_start = end;
    // Integer digits
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    let mut digits = end - int_start;
    // A fraction needs its own digits (or the integer part before the dot)
    if bytes.get(end) == Some(&b'.') {
        let mut frac_end = end + 1;
        // Fraction digits
        while bytes.get(frac_end).is_some_and(u8::is_ascii_digit) {
            frac_end += 1;
        }
        digits += frac_end - end - 1;
        end = frac_end;
    }
    // Nothing numeric at the start: NaN in JavaScript
    if digits == 0 {
        return None;
    }
    text.get(..end)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-REC-14]
    #[test]
    fn js_style_number_prefixes() {
        // Edge cases of the helpers the parsers rely on
        assert_eq!(parse_int_prefix("12abc"), Some(12));
        assert_eq!(parse_int_prefix("  -7"), Some(-7));
        assert_eq!(parse_int_prefix("N/A"), None);
        assert_eq!(parse_int_prefix(""), None);
        assert_eq!(parse_int_prefix("-"), None);
        assert_eq!(parse_float_prefix("2.5x"), Some(2.5));
        assert_eq!(parse_float_prefix("7.55"), Some(7.55));
        assert_eq!(parse_float_prefix(".5"), Some(0.5));
        assert_eq!(parse_float_prefix("N/A"), None);
        assert_eq!(parse_float_prefix("-"), None);
        assert_eq!(parse_float_prefix("."), None);
    }
}
