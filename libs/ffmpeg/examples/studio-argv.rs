//! Prints the argv of a Studio recording on macOS, one argument per line, for a run by hand (plan v8 K-04):
//! `studio-argv <screen device> <x> <y> <width> <height> <output> [<title>=<audio device> …]`.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::expect_used)]

use sx_contracts::os::Os;
use sx_ffmpeg::recording::{AvfoundationSource, PlatformSources, RecordingArgsInput};
use sx_ffmpeg::studio::{StudioArgsInput, StudioTrack, studio_args};
use sx_ffmpeg::{CaptureRect, FfmpegOptions};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |at: usize| args[at].parse::<i32>().expect("a number");
    let recording = RecordingArgsInput {
        options: FfmpegOptions {
            video_source: "avfoundation".into(),
            ..FfmpegOptions::default()
        },
        platform: Os::Macos,
        is_recording: true,
        is_lossless: false,
        input_path: None,
        output_path: args[5].clone(),
        fps: 30.0,
        capture_area: CaptureRect {
            x: number(1),
            y: number(2),
            width: number(3),
            height: number(4),
        },
        draw_cursor: true,
        duration: None,
        sources: Some(PlatformSources {
            avfoundation: Some(AvfoundationSource {
                screen_index: number(0),
                screen_origin: (0, 0),
            }),
            ..PlatformSources::default()
        }),
        extras: None,
    };
    // Every further argument is a sound
    let tracks = args[6..]
        .iter()
        .map(|track| {
            let (title, device) = track.split_once('=').expect("title=device");
            StudioTrack {
                title: title.to_owned(),
                input_args: ["-f", "avfoundation", "-i", &format!("none:{device}")]
                    .map(str::to_owned)
                    .to_vec(),
                gain: 1.0,
            }
        })
        .collect();
    let input = StudioArgsInput {
        recording,
        tracks,
        camera: None,
        screen: None,
    };
    println!("{}", studio_args(&input).expect("a video source").join("\n"));
}
