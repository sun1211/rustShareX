//! Cursor, camera and webcam in the preview and in the exported file (plan v8 U-21, U-25 and U-28), with the real FFmpeg.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::cancel::CancelToken;
use sx_feature_studio::export::{ExportJob, FileKind, export};
use sx_feature_studio::hub::{CropOf, StudioHub};
use sx_feature_studio::open::read_project;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_platform::process::ProcessRunner;
use sx_raster::RgbaImage;
use sx_studio_model::{Clip, FocusSpace, Padding, Project, WebcamFrame, ZoomFocus, ZoomMode, ZoomRegion};

fn ffmpeg() -> Option<String> {
    let found = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    if found.is_none() {
        eprintln!("skipped: no ffmpeg installed");
    }
    found.map(str::to_owned)
}

/// A project of the fixture recording with its cursor, a webcam that started half a second later, and one zoom.
fn project(folder: &Path) -> Project {
    // A folder with the recording, its telemetry and its webcam
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/studio");
    std::fs::create_dir_all(folder).unwrap();
    // The telemetry belongs to a recording by its name
    for (from, to) in [
        ("screen-720p30-10s.mkv", "a.mkv"),
        ("clicks.cursor.json", "a.mkv.cursor.json"),
        ("webcam-320x240-10s.mkv", "a.webcam.mkv"),
    ] {
        std::fs::copy(fixtures.join(from), folder.join(to)).unwrap();
    }
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let mut project = read_project(&NativeFileSystem, &path("a.mkv")).unwrap();
    let editor = &mut project.editor;
    editor.clips = vec![Clip {
        id: "clip-1".into(),
        end_ms: 4000,
        source_start_ms: Some(1000),
        ..Clip::default()
    }];
    editor.zooms = vec![ZoomRegion {
        id: "zoom-1".into(),
        start_ms: 200,
        end_ms: 3800,
        mode: Some(ZoomMode::Manual),
        focus: ZoomFocus { cx: 0.4, cy: 0.4 },
        focus_space: Some(FocusSpace::Viewport),
        ..ZoomRegion::default()
    }];
    editor.webcam.enabled = true;
    editor.webcam.source_path = Some(path("a.webcam.mkv"));
    editor.webcam.time_offset_ms = 500;
    editor.webcam.preview_frame = WebcamFrame::Standard;
    project
}

