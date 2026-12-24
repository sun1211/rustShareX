//! Matroska around raw pictures, as this app hands the screen to FFmpeg: it is the simplest container in which every picture has its own time.
//!
//! Original: none (deviation X19, plan v8 U-46). Format: RFC 9559 (Matroska), RFC 8794 (EBML).

/// Length of an element that goes on until the stream ends.
const UNKNOWN_LENGTH: [u8; 8] = [0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];

/// The length of an element in eight bytes; the first bit says that there are so many.
fn length(bytes: usize) -> [u8; 8] {
    ((1_u64 << 56) | bytes as u64).to_be_bytes()
}

/// The element `id` with `data`.
fn element(id: &[u8], data: &[u8]) -> Vec<u8> {
    [id, &length(data.len()), data].concat()
}

/// The element `id` with a number.
fn number(id: &[u8], value: u64) -> Vec<u8> {
    element(id, &value.to_be_bytes())
}

/// What comes before the first picture: `size` is the width and height of each, in NV12.
pub fn stream_header((width, height): (u32, u32)) -> Vec<u8> {
    // DocType, its version and the version a reader needs
    let head = [
        element(&[0x42, 0x82], b"matroska"),
        number(&[0x42, 0x87], 4),
        number(&[0x42, 0x85], 2),
    ];
    // TimestampScale: times are milliseconds; then the two names every file has
    let info = [
        number(&[0x2A, 0xD7, 0xB1], 1_000_000),
        element(&[0x4D, 0x80], b"sharex"),
        element(&[0x57, 0x41], b"sharex"),
    ];
    // PixelWidth, PixelHeight, UncompressedFourCC
    let video = [
        number(&[0xB0], u64::from(width)),
        number(&[0xBA], u64::from(height)),
        element(&[0x2E, 0xB5, 0x24], b"NV12"),
    ];
    // TrackNumber, TrackUID, TrackType 1 = video, CodecID, Video
    let track = [
        number(&[0xD7], 1),
        number(&[0x73, 0xC5], 1),
        number(&[0x83], 1),
        element(&[0x86], b"V_UNCOMPRESSED"),
        element(&[0xE0], &video.concat()),
    ];
    [
        element(&[0x1A, 0x45, 0xDF, 0xA3], &head.concat()),
        // Segment
        vec![0x18, 0x53, 0x80, 0x67],
        UNKNOWN_LENGTH.to_vec(),
        element(&[0x15, 0x49, 0xA9, 0x66], &info.concat()),
        // Tracks with one TrackEntry
        element(&[0x16, 0x54, 0xAE, 0x6B], &element(&[0xAE], &track.concat())),
    ]
    .concat()
}

/// What comes before a picture of `bytes` bytes at `time_ms`: a cluster of its own, because only a cluster has a time without a limit.
pub fn picture_header(time_ms: u64, bytes: usize) -> Vec<u8> {
    // SimpleBlock: track 1, no time after the cluster's, a picture that needs no other
    let block = [0x81, 0x00, 0x00, 0x80];
    let time = number(&[0xE7], time_ms);
    let head = [&[0xA3], &length(block.len() + bytes)[..], &block].concat();
    let cluster = length(time.len() + head.len() + bytes);
    [&[0x1F, 0x43, 0xB6, 0x75], &cluster[..], &time, &head].concat()
}
