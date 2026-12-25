//! The argv of a Studio recording (plan v8 K-04): raw picture without the cursor, one audio stream per source, the camera
//! in a file of its own.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_contracts::os::Os;
use sx_ffmpeg::recording::{AvfoundationSource, DdagrabSource, PlatformSources, RecordingArgsInput};
use sx_ffmpeg::studio::{
    FirstFrame, ScreenInput, StudioArgsInput, StudioTrack, studio_args, studio_concat_args,
    studio_sounds_args, studio_system_args,
};
use sx_ffmpeg::{CaptureRect, FfmpegOptions};

const AREA: CaptureRect = CaptureRect {
    x: 10,
    y: 20,
    width: 800,
    height: 600,
};

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

/// A recording of the screen with system audio, a microphone and a camera.
fn input(platform: Os, source: &str) -> StudioArgsInput {
    StudioArgsInput {
        recording: RecordingArgsInput {
            options: FfmpegOptions {
                video_source: source.into(),
                // The classic sound source must not sneak in
                audio_source: "classic".into(),
                ..FfmpegOptions::default()
            },
            platform,
            is_recording: true,
            is_lossless: false,
            input_path: None,
            output_path: "/r/a.part0.mkv".into(),
            fps: 30.0,
            capture_area: AREA,
            draw_cursor: true,
            duration: None,
            sources: Some(PlatformSources {
                ddagrab: Some(DdagrabSource {
                    output_index: 0,
                    area: AREA,
                }),
                avfoundation: Some(AvfoundationSource {
                    screen_index: 1,
                    screen_origin: (0, 0),
                }),
                x11_display: None,
            }),
            extras: None,
        },
        tracks: vec![
            StudioTrack {
                title: "system".into(),
                input_args: words("-f test -i SYS"),
                gain: 1.0,
            },
            StudioTrack {
                title: "mic".into(),
                input_args: words("-f test -i MIC"),
                gain: 0.5,
            },
        ],
        camera: Some((words("-f test -i CAM"), "/r/a.part0.webcam.mkv".into())),
        screen: None,
    }
}

fn argv(input: &StudioArgsInput) -> String {
    studio_args(input).unwrap().join(" ")
}

/// U-K04-1. Covers: [F-RL-REC-02]
#[test]
fn no_backend_draws_the_cursor() {
    let expected = [
        (Os::Windows, "gdigrab", "-draw_mouse 0"),
        (Os::Windows, "ddagrab", "draw_mouse=false"),
        (Os::Macos, "avfoundation", "-capture_cursor 0"),
        (Os::Linux, "x11grab", "-draw_mouse 0"),
    ];
    // One backend after the other
    for (platform, source, flag) in expected {
        let args = argv(&input(platform, source));
        assert!(args.contains(flag), "{source}: {args}");
        assert!(!args.contains("classic"), "{source}: {args}");
    }
}

/// U-K04-2 and U-K04-3. Covers: [F-RL-REC-05]
#[test]
fn every_source_is_a_stream_and_the_camera_a_file() {
    let args = argv(&input(Os::Macos, "avfoundation"));
    assert!(!args.contains("amix"), "{args}");
    // The screen is opened last: the others would swallow its first frames while they start
    let inputs: Vec<&str> = args
        .split(" -i ")
        .skip(1)
        .map(|rest| rest.split(' ').next().unwrap())
        .collect();
    assert_eq!(inputs, ["SYS", "MIC", "CAM", "1:none"]);
    // The others follow the clock of the screen
    assert_eq!(args.matches("-isync 3").count(), 3);
    let (screen, camera) = args.split_once("/r/a.part0.mkv").unwrap();
    assert!(screen.contains("-map 3:v") && screen.contains("-map 0:a") && screen.contains("-map 1:a"));
    assert!(screen.contains("-vf crop=800:600:10:20"));
    assert!(screen.contains("-metadata:s:a:0 title=system") && screen.contains("-metadata:s:a:1 title=mic"));
    // Only the changed gain is a filter
    assert!(screen.contains("-filter:a:1 volume=0.5") && !screen.contains("-filter:a:0"));
    assert!(camera.contains("-map 2:v") && camera.ends_with("/r/a.part0.webcam.mkv"));
    // Both files start at the first screen frame
    assert!(screen.contains("-ss 0") && camera.contains("-ss 0"));
}

