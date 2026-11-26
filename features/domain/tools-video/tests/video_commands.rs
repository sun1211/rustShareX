//! The `video_tools.*` commands on the test kernel: a conversion and a thumbnail run end to end through the job pool.
//! Extends the `$TS` converter and thumbnailer cases with the command-level paths (disabled, stop, missing FFmpeg).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod video_common;

use serde_json::json;
use sx_contracts::origin::Origin;
use sx_feature_tools_video::video_tools::VideoTools;
use sx_feature_tools_video::video_tools::state::VideoState;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};
use video_common::{Script, rig};

/// Starts a kernel around a rig; `located` is where FFmpeg is.
fn start(located: Option<&'static str>) -> (TestKernel, video_common::Rig) {
    let r = rig(Script::default(), located);
    // The feature gets its own copy of the deps handles
    let deps = sx_feature_tools_video::video_tools::VideoDeps {
        fs: r.deps.fs.clone(),
        process: r.deps.process.clone(),
        ffmpeg: r.deps.ffmpeg.clone(),
        composer: r.deps.composer.clone(),
        random: r.deps.random.clone(),
        expand: r.deps.expand.clone(),
    };
    let k = TestKernel::with(KernelBuilder::new().add(VideoTools::new(deps)))
        .platform(fake_platform())
        .start()
        .unwrap();
    (k, r)
}

/// The convert parameters of a plain run.
fn convert_params() -> serde_json::Value {
    json!({"input": "/v/clip.mp4", "output": "/v/clip.mkv", "codec": 0, "quality": 5.0, "useBitrate": false, "bitrate": 0.0})
}

/// Covers: [F-T-18]
#[test]
fn video_tools_convert_runs_as_a_job_and_ends_done() {
    let (mut k, _r) = start(Some("/ff"));
    k.dispatch_as(Origin::Ui, "video_tools.convert", convert_params())
        .unwrap();
    k.settle().unwrap();
    // The completion command moved the state to done at 100
    let view = k.view();
    let s = view.get::<VideoState>().unwrap();
    assert_eq!(s.converter.status, "done");
    assert_eq!(s.converter.progress, 100);
    assert_eq!(s.converter.files, vec!["/v/clip.mkv".to_owned()]);
}

/// Covers: [F-T-18]
#[test]
fn video_tools_convert_without_ffmpeg_is_no_ffmpeg_and_junk_is_refused() {
    let (mut k, _r) = start(None);
    k.dispatch_as(Origin::Ui, "video_tools.convert", convert_params())
        .unwrap();
    k.settle().unwrap();
    assert_eq!(k.view().get::<VideoState>().unwrap().converter.status, "noffmpeg");
    // An empty output is the form's disabled state
    let mut bad = convert_params();
    bad["output"] = json!("");
    let refused = k.dispatch_as(Origin::Ui, "video_tools.convert", bad);
    assert!(matches!(refused, Err(CommandError::Disabled(_))), "{refused:?}");
    // A codec outside the list is junk
    let mut junk = convert_params();
    junk["codec"] = json!(999);
    let refused = k.dispatch_as(Origin::Ui, "video_tools.convert", junk);
    assert!(
        matches!(refused, Err(CommandError::InvalidParams(_))),
        "{refused:?}"
    );
}

/// Covers: [F-T-18]
#[test]
fn video_tools_stop_without_a_run_is_disabled() {
    // Nothing runs yet
    let (mut k, _r) = start(Some("/ff"));
    // Converter stop is refused
    let refused = k.dispatch_as(Origin::Ui, "video_tools.stop_convert", json!({}));
    assert!(matches!(refused, Err(CommandError::Disabled(_))), "{refused:?}");
    // Thumbnailer stop is refused
    let refused = k.dispatch_as(Origin::Ui, "video_tools.stop_thumbnails", json!({}));
    assert!(matches!(refused, Err(CommandError::Disabled(_))), "{refused:?}");
}

/// Covers: [F-T-20]
#[test]
fn video_tools_thumbnails_run_as_a_job_and_list_the_files() {
    let (mut k, _r) = start(Some("/ff"));
    k.dispatch_as(
        Origin::Ui,
        "video_tools.thumbnails",
        json!({"path": "/v/clip.mp4", "location": "parent", "count": 3, "combine": false}),
    )
    .unwrap();
    k.settle().unwrap();
    // Three frames next to the video
    let view = k.view();
    let s = view.get::<VideoState>().unwrap();
    assert_eq!(s.thumbnailer.status, "done");
    assert_eq!(s.thumbnailer.files.len(), 3);
    // An unknown location is junk
    let refused = k.dispatch_as(
        Origin::Ui,
        "video_tools.thumbnails",
        json!({"path": "/v/clip.mp4", "location": "moon"}),
    );
    assert!(
        matches!(refused, Err(CommandError::InvalidParams(_))),
        "{refused:?}"
    );
}

/// Covers: [F-T-20]
#[test]
fn video_tools_inspect_shows_no_paths() {
    let (mut k, _r) = start(Some("/ff"));
    k.dispatch_as(Origin::Ui, "video_tools.convert", convert_params())
        .unwrap();
    k.settle().unwrap();
    // Paths are user content and stay out of the inspect dump (convention §13)
    let dump = k.view().inspect().to_string();
    assert!(!dump.contains("clip.mkv"), "{dump}");
}
