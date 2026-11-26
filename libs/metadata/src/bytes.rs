//! Byte-level helpers shared by the readers (original: `System.Buffers.Binary.BinaryPrimitives`, `Encoding.*`).
//! Every read is bounds-checked: bytes past the end read as 0, like the `$TS` helpers.

/// The byte at `o`, or 0 past the end.
pub(crate) fn byte(d: &[u8], o: usize) -> u8 {
    d.get(o).copied().unwrap_or(0)
}

/// `u64` as an index; saturates on 32-bit targets.
pub(crate) fn to_usize(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// `usize` as `u64` (lossless on every supported target).
pub(crate) fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// Up to `len` bytes of `d` from `start`; shorter (or empty) when the window leaves the buffer (like `subarray`).
pub(crate) fn sub(d: &[u8], start: usize, len: usize) -> &[u8] {
    let from = start.min(d.len());
    let to = from.saturating_add(len).min(d.len());
    d.get(from..to).unwrap_or(&[])
}

/// Everything from `start` on; empty past the end.
pub(crate) fn tail(d: &[u8], start: usize) -> &[u8] {
    d.get(start..).unwrap_or(&[])
}

pub(crate) fn u16be(d: &[u8], o: usize) -> u64 {
    (u64::from(byte(d, o)) << 8) | u64::from(byte(d, o.saturating_add(1)))
}

pub(crate) fn u16le(d: &[u8], o: usize) -> u64 {
    u64::from(byte(d, o)) | (u64::from(byte(d, o.saturating_add(1))) << 8)
}

pub(crate) fn u32be(d: &[u8], o: usize) -> u64 {
    (u16be(d, o) << 16) | u16be(d, o.saturating_add(2))
}

pub(crate) fn u32le(d: &[u8], o: usize) -> u64 {
    (u16le(d, o.saturating_add(2)) << 16) | u16le(d, o)
}

pub(crate) fn u64be(d: &[u8], o: usize) -> u64 {
    (u32be(d, o) << 32) | u32be(d, o.saturating_add(4))
}

pub(crate) fn u64le(d: &[u8], o: usize) -> u64 {
    (u32le(d, o.saturating_add(4)) << 32) | u32le(d, o)
}

/// Signed 16-bit big-endian.
pub(crate) fn i16be(d: &[u8], o: usize) -> i64 {
    i64::from(i16::from_be_bytes([byte(d, o), byte(d, o.saturating_add(1))]))
}

/// Signed 16-bit little-endian.
pub(crate) fn i16le(d: &[u8], o: usize) -> i64 {
    i64::from(i16::from_le_bytes([byte(d, o), byte(d, o.saturating_add(1))]))
}

/// Signed 32-bit big-endian.
pub(crate) fn i32be(d: &[u8], o: usize) -> i64 {
    i64::from(i32::from_be_bytes(four(d, o)))
}

/// Signed 32-bit little-endian.
pub(crate) fn i32le(d: &[u8], o: usize) -> i64 {
    i64::from(i32::from_le_bytes(four(d, o)))
}

/// Four bytes from `o`, zero-filled past the end.
fn four(d: &[u8], o: usize) -> [u8; 4] {
    [
        byte(d, o),
        byte(d, o.saturating_add(1)),
        byte(d, o.saturating_add(2)),
        byte(d, o.saturating_add(3)),
    ]
}

/// Signed 64-bit big-endian.
pub(crate) fn i64be(d: &[u8], o: usize) -> i64 {
    i64::from_be_bytes(u64be(d, o).to_be_bytes())
}

/// Original: `Encoding.ASCII.GetString`: bytes above 127 become `?`.
pub(crate) fn ascii_string(d: &[u8]) -> String {
    d.iter()
        // Bytes above 127 are not ASCII
        .map(|&b| if b > 127 { '?' } else { char::from(b) })
        .collect()
}

/// Original: `Encoding.Latin1.GetString`.
pub(crate) fn latin1_string(d: &[u8]) -> String {
    d.iter().map(|&b| char::from(b)).collect()
}

/// Original: `UTF8Encoding.GetString` (invalid bytes become U+FFFD, a BOM is kept).
pub(crate) fn utf8_string(d: &[u8]) -> String {
    String::from_utf8_lossy(d).into_owned()
}

/// Original: `Encoding.Unicode.GetString` (UTF-16 little-endian; a trailing odd byte is dropped).
pub(crate) fn utf16le_string(d: &[u8]) -> String {
    let units: Vec<u16> = d
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    String::from_utf16_lossy(&units)
}

/// Original: `Encoding.BigEndianUnicode.GetString`.
pub(crate) fn utf16be_string(d: &[u8]) -> String {
    let units: Vec<u16> = d
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes(*c))
        .collect();
    String::from_utf16_lossy(&units)
}

/// Drops trailing NUL bytes (original: `TrimEnd((byte)0)`).
pub(crate) fn trim_end_zero(d: &[u8]) -> &[u8] {
    let mut end = d.len();
    // Trim trailing NUL padding
    while end > 0 && byte(d, end - 1) == 0 {
        end -= 1;
    }
    sub(d, 0, end)
}

/// Text of a metadata field: strict UTF-8 when valid, else Latin-1 (original: `DecodeText` in every reader).
pub(crate) fn decode_text(d: &[u8]) -> String {
    let data = trim_end_zero(d);
    // Nothing left after trimming
    if data.is_empty() {
        return String::new();
    }
    // Valid UTF-8 first; anything else is Latin-1 (the original's fallback)
    match std::str::from_utf8(data) {
        Ok(text) => text.to_owned(),
        Err(_) => latin1_string(data),
    }
}

/// Index of the first `value` byte at or after `from`.
pub(crate) fn index_of_byte(d: &[u8], value: u8, from: usize) -> Option<usize> {
    let rest = tail(d, from);
    // The offset inside the tail plus where the tail starts
    rest.iter()
        .position(|&b| b == value)
        .map(|i| i + from.min(d.len()))
}

/// True when `d` holds `prefix` at `at`.
pub(crate) fn starts_with_at(d: &[u8], prefix: &[u8], at: usize) -> bool {
    // Every prefix byte must match; a short buffer never matches
    prefix
        .iter()
        .enumerate()
        .all(|(i, &b)| d.get(at.saturating_add(i)) == Some(&b))
}

/// Original: a four-character code with trailing NUL/space trimmed.
pub(crate) fn four_cc(d: &[u8], o: usize) -> String {
    let text = ascii_string(sub(d, o, 4));
    text.trim_end_matches(['\0', ' ']).to_owned()
}

/// A `u64` as a double (exact below 2^53, like a JavaScript number).
pub(crate) fn to_f64(n: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let f = n as f64;
    f
}
