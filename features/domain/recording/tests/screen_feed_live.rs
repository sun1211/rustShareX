//! The screen from this app and the join of the segments through a real FFmpeg (plan v8 U-46). Without one the tests say so and stop.
#![cfg(target_os = "macos")]
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use std::path::Path;
use std::process::Command;
use std::time::Duration;
use sx_ffmpeg::raw_stream::{picture_header, stream_header};
use sx_ffmpeg::studio::studio_concat_args;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::ProcessRunner;
use sx_recording_model::plan::concat_list_until;

/// The FFmpeg of Homebrew; a Mac without it is told on standard error.
fn ffmpeg() -> Option<&'static str> {
    let found = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"]
        .into_iter()
        .find(|path| Path::new(path).is_file());
    // The test says why it did nothing
    if found.is_none() {
        eprintln!("skipped: no FFmpeg installed");
    }
    found
}

/// Pictures with times of their own keep them: 640x360, dark for 500 ms, then bright; the times are those of a computer that runs for
/// days. Nobody but the user can reach the place they are read from. Covers: [F-RL-REC-16]
#[test]
fn ffmpeg_reads_the_pictures_with_their_times() {
    // Nothing to test with
    let Some(ffmpeg) = ffmpeg() else {
        return; // said above
    };
    let feed = NativeProcessRunner.open_feed().unwrap();
    let address = feed.address().to_owned();
    let socket = Path::new(address.strip_prefix("unix:").unwrap()).to_owned();
    let mode = std::os::unix::fs::PermissionsExt::mode(
        &std::fs::metadata(socket.parent().unwrap()).unwrap().permissions(),
    );
    assert_eq!(mode & 0o777, 0o700);
    // Brightness of each written picture as FFmpeg sees it
    let output = std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let filter = "fps=10,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-";
            Command::new(ffmpeg)
                .args([
                    "-hide_banner",
                    "-nostdin",
                    "-f",
                    "matroska",
                    "-i",
                    &address,
                    "-vf",
                    filter,
                    "-f",
                    "null",
                    "-",
                ])
                .output()
                .unwrap()
        });
        let mut writer = feed.accept(Duration::from_secs(10)).unwrap();
        writer.write_all(&stream_header((640, 360))).unwrap();
        // The second picture changes, the last one only says how long it stayed
        for (time_ms, luma) in [(432_000_000_u64, 40_u8), (432_000_500, 200), (432_001_000, 200)] {
            let mut picture = vec![luma; 640 * 360];
            picture.resize(640 * 360 * 3 / 2, 128);
            writer.write_all(&picture_header(time_ms, picture.len())).unwrap();
            writer.write_all(&picture).unwrap();
        }
        drop(writer);
        reader.join().unwrap()
    });
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(log.contains("start: 432000.000000"), "{log}");
    assert!(log.contains("nv12") && log.contains("640x360"), "{log}");
    let text = String::from_utf8_lossy(&output.stdout);
    let levels: Vec<f64> = text
        .lines()
        .filter_map(|line| line.split_once("YAVG="))
        .map(|(_, level)| level.parse().unwrap())
        .collect();
    // One second at least; how long the filter holds the last picture is its own affair
    assert!(levels.len() >= 10, "{text}");
    assert!(
        levels[..5].iter().all(|level| *level == 40.0) && levels[5..].iter().all(|level| *level == 200.0),
        "{levels:?}"
    );
    // The place is gone with its reader
    assert!(!socket.exists() && !socket.parent().unwrap().exists());
}

/// Two segments whose sound lasts 200 ms longer than their picture, as the sound of the computer does: joined at the length of the picture,
/// the video goes on without a hole. Covers: [F-RL-REC-05]
#[test]
fn a_longer_sound_leaves_no_hole_in_the_video() {
    // Nothing to test with
    let Some(ffmpeg) = ffmpeg() else {
        return; // said above
    };
    let folder = std::env::temp_dir().join(format!("sx-join-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let name = |file: &str| folder.join(file).to_string_lossy().into_owned();
    let segments = [name("a.mkv"), name("b.mkv")];
    // One second of picture each
    for segment in &segments {
        let made = Command::new(ffmpeg)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-t",
                "1",
                "-i",
                "testsrc=s=64x64:r=60",
            ])
            .args([
                "-f",
                "lavfi",
                "-t",
                "1.2",
                "-i",
                "sine=r=48000",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
                segment,
            ])
            .status()
            .unwrap();
        assert!(made.success());
    }
    let (list, joined) = (name("list.txt"), name("joined.mkv"));
    std::fs::write(&list, concat_list_until(&segments, &[1000.0])).unwrap();
    let made = Command::new(ffmpeg)
        .args(studio_concat_args(&list, &joined))
        .output()
        .unwrap();
    assert!(made.status.success());
    // The time of every picture
    let output = Command::new(ffmpeg)
        .args([
            "-v", "error", "-i", &joined, "-map", "0:v", "-c", "copy", "-f", "framecrc", "-",
        ])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    // The time base of Matroska is a millisecond
    let times: Vec<i64> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split(',').nth(2).unwrap().trim().parse().unwrap())
        .collect();
    assert_eq!(times.len(), 120);
    assert!(
        times
            .windows(2)
            .all(|pair| (15..=18).contains(&(pair[1] - pair[0]))),
        "{times:?}"
    );
}
