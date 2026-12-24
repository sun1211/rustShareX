//! The sound for the speech engine (plan v8 U-37).
#![allow(clippy::unwrap_used)]

use sx_ffmpeg::{build_speech_args, parse_silences};

/// One track as the engine wants it, from the start of the recording, and the silences in the same run. Covers: [F-RL-LK-13]
#[test]
fn one_track_at_16_khz_with_its_silences() {
    let args = build_speech_args("in.mkv", 1, "out.pcm");
    let after = |flag: &str| {
        args.iter()
            .skip_while(|arg| *arg != flag)
            .nth(1)
            .unwrap()
            .as_str()
    };
    assert_eq!(after("-map"), "0:a:1");
    assert_eq!((after("-ac"), after("-ar"), after("-f")), ("1", "16000", "s16le"));
    assert_eq!(
        after("-af"),
        "aresample=async=1:first_pts=0,silencedetect=noise=-30dB:d=0.5"
    );
    assert_eq!(args.last().unwrap(), "out.pcm");
    let said = "[silencedetect @ 0x1] silence_start: -0.01\n[silencedetect @ 0x1] silence_end: 0.6 | silence_duration: 0.61\n\
        noise\n[Parsed_silencedetect_1 @ 0x2] silence_start: 4.178813\n[x] silence_end: 6.892437 | silence_duration: 2.7\n\
        [x] silence_start: 9.5\n";
    // The last one goes on to the end
    assert_eq!(parse_silences(said), [(0, 600), (4179, 6892), (9500, i64::MAX)]);
    assert!(parse_silences("").is_empty());
}