/// Without sound and camera only the picture is left. Covers: [F-RL-REC-05]
#[test]
fn the_screen_alone_has_one_output_and_no_sync() {
    let mut only = input(Os::Linux, "x11grab");
    only.tracks.clear();
    only.camera = None;
    let args = argv(&only);
    assert_eq!(args.matches("-map").count(), 1);
    assert!(!args.contains("-isync") && !args.contains("-c:a") && args.ends_with("/r/a.part0.mkv"));
    // A recording without a picture is no Studio recording
    only.recording.options.video_source = String::new();
    assert_eq!(studio_args(&only), None);
}

/// U-K04-4. Covers: [F-RL-REC-05]
#[test]
fn the_join_keeps_every_stream() {
    let join = studio_concat_args("/r/list.txt", "/r/a.joined.mkv").join(" ");
    assert!(join.contains("-map 0 -c copy"), "{join}");
    // The system audio that did not come through FFmpeg goes in front of the microphone, at its own time
    let system = studio_system_args("/r/a.part0.mkv", "/r/a.pcm", 0.25, 128.0, "/r/b.mkv").join(" ");
    assert!(
        system.contains("-itsoffset 0.25 -f s16le -ar 48000 -ac 2 -i /r/a.pcm"),
        "{system}"
    );
    assert!(system.contains("-map 0:v -map 1:a -map 0:a?"), "{system}");
}

/// How long ago the first frame was, from what FFmpeg printed. Covers: [F-RL-REC-04]
#[test]
fn the_age_of_the_first_frame() {
    let frame = |start| FirstFrame {
        input_start_s: start,
        encoded_ms: 500,
    };
    let (uptime, epoch) = (Some(100_600.0), 1_700_000_000_700.0);
    // macOS stamps frames with the time since the start of the computer, the others with the time of day
    assert_eq!(frame(Some(100.0)).age_ms(uptime, epoch), 600.0);
    assert_eq!(frame(Some(1_700_000_000.0)).age_ms(None, epoch), 700.0);
    // A stamp of neither clock says nothing: what was encoded so far is the next best answer
    assert_eq!(frame(Some(0.0)).age_ms(uptime, epoch), 500.0);
    assert_eq!(frame(None).age_ms(uptime, epoch), 500.0);
}

/// IT-U46-1, the argv: the screen of this app takes the place of the device, with the pictures as they are; the hardware encoder gets 0.15
/// bits per pixel, at least 8 Mbit/s. Covers: [F-RL-REC-16]
#[test]
fn the_screen_can_come_from_this_app() {
    let mut own = input(Os::Macos, "avfoundation");
    own.recording.fps = 60.0;
    own.screen = Some(ScreenInput {
        address: "unix:/t/s".into(),
        size: (1920, 1080),
    });
    let args = argv(&own);
    // The sounds and the camera still follow the clock of the screen
    let inputs = "-isync 3 -f test -i SYS -isync 3 -f test -i MIC -isync 3 -f test -i CAM -f matroska -i unix:/t/s -map 3:v";
    assert!(args.starts_with(inputs), "{args}");
    assert!(
        !args.contains("avfoundation") && !args.contains("crop="),
        "{args}"
    );
    assert!(args.contains("-c:v h264_videotoolbox -b:v 18662400 "), "{args}");
    assert!(args.contains(" -r 60 "), "{args}");
    own.screen = Some(ScreenInput {
        address: "unix:/t/s".into(),
        size: (640, 480),
    });
    assert!(argv(&own).contains("-c:v h264_videotoolbox -b:v 8000000 "));
}

/// U-45: the sounds of a Recordly recording lie behind its picture, each as late as it began, and nothing is encoded.
/// Covers: [F-RL-AP-10]
#[test]
fn sounds_beside_a_video_join_it() {
    let sounds = [
        ("system", "a.m4a".to_owned(), 0),
        ("mic", "b.wav".to_owned(), 250),
    ];
    assert_eq!(
        studio_sounds_args("v.mp4", false, &sounds, "out").join(" "),
        "-hide_banner -nostdin -i v.mp4 -i a.m4a -itsoffset 250ms -i b.wav -map 0:v:0 -map 1:a:0 -metadata:s:a:0 title=system \
         -map 2:a:0 -metadata:s:a:1 title=mic -c copy -f matroska -y out"
    );
    // The sound of the video comes first
    let args = studio_sounds_args("v.mp4", true, &sounds[1..], "out").join(" ");
    assert!(
        args.contains("-map 0:v:0 -map 0:a:0 -map 1:a:0 -metadata:s:a:1 title=mic"),
        "{args}"
    );
}
