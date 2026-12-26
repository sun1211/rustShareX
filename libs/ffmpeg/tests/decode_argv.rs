//! The argv of the frame decoder (plan v8 K-05).

use sx_ffmpeg::{DecodeRange, build_decode_args};

/// U-K05-5. The seek goes half a frame before the wanted one, so rounded time stamps cannot skip it.
/// Covers: [F-RL-EX-01]
#[test]
fn decode_argv() {
    let mut range = DecodeRange {
        first_frame: 75,
        frames: Some(1),
        fps: 30.0,
        size: (640, 360),
        starts_early: false,
    };
    let one = build_decode_args("a b.mkv", &range).join("|");
    assert_eq!(
        one,
        "-v|error|-nostdin|-ss|2.483333|-accurate_seek|-i|a b.mkv|-map|0:v:0|-vf|fps=30:round=down,scale=640:360|\
         -frames:v|1|-f|rawvideo|-pix_fmt|rgba|-"
    );
    // From the start there is nothing to seek, and a play range has no frame limit
    range.first_frame = 0;
    range.frames = None;
    let all = build_decode_args("a b.mkv", &range).join("|");
    assert_eq!(
        all,
        "-v|error|-nostdin|-i|a b.mkv|-map|0:v:0|-vf|fps=30:round=near,scale=640:360|-f|rawvideo|-pix_fmt|rgba|-"
    );
    // A file that starts before 0 is read by its own time stamps
    range.starts_early = true;
    let early = build_decode_args("a b.mkv", &range).join("|");
    assert!(
        early.starts_with("-v|error|-nostdin|-seek_timestamp|1|-i|a b.mkv|"),
        "{early}"
    );
}
