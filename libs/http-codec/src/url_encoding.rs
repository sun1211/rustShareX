//! RFC 3986 percent-encoding as the original's `URLHelpers` does it.
//!
//! Original: `URLHelpers.URLEncode`, `URLEncodeIgnoreEmoji`. Ported from: `$TS formats/http/encoding.ts`.

use crate::error::CodecError;

/// RFC 3986 unreserved characters stay as they are.
fn is_unreserved(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '_' | '~')
}

/// Appends `%XX` (upper-case hex) for every UTF-8 byte of `ch`.
fn push_encoded(out: &mut String, ch: char) {
    let mut buffer = [0u8; 4];
    // One %XX per UTF-8 byte
    for byte in ch.encode_utf8(&mut buffer).bytes() {
        out.push_str(&format!("%{byte:02X}"));
    }
}

/// RFC 3986 unreserved characters stay, every other UTF-8 byte becomes `%XX` (upper-case hex); with `is_path` the
/// `/` stays too.
pub fn url_encode(text: &str, is_path: bool) -> String {
    let mut out = String::with_capacity(text.len());
    // Iterate code points; unreserved characters pass, the rest become one %XX per UTF-8 byte
    for ch in text.chars() {
        // Unreserved (and "/" in paths) pass; anything else is escaped
        if is_unreserved(ch) || (is_path && ch == '/') {
            out.push(ch);
        } else {
            push_encoded(&mut out, ch);
        }
    }
    out
}

/// Longest emoji sequence (code points) tried; ZWJ sequences span several.
const MAX_EMOJI_CODE_POINTS: usize = 8;

/// `URLEncodeIgnoreEmoji`: emoji pass through untouched, everything else is encoded. The emoji table lives with the
/// name patterns, so the caller supplies it as `is_emoji` (a whole emoji sequence in, yes/no out).
pub fn url_encode_ignore_emoji(text: &str, is_path: bool, is_emoji: &dyn Fn(&str) -> bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    // Walk the code points
    while i < chars.len() {
        // Try the longest emoji sequence first (ZWJ sequences span several code points)
        let longest = MAX_EMOJI_CODE_POINTS.min(chars.len() - i);
        let matched = (1..=longest).rev().find(|len| {
            chars
                .get(i..i + len)
                .is_some_and(|run| is_emoji(&run.iter().collect::<String>()))
        });
        // An emoji is copied as is; any other character is percent-encoded
        if let Some(len) = matched {
            out.extend(chars.iter().skip(i).take(len));
            i += len;
        } else if let Some(ch) = chars.get(i) {
            out.push_str(&url_encode(&ch.to_string(), is_path));
            i += 1;
        }
    }
    out
}

/// Decodes `%XX` sequences (like `decodeURIComponent`); malformed input or non-UTF-8 bytes are an error.
pub fn percent_decode(text: &str) -> Result<String, CodecError> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    // Copy bytes, turning each %XX into its byte
    while i < bytes.len() {
        let byte = bytes.get(i).copied().unwrap_or(0);
        // An escape starts at "%"; everything else is copied
        if byte == b'%' {
            // Two hex digits must follow
            let hex = text.get(i + 1..i + 3).ok_or(CodecError::BadPercentEncoding)?;
            let value = u8::from_str_radix(hex, 16).map_err(|_| CodecError::BadPercentEncoding)?;
            // `from_str_radix` accepts a sign; "%+1" is not an escape
            if hex.starts_with(['+', '-']) {
                return Err(CodecError::BadPercentEncoding);
            }
            out.push(value);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| CodecError::BadPercentEncoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn encodes_everything_outside_the_unreserved_set_as_upper_case_utf8_bytes() {
        // Ported: formats-http.test.ts "encodes everything outside the unreserved set…" (Original: URLHelpers.URLEncode)
        assert_eq!(url_encode("a b&c=d/é~-._", false), "a%20b%26c%3Dd%2F%C3%A9~-._");
        assert_eq!(url_encode("dir/file name", true), "dir/file%20name");
        // Edge: empty and a 4-byte character
        assert_eq!(url_encode("", false), "");
        assert_eq!(url_encode("😀", false), "%F0%9F%98%80");
    }

    /// Covers: [F-UP-01]
    #[test]
    fn keeps_emoji_when_asked() {
        // Ported: formats-http.test.ts "keeps emoji when asked" (the emoji table is injected)
        let is_emoji = |s: &str| s == "😀";
        assert_eq!(url_encode_ignore_emoji("a 😀 b", false, &is_emoji), "a%20😀%20b");
        // Edge: a multi-code-point sequence is matched whole, a lone half of it is encoded
        let family = |s: &str| s == "👨\u{200d}👩";
        assert_eq!(
            url_encode_ignore_emoji("👨\u{200d}👩", false, &family),
            "👨\u{200d}👩"
        );
        assert_eq!(url_encode_ignore_emoji("👨", false, &family), "%F0%9F%91%A8");
    }

    /// Covers: [F-UP-01]
    #[test]
    fn decodes_percent_escapes() {
        assert_eq!(percent_decode("a%20b%C3%A9"), Ok("a bé".to_owned()));
        assert_eq!(percent_decode(""), Ok(String::new()));
        // Invalid: truncated, non-hex, sign in the digits, not UTF-8
        for bad in ["%", "%2", "%zz", "%+1", "%FF"] {
            assert_eq!(percent_decode(bad), Err(CodecError::BadPercentEncoding), "{bad}");
        }
    }
}
