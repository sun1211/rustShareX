//! Ported from `$TS packages/core/test/services/video-tools-service.test.ts` (probe and convert; the trimmer is
//! R8-08).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod video_common;

use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_feature_tools_video::converter::{convert, probe};
use sx_feature_tools_video::run::last_error_line;
use sx_feature_tools_video::video_tools::{Failure, Refusal};
use sx_ffmpeg::ConverterOptions;
use sx_ffmpeg::ConverterVideoCodec;
use video_common::{Script, rig};

/// The conversion the `$TS` tests run.
fn options() -> ConverterOptions {
    ConverterOptions {
        input_file_path: "/v/in.mp4".to_owned(),
        output_file_path: "/v/out.webm".to_owned(),
        video_codec: ConverterVideoCodec::Vp9,
        video_quality: 30.0,
        video_quality_use_bitrate: false,
        video_quality_bitrate: 3000.0,
        use_custom_arguments: false,
        custom_arguments: String::new(),
    }
}

/// Covers: [F-T-18][FS-15-11]
#[test]
fn video_probe_reads_duration_size_codecs_and_frame_rate() {
    // A readable clip: every field of the details is read
    let r = rig(Script::default(), Some("/ff"));
    let info = probe(&r.deps, "/v/in.mp4", &CancelToken::default()).unwrap();
    assert_eq!(info.duration_seconds, 10.0);
    assert_eq!(
        (info.width, info.height, info.fps),
        (Some(640), Some(360), Some(25.0))
    );
    assert_eq!(
        (info.video_codec.as_deref(), info.audio_codec.as_deref()),
        (Some("h264"), Some("aac"))
    );
    assert_eq!(info.file_name, "in.mp4");
    assert_eq!(r.ffmpeg.argvs()[0], ["-hide_banner", "-i", "/v/in.mp4"]);
    // A file that is no media gives nothing
    let unreadable = rig(
        Script {
            unreadable: true,
            ..Script::default()
        },
        Some("/ff"),
    );
    assert_eq!(probe(&unreadable.deps, "/v/x.txt", &CancelToken::default()), None);
    // No FFmpeg gives nothing and starts nothing
    let missing = rig(Script::default(), None);
    assert_eq!(probe(&missing.deps, "/v/in.mp4", &CancelToken::default()), None);
    assert!(missing.ffmpeg.argvs().is_empty());
}

/// Covers: [F-T-18][FS-15-11]
#[test]
fn video_convert_uses_the_planner_argv_reports_progress_and_ends_at_100() {
    let r = rig(Script::default(), Some("/ff"));
    let mut progress = Vec::new();
    let output = convert(&r.deps, &options(), &CancelToken::default(), &mut |p| {
        progress.push(p.round() as u32)
    })
    .unwrap();
    assert_eq!(output, "/v/out.webm");
    // 2.5 s and 5 s of 10 s, then the end
    assert_eq!(progress, [25, 50, 100]);
    let argv = &r.ffmpeg.argvs()[1];
    assert_eq!(
        argv[..5],
        ["-hide_banner", "-nostdin", "-progress", "pipe:1", "-nostats"]
    );
    assert!(argv.iter().any(|a| a == "libvpx-vp9"));
    assert_eq!(argv.last().unwrap(), "/v/out.webm");
    assert!(r.fs.exists(std::path::Path::new("/v/out.webm")));
}

/// Covers: [F-T-18][FS-15-11]
#[test]
fn video_convert_failure_shows_the_last_error_line() {
    let r = rig(
        Script {
            fail: true,
            ..Script::default()
        },
        Some("/ff"),
    );
    let failure = convert(&r.deps, &options(), &CancelToken::default(), &mut |_| {}).unwrap_err();
    assert_eq!(failure, Failure::Failed("Error opening output file".to_owned()));
    // A failed run leaves no output
    assert!(!r.fs.exists(std::path::Path::new("/v/out.webm")));
}

/// Covers: [F-T-18][FS-15-11]
#[test]
fn video_convert_stop_and_missing_ffmpeg_are_told_apart_from_failure() {
    // A stop that came first starts nothing
    let r = rig(Script::default(), Some("/ff"));
    let token = CancelToken::default();
    token.cancel();
    assert_eq!(
        convert(&r.deps, &options(), &token, &mut |_| {}).unwrap_err(),
        Failure::Refused(Refusal::Cancelled)
    );
    assert!(r.ffmpeg.argvs().is_empty());
    // No FFmpeg is a refusal, not a failure
    let missing = rig(Script::default(), None);
    assert_eq!(
        convert(&missing.deps, &options(), &CancelToken::default(), &mut |_| {}).unwrap_err(),
        Failure::Refused(Refusal::Ffmpeg)
    );
    assert!(missing.ffmpeg.argvs().is_empty());
}

/// Covers: [F-T-18][FS-15-11]
#[test]
fn video_last_error_line_prefers_the_line_that_explains_the_failure() {
    assert_eq!(
        last_error_line("a\nsomething failed here\nlast"),
        "something failed here"
    );
    assert_eq!(last_error_line("a\nb"), "b");
    assert_eq!(last_error_line(""), "FFmpeg failed.");
}

/// Covers: [F-T-18][FS-15-11]
#[test]
fn video_convert_to_an_unreadable_input_still_runs_without_progress() {
    // The probe cannot read the file, so no duration: the conversion runs and only the end is reported
    let r = rig(
        Script {
            unreadable: true,
            ..Script::default()
        },
        Some("/ff"),
    );
    let mut progress = Vec::new();
    let output = convert(&r.deps, &options(), &CancelToken::default(), &mut |p| {
        progress.push(p.round() as u32)
    })
    .unwrap();
    assert_eq!(output, "/v/out.webm");
    assert_eq!(progress, [100]);
}
