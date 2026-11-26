//! Ported from `$TS packages/core/test/services/video-thumbnailer-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod video_common;

use std::path::Path;
use sx_contracts::cancel::{Cancel, CancelSource, CancelToken};
use sx_feature_tools_video::thumbnailer::create;
use sx_feature_tools_video::video_tools::{Failure, Refusal};
use sx_tools_data::video::{ThumbnailLocation, VideoThumbnailOptions};
use video_common::{Composer, Script, rig, rig_with};

/// The `$TS` test options: three separate frames next to the video.
fn options() -> VideoThumbnailOptions {
    VideoThumbnailOptions {
        thumbnail_count: 3,
        image_format: "PNG".to_owned(),
        combine_screenshots: false,
        output_location: ThumbnailLocation::ParentFolder,
        default_output_directory: Some("/shots".to_owned()),
        ..VideoThumbnailOptions::default()
    }
}

/// Covers: [F-T-20]
#[test]
fn video_thumbnails_grab_one_frame_per_slice_next_to_the_video_and_report_progress() {
    let r = rig(Script::default(), Some("/ff"));
    let mut progress = Vec::new();
    let files = create(
        &r.deps,
        "/v/clip.mp4",
        &options(),
        &CancelToken::default(),
        &mut |p| progress.push(p.round() as u32),
    )
    .unwrap();
    // Seeks at 3, 6 and 9 s; files named clip-<s>.png in the video's folder
    assert_eq!(files, ["/v/clip-3.png", "/v/clip-6.png", "/v/clip-9.png"]);
    assert_eq!(progress, [33, 67, 100]);
    assert_eq!(
        r.ffmpeg.argvs()[1],
        [
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            "3",
            "-i",
            "/v/clip.mp4",
            "-f",
            "image2",
            "-vframes",
            "1",
            "-y",
            "/v/clip-3.png"
        ]
    );
}

/// Covers: [F-T-20]
#[test]
fn video_thumbnails_combine_into_one_sheet_drop_the_frames_unless_kept_and_add_the_info() {
    // A combined sheet with the info header
    let combined = VideoThumbnailOptions {
        combine_screenshots: true,
        add_video_info: true,
        ..options()
    };
    let r = rig(Script::default(), Some("/ff"));
    // One run without keeping the frames
    let files = create(
        &r.deps,
        "/v/clip.mp4",
        &combined,
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(files, ["/v/clip_Thumbnail.png"]);
    assert!(!r.fs.exists(Path::new("/v/clip-3.png")));
    assert!(r.fs.exists(Path::new("/v/clip_Thumbnail.png")));
    let seen = r.composer.seen.lock().unwrap();
    assert_eq!((seen[0].frames, seen[0].stamps.clone()), (3, vec![3, 6, 9]));
    assert!(seen[0].info.as_deref().unwrap().contains("Filename: clip.mp4"));
    drop(seen);
    // Kept frames stay, and no info is drawn when it is off
    let kept = rig(Script::default(), Some("/ff"));
    let options = VideoThumbnailOptions {
        keep_screenshots: true,
        add_video_info: false,
        ..combined
    };
    create(
        &kept.deps,
        "/v/clip.mp4",
        &options,
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap();
    assert!(kept.fs.exists(Path::new("/v/clip-3.png")));
    assert_eq!(kept.composer.seen.lock().unwrap()[0].info, None);
}

/// Covers: [F-T-20]
#[test]
fn video_thumbnails_skip_frames_that_were_not_written_and_fail_when_none_was() {
    // Only the first grab writes its file
    let some = rig(
        Script {
            frames_written: Some(1),
            ..Script::default()
        },
        Some("/ff"),
    );
    let files = create(
        &some.deps,
        "/v/clip.mp4",
        &options(),
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(files, ["/v/clip-3.png"]);
    // No grab writes: one failure with the original's sentence
    let none = rig(
        Script {
            frames_written: Some(0),
            ..Script::default()
        },
        Some("/ff"),
    );
    // No frame at all is a failure with the explaining sentence
    let Failure::Failed(message) = create(
        &none.deps,
        "/v/clip.mp4",
        &options(),
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap_err() else {
        panic!("expected a failure");
    };
    assert!(message.contains("No thumbnails were created"), "{message}");
}

/// Covers: [F-T-20]
#[test]
fn video_thumbnails_missing_ffmpeg_stop_and_unreadable_video_are_told_apart() {
    // No FFmpeg: a refusal, nothing started
    let missing = rig(Script::default(), None);
    assert_eq!(
        create(
            &missing.deps,
            "/v/clip.mp4",
            &options(),
            &CancelToken::default(),
            &mut |_| {}
        )
        .unwrap_err(),
        Failure::Refused(Refusal::Ffmpeg)
    );
    assert!(missing.ffmpeg.argvs().is_empty());
    // A stop that came first starts nothing
    let stopped = rig(Script::default(), Some("/ff"));
    let token = CancelToken::default();
    token.cancel();
    assert_eq!(
        create(&stopped.deps, "/v/clip.mp4", &options(), &token, &mut |_| {}).unwrap_err(),
        Failure::Refused(Refusal::Cancelled)
    );
    assert!(token.is_cancelled() && stopped.ffmpeg.argvs().is_empty());
    // A video FFmpeg cannot read fails without a single grab
    let unreadable = rig(
        Script {
            unreadable: true,
            ..Script::default()
        },
        Some("/ff"),
    );
    let failure = create(
        &unreadable.deps,
        "/v/x.txt",
        &options(),
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap_err();
    assert!(matches!(failure, Failure::Failed(_)), "{failure:?}");
    assert_eq!(unreadable.ffmpeg.argvs().len(), 1);
}

/// Covers: [F-T-20]
#[test]
fn video_thumbnails_write_into_the_default_folder_when_that_is_the_location() {
    let r = rig(Script::default(), Some("/ff"));
    let options = VideoThumbnailOptions {
        output_location: ThumbnailLocation::DefaultFolder,
        thumbnail_count: 1,
        ..options()
    };
    let files = create(
        &r.deps,
        "/v/clip.mp4",
        &options,
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(files, ["/shots/clip-10.png"]);
}

/// Covers: [F-T-20]
#[test]
fn video_thumbnails_a_failed_sheet_is_a_failure_and_keeps_the_frames() {
    // The composer cannot draw: the frames stay so nothing the user could use is lost
    let r = rig_with(
        Script::default(),
        Some("/ff"),
        Composer {
            fail: true,
            ..Composer::default()
        },
    );
    let combined = VideoThumbnailOptions {
        combine_screenshots: true,
        ..options()
    };
    let failure = create(
        &r.deps,
        "/v/clip.mp4",
        &combined,
        &CancelToken::default(),
        &mut |_| {},
    )
    .unwrap_err();
    assert_eq!(
        failure,
        Failure::Failed("The thumbnail sheet could not be created.".to_owned())
    );
    assert!(r.fs.exists(Path::new("/v/clip-3.png")));
}
