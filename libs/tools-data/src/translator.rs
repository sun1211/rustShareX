//! Text translator: one text into binary / hex / ASCII / Base64 / hashes, and the four encodings back to text.
//!
//! Original: `ShareX.HelpersLib Cryptographic/{Translator,TranslatorHelper}.cs`.
//! Ported from: `$TS packages/core/src/features/tools/hash/translator.ts`. The original's quirks are kept.

use sx_http_codec::base64::{base64_to_bytes, to_base64, to_hex};

use crate::hash::{HashType, digest_bytes};

/// Original: `ByteToBinary`: 8 binary digits, most significant first.
pub fn byte_to_binary(b: u8) -> String {
    format!("{b:08b}")
}

/// Original: `BytesToHexadecimal`: lower-case, 2 digits per byte.
pub fn bytes_to_hexadecimal(bytes: &[u8]) -> Vec<String> {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Original: `TextToBinary` casts each UTF-16 unit to `byte`, so only the low 8 bits survive (kept).
pub fn text_to_binary(text: &str) -> Vec<String> {
    // The low byte of every UTF-16 unit
    text.encode_utf16()
        .map(|u| byte_to_binary((u & 0xff) as u8))
        .collect()
}

/// The UTF-8 bytes of the text as lower-case hex pairs.
pub fn text_to_hexadecimal(text: &str) -> Vec<String> {
    bytes_to_hexadecimal(text.as_bytes())
}

/// Original: `Encoding.ASCII.GetBytes`: every UTF-16 unit above 127 becomes `?` (63).
pub fn text_to_ascii(text: &str) -> Vec<u8> {
    // Each unit maps on its own, so a surrogate pair gives two `?`
    text.encode_utf16()
        // Non-ASCII becomes '?'
        .map(|u| if u > 127 { 63 } else { (u & 0x7f) as u8 })
        .collect()
}

/// The UTF-8 bytes of the text as Base64.
pub fn text_to_base64(text: &str) -> String {
    to_base64(text.as_bytes())
}

/// Original: `TextToHash`: lower-case hex of the UTF-8 bytes, upper-cased on request.
pub fn text_to_hash(text: &str, hash: HashType, uppercase: bool) -> String {
    let hex = to_hex(&digest_bytes(hash, text.as_bytes()));
    // The original offers both cases
    if uppercase { hex.to_uppercase() } else { hex }
}

/// Invalid UTF-8 becomes U+FFFD and a leading BOM is kept, like `Encoding.UTF8.GetString`.
fn decode_utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Original: `BinaryToText`: keeps only 0/1, reads whole bytes of 8 digits (a trailing partial byte is dropped).
pub fn binary_to_text(binary: &str) -> String {
    // 1. Keep only 0 and 1
    let digits: Vec<u8> = binary.bytes().filter(|b| matches!(b, b'0' | b'1')).collect();
    // 2. Eight digits make one byte; a shorter trailing group is dropped
    let bytes: Vec<u8> = digits
        .chunks(8)
        .filter(|c| c.len() == 8)
        .map(|c| c.iter().fold(0u8, |acc, d| (acc << 1) | (d - b'0')))
        .collect();
    decode_utf8(&bytes)
}

/// Original: `HexadecimalToText`: keeps only hex digits, reads pairs (a dangling digit is dropped).
pub fn hexadecimal_to_text(hex: &str) -> String {
    // 1. Keep only hex digits as their values
    let digits: Vec<u8> = hex
        .chars()
        .filter_map(|c| c.to_digit(16))
        .map(|d| d as u8)
        .collect();
    // 2. Two digits make one byte
    let bytes: Vec<u8> = digits
        .chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| (p[0] << 4) | p[1])
        .collect();
    decode_utf8(&bytes)
}

/// Original: `ASCIIToText`: numbers separated by non-digits, 0..255 kept, bytes above 127 become `?`.
pub fn ascii_to_text(ascii: &str) -> String {
    let mut out = String::new();
    // Split on anything that is not a digit; empty parts are skipped
    for part in ascii.split(|c: char| !c.is_ascii_digit()) {
        // Empty parts are skipped
        if part.is_empty() {
            continue;
        }
        // `byte.TryParse`: leading zeros fine, above 255 (or overflow) is dropped
        if let Ok(n) = part.parse::<u32>() {
            // 0-127 is ASCII, 128-255 becomes `?`, above 255 is dropped
            if n <= 127 {
                out.push(char::from(n as u8));
            } else if n <= 255 {
                out.push('?');
            }
        }
    }
    out
}

