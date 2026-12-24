//! The waveform against a real FFmpeg (plan v8 U-17). Without an installed FFmpeg the test says so and stops.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::path::Path;
use std::sync::Arc;
use sx_feature_studio::waveform::Waveforms;
use sx_platform::native::shell::process::NativeProcessRunner;

/// IT-U17-4: the second track of the fixture is a tone of 880 Hz and 10 s. Covers: [F-RL-TL-07]
#[test]
fn a_tone_gives_a_hundred_peaks_a_second() {
    let ffmpeg = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // Nothing to test without it
    let Some(ffmpeg) = ffmpeg else {
        eprintln!("skipped: no FFmpeg installed");
        return;
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    let file = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let waveforms = Waveforms::default();
    let video = file("screen-720p30-10s.mkv");
    let peaks = waveforms.read(&NativeProcessRunner, ffmpeg, &video, 1).unwrap();
    // The codec adds up to 21 ms
    assert!((1000..=1003).contains(&peaks.len()), "{} peaks", peaks.len());
    assert!(peaks[5..995].iter().all(|peak| *peak > 0.01 && *peak <= 1.0));
    // The second time nothing is read: this program does not exist
    let again = waveforms
        .read(&NativeProcessRunner, "/no/ffmpeg", &video, 1)
        .unwrap();
    assert!(Arc::ptr_eq(&peaks, &again));
    // The camera file has no sound
    let silent = waveforms.read(&NativeProcessRunner, ffmpeg, &file("webcam-320x240-10s.mkv"), 0);
    assert!(silent.is_err());
}
