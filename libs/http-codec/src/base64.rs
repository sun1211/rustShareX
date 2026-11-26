//! Base64 and Base64url: encoding, strict decoding (`Convert.FromBase64String`) and the lenient url form; hex helpers.
//!
//! Ported from: `$TS packages/core/src/formats/encoding/base64.ts` and `formats/http/encoding.ts` (hex helpers).

use crate::error::CodecError;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Lower-case hex of `bytes`.
pub fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    // Two lower-case hex digits per byte
    for byte in bytes {
        out.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        out.push(char::from_digit(u32::from(byte & 15), 16).unwrap_or('0'));
    }
    out
}

/// Bytes of a hex string (either case); an odd length or a non-hex digit is an error.
pub fn from_hex(hex: &str) -> Result<Vec<u8>, CodecError> {
    let digits: Vec<u8> = hex.bytes().collect();
    // Two digits per byte
    if !digits.len().is_multiple_of(2) {
        return Err(CodecError::InvalidHex);
    }
    let mut out = Vec::with_capacity(digits.len() / 2);
    // Pair up the digits and combine each into one byte
    for pair in digits.chunks(2) {
        let value = |d: Option<&u8>| {
            d.and_then(|d| char::from(*d).to_digit(16))
                .ok_or(CodecError::InvalidHex)
        };
        let byte = value(pair.first())? * 16 + value(pair.get(1))?;
        out.push(u8::try_from(byte).map_err(|_| CodecError::InvalidHex)?);
    }
    Ok(out)
}

/// Standard Base64 with `=` padding.
pub fn to_base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3).saturating_mul(4));
    // Three bytes → four 6-bit groups; a short last group is padded with "="
    for chunk in bytes.chunks(3) {
        let byte = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (byte(0) << 16) | (byte(1) << 8) | byte(2);
        let sextet = |shift: u32| {
            char::from(
                ALPHABET
                    .get(((n >> shift) & 63) as usize)
                    .copied()
                    .unwrap_or(b'A'),
            )
        };
        out.push(sextet(18));
        out.push(sextet(12));
        // One byte gives two characters, two bytes three
        out.push(if chunk.len() > 1 { sextet(6) } else { '=' });
        out.push(if chunk.len() > 2 { sextet(0) } else { '=' });
    }
    out
}

/// Base64url without padding (RFC 4648 §5).
pub fn to_base64_url(bytes: &[u8]) -> String {
    // The URL alphabet swaps two characters and drops the padding
    to_base64(bytes)
        .replace('+', "-")
        .replace('/', "_")
        .trim_end_matches('=')
        .to_owned()
}

/// `Convert.FromBase64String`: ignores spaces, tabs and line breaks, needs a length that is a multiple of 4 and
/// padding only at the end (one or two `=`); anything else is an error.
pub fn base64_to_bytes(text: &str) -> Result<Vec<u8>, CodecError> {
    // 1. Whitespace is allowed anywhere; the rest must be a well-formed padded Base64 string
    let compact: Vec<u8> = text
        .bytes()
        .filter(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .collect();
    // 1b. The length must be a whole number of 4-character groups
    if !compact.len().is_multiple_of(4) {
        // Truncated input is invalid
        return Err(CodecError::InvalidBase64);
    }
    // 2. Padding characters stand for missing bytes in the last group
    let padding = compact.iter().rev().take_while(|b| **b == b'=').count();
    // At most two "=", and every other character from the alphabet
    let body = compact.get(..compact.len() - padding).unwrap_or_default();
    // Too much padding or a foreign character is invalid
    if padding > 2 || body.iter().any(|b| !ALPHABET.contains(b)) {
        // Reject
        return Err(CodecError::InvalidBase64);
    }
    let mut out = Vec::with_capacity(compact.len() / 4 * 3);
    // 3. Four characters per step: four 6-bit groups → three bytes
    for (n, group) in compact.chunks(4).enumerate() {
        let mut bits = 0u32;
        // Padding counts as zero bits
        for ch in group {
            let value = ALPHABET.iter().position(|a| a == ch).unwrap_or(0);
            bits = (bits << 6) | u32::try_from(value).unwrap_or(0);
        }
        // The last group loses one byte per padding character
        let keep = if (n + 1) * 4 == compact.len() {
            3 - padding
        } else {
            3
        };
        // Emit the kept bytes, high to low
        for shift in [16u32, 8, 0].into_iter().take(keep) {
            out.push(((bits >> shift) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Base64url input (`-`/`_`, padding optional); malformed text is an error.
pub fn base64_url_to_bytes(text: &str) -> Result<Vec<u8>, CodecError> {
    // 1. Back to the standard alphabet
    let mut standard: String = text.replace('-', "+").replace('_', "/");
    // 2. Restore the "=" padding that url-safe text drops
    while !standard.len().is_multiple_of(4) {
        standard.push('=');
    }
    base64_to_bytes(&standard)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-UP-01]
    #[test]
    fn encodes_base64() {
        // Ported: formats-http.test.ts "encodes base64"
        assert_eq!(to_base64(b"Man"), "TWFu");
        assert_eq!(to_base64(b"Ma"), "TWE=");
        assert_eq!(to_base64(b"M"), "TQ==");
        assert_eq!(to_base64_url(&[251, 255]), "-_8");
        // Edge: empty input
        assert_eq!(to_base64(b""), "");
    }

    /// Covers: [F-UP-01]
    #[test]
    fn decodes_strictly() {
        // Edge cases of Convert.FromBase64String
        assert_eq!(base64_to_bytes("TWFu"), Ok(b"Man".to_vec()));
        assert_eq!(base64_to_bytes("TW E=\r\n"), Ok(b"Ma".to_vec()));
        assert_eq!(base64_to_bytes("TQ=="), Ok(b"M".to_vec()));
        assert_eq!(base64_to_bytes(""), Ok(Vec::new()));
        // Invalid: length, padding in the middle, three paddings, bad character
        for bad in ["TWF", "TQ=A", "T===", "TW!u", "=TWF"] {
            assert_eq!(base64_to_bytes(bad), Err(CodecError::InvalidBase64), "{bad}");
        }
        assert_eq!(base64_url_to_bytes("-_8"), Ok(vec![251, 255]));
        assert_eq!(base64_url_to_bytes("a"), Err(CodecError::InvalidBase64));
    }

    /// Covers: [F-UP-01]
    #[test]
    fn hex_round_trips() {
        assert_eq!(to_hex(&[0, 15, 255]), "000fff");
        assert_eq!(from_hex("000FfF"), Ok(vec![0, 15, 255]));
        assert_eq!(from_hex("abc"), Err(CodecError::InvalidHex));
        assert_eq!(from_hex("zz"), Err(CodecError::InvalidHex));
    }
}