/// Base64 to text; `None` when the Base64 is malformed.
pub fn base64_to_text(base64: &str) -> Option<String> {
    base64_to_bytes(base64).ok().map(|b| decode_utf8(&b))
}

/// Everything `Translator.EncodeText` produces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranslatorResult {
    /// The input text.
    pub text: String,
    /// One 8-digit binary group per UTF-16 unit (low byte).
    pub binary: Vec<String>,
    /// Lower-case hex pair per UTF-8 byte.
    pub hexadecimal: Vec<String>,
    /// ASCII codes (`?` for non-ASCII).
    pub ascii: Vec<u8>,
    /// Base64 of the UTF-8 bytes.
    pub base64: String,
    /// CRC-32, upper-case hex.
    pub crc32: String,
    /// MD5, upper-case hex.
    pub md5: String,
    /// SHA-1, upper-case hex.
    pub sha1: String,
    /// SHA-256, upper-case hex.
    pub sha256: String,
    /// SHA-384, upper-case hex.
    pub sha384: String,
    /// SHA-512, upper-case hex.
    pub sha512: String,
}

/// Original: `EncodeText`. `None` for empty text (the original returns false and clears everything).
pub fn encode_text(text: &str) -> Option<TranslatorResult> {
    // Empty input clears the result
    if text.is_empty() {
        return None;
    }
    let hash = |t: HashType| text_to_hash(text, t, true);
    Some(TranslatorResult {
        text: text.to_owned(),
        binary: text_to_binary(text),
        hexadecimal: text_to_hexadecimal(text),
        ascii: text_to_ascii(text),
        base64: text_to_base64(text),
        crc32: hash(HashType::Crc32),
        md5: hash(HashType::Md5),
        sha1: hash(HashType::Sha1),
        sha256: hash(HashType::Sha256),
        sha384: hash(HashType::Sha384),
        sha512: hash(HashType::Sha512),
    })
}

/// A decoder result is only a result when it is not empty (the original's `false`).
fn non_empty(text: Option<String>) -> Option<String> {
    text.filter(|t| !t.is_empty())
}

/// Binary to text; `None` for empty or invalid input.
pub fn decode_binary(binary: &str) -> Option<String> {
    non_empty(Some(binary_to_text(binary)))
}

/// Hex to text; `None` for empty or invalid input.
pub fn decode_hex(hex: &str) -> Option<String> {
    non_empty(Some(hexadecimal_to_text(hex)))
}

/// ASCII numbers to text; `None` for empty or invalid input.
pub fn decode_ascii(ascii: &str) -> Option<String> {
    non_empty(Some(ascii_to_text(ascii)))
}

/// Base64 to text; `None` for empty or invalid input.
pub fn decode_base64(base64: &str) -> Option<String> {
    non_empty(base64_to_text(base64))
}

/// Original: `Translator.HashToString`: one `Label: value` line per hash, each ended by a line break.
pub fn hashes_to_string(r: &TranslatorResult, new_line: &str) -> String {
    [
        ("CRC-32", &r.crc32),
        ("MD5", &r.md5),
        ("SHA-1", &r.sha1),
        ("SHA-256", &r.sha256),
        ("SHA-384", &r.sha384),
        ("SHA-512", &r.sha512),
    ]
    .iter()
    .map(|(label, value)| format!("{label}: {value}{new_line}"))
    .collect()
}

/// Original: `Translator.ToString` (English labels).
pub fn translator_to_string(r: &TranslatorResult, new_line: &str) -> String {
    // The ASCII codes as decimal numbers
    let ascii: Vec<String> = r.ascii.iter().map(u8::to_string).collect();
    let head = [
        format!("Text: {}", r.text),
        format!("Binary: {}", r.binary.join(" ")),
        format!("Hexadecimal: {}", r.hexadecimal.join(" ").to_uppercase()),
        format!("ASCII: {}", ascii.join(" ")),
        format!("Base64: {}", r.base64),
    ];
    let mut out: String = head.iter().map(|l| format!("{l}{new_line}")).collect();
    out.push_str(&hashes_to_string(r, new_line));
    out
}