/// The preview at `ms`, after a seek.
fn preview(hub: &StudioHub, ms: u64) -> RgbaImage {
    hub.seek(ms);
    let limit = Instant::now() + Duration::from_secs(20);
    // The worker needs a moment
    loop {
        // The picture asked for, not the one before
        if let Some(preview) = hub.preview().filter(|preview| preview.time_ms == ms) {
            return (*preview.picture).clone();
        }
        assert!(Instant::now() < limit, "no picture at {ms} ms");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Mean difference of all colour values.
fn difference(one: &[u8], other: &[u8]) -> f64 {
    assert_eq!(one.len(), other.len());
    let sum: u64 = one
        .iter()
        .zip(other)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f64 / one.len() as f64
}

/// The file shows what the preview shows, with the cursor, inside the zoom and with the webcam; each of them can be seen.
/// Covers: [F-RL-LK-05, F-RL-LK-08, F-RL-LK-11, F-RL-EX-01]
#[test]
fn the_file_shows_the_whole_scene_of_the_preview() {
    // Nothing to test without it
    let Some(ffmpeg) = ffmpeg() else {
        // `ffmpeg` said so in the log
        return;
    };
    let folder = std::env::temp_dir().join(format!("sx-studio-scene-{}", std::process::id()));
    let mut project = project(&folder);
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
    let hub = StudioHub::new(
        Arc::clone(&runner),
        Arc::new(NativeFileSystem),
        Arc::new(|_| None),
    );
    hub.open(&ffmpeg, &mut project).unwrap();
    let output = folder.join("a.mp4");
    let job = ExportJob {
        ffmpeg: ffmpeg.clone(),
        project: project.clone(),
        // The size of the preview
        longest: Some(960),
        fps: 30,
        output: output.to_string_lossy().into_owned(),
        captions: false,
        kind: FileKind::Mp4(sx_ffmpeg::Packing::Steady),
    };
    export(
        &runner,
        &NativeFileSystem,
        &job,
        &CancelToken::default(),
        &mut |_| (),
    )
    .unwrap();
    let file = sx_feature_studio::decode::FrameSource::open(runner, &ffmpeg, &output).unwrap();
    // Before the zoom, on its way, inside of it and at its end
    for ms in [0, 700, 2000, 3500] {
        let shown = preview(&hub, ms);
        let written = file.frame_at(ms, (shown.width(), shown.height())).unwrap();
        let far = difference(shown.data(), &written.rgba);
        assert!(far < 4.0, "at {ms} ms: {far:.2}");
    }
    // Without one of the three the picture is another one
    let whole = preview(&hub, 2000);
    let without = |change: &dyn Fn(&mut Project)| {
        let mut other = project.clone();
        change(&mut other);
        hub.update(&other.editor).unwrap();
        // Another place first, so the old picture is not taken for the new one
        preview(&hub, 100);
        difference(whole.data(), preview(&hub, 2000).data())
    };
    let nothing = without(&|_| ());
    let cursor = without(&|project| project.editor.cursor.show_cursor = false);
    let zoom = without(&|project| project.editor.zooms.clear());
    let webcam = without(&|project| project.editor.webcam.enabled = false);
    assert_eq!(nothing, 0.0);
    assert!(
        cursor > 0.05 && zoom > 5.0 && webcam > 3.0,
        "{cursor:.2} {zoom:.2} {webcam:.2}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

/// A video behind the recording moves, starts again at its end, and looks the same in the preview and in the file.
/// Covers: [F-RL-LK-01][F-RL-EX-01]
#[test]
fn a_video_behind_the_recording_repeats() {
    // Nothing to test without it
    let Some(ffmpeg) = ffmpeg() else {
        // `ffmpeg` said so in the log
        return;
    };
    let folder = std::env::temp_dir().join(format!("sx-studio-behind-{}", std::process::id()));
    let mut project = project(&folder);
    // One second that gets brighter
    let behind = folder.join("behind.mkv");
    let made = std::process::Command::new(&ffmpeg)
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("color=black:s=320x180:r=30:d=1,format=gray,geq=lum='N*8'")
        .args(["-c:v", "ffv1"])
        .arg(&behind)
        .status()
        .unwrap();
    assert!(made.success());
    let editor = &mut project.editor;
    editor.zooms.clear();
    editor.webcam.enabled = false;
    editor.frame.wallpaper = behind.to_string_lossy().into_owned();
    editor.frame.padding = Padding::all(100.0);
    let runner: Arc<dyn ProcessRunner> = Arc::new(NativeProcessRunner);
    let hub = StudioHub::new(
        Arc::clone(&runner),
        Arc::new(NativeFileSystem),
        Arc::new(|_| None),
    );
    hub.open(&ffmpeg, &mut project).unwrap();
    // The first pixel is in the corner, where only the background is
    let corner = |ms: u64| preview(&hub, ms).data()[0];
    let (early, late, again) = (corner(200), corner(800), corner(1200));
    assert!(late > early + 80, "{early} {late}");
    assert!(again.abs_diff(early) <= 8, "{early} {again}");
    let output = folder.join("behind.mp4");
    let job = ExportJob {
        ffmpeg: ffmpeg.clone(),
        project: project.clone(),
        longest: Some(320),
        fps: 30,
        output: output.to_string_lossy().into_owned(),
        captions: false,
        kind: FileKind::Mp4(sx_ffmpeg::Packing::Steady),
    };
    export(
        &runner,
        &NativeFileSystem,
        &job,
        &CancelToken::default(),
        &mut |_| (),
    )
    .unwrap();
    let file = sx_feature_studio::decode::FrameSource::open(runner, &ffmpeg, &output).unwrap();
    // The same times in the file
    for (ms, shown) in [(200, early), (800, late), (1200, again)] {
        let written = file.frame_at(ms, file.size()).unwrap().rgba[0];
        assert!(written.abs_diff(shown) <= 10, "at {ms} ms: {written} {shown}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// The crop editor of the webcam shows all of its picture at the playhead, and the playhead stays. Covers: [F-RL-LK-11]
#[test]
fn the_crop_editor_shows_the_whole_webcam() {
    // Nothing to test without it
    let Some(ffmpeg) = ffmpeg() else {
        // `ffmpeg` said so in the log
        return;
    };
    let folder = std::env::temp_dir().join(format!("sx-studio-webcam-crop-{}", std::process::id()));
    let mut project = project(&folder);
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        Arc::new(NativeFileSystem),
        Arc::new(|_| None),
    );
    hub.open(&ffmpeg, &mut project).unwrap();
    let scene = preview(&hub, 2000);
    assert_eq!(hub.webcam_size(), Some((320, 240)));
    hub.set_cropping(Some(CropOf::Webcam));
    let limit = Instant::now() + Duration::from_secs(20);
    // The worker needs a moment
    while hub.preview().is_none_or(|one| one.picture.width() != 320) {
        assert!(Instant::now() < limit, "no webcam picture");
        std::thread::sleep(Duration::from_millis(20));
    }
    let all = hub.preview().unwrap();
    assert_eq!(
        (all.picture.height(), all.time_ms, hub.position_ms()),
        (240, 2000, 2000)
    );
    hub.set_cropping(None);
    // The scene is back
    while hub.preview().is_none_or(|one| one.picture.width() == 320) {
        assert!(Instant::now() < limit, "no scene");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        difference(scene.data(), hub.preview().unwrap().picture.data()),
        0.0
    );
    std::fs::remove_dir_all(folder).unwrap();
}
