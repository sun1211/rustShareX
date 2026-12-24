//! The editor without its window: what opens, what the preview shows and how playback moves (plan v8 K-08), against a real
//! FFmpeg and the recording of `fixtures/studio`. Without an installed FFmpeg the tests say so and stop.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_beautify::BackgroundSources;
use sx_contracts::origin::Origin;
use sx_feature_studio::decode::FrameSource;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::{Studio, StudioState, StudioStatus};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;
use sx_raster::RgbaImage;
use sx_studio_model::{Padding, SessionManifest};
use sx_studio_scene::{SceneRenderer, canvas_size};

/// The first installed FFmpeg of the usual places.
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
        eprintln!("skipped: no FFmpeg installed");
    }
    found.map(str::to_owned)
}

fn recording() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/studio/screen-720p30-10s.mkv")
        .canonicalize()
        .unwrap()
}

struct Rig {
    k: TestKernel,
    hub: Arc<StudioHub>,
    fs: Arc<MemoryFileSystem>,
}

/// The feature over real processes and files in memory; FFmpeg reads the recording from the disk itself.
fn rig(ffmpeg: Option<String>) -> Rig {
    let fs = Arc::new(MemoryFileSystem::new());
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        fs.clone(),
        Arc::new(move |_| ffmpeg.clone()),
    );
    let k = TestKernel::with(KernelBuilder::new().add(Studio::new(Arc::clone(&hub))))
        .platform(fake_platform())
        .start()
        .unwrap();
    Rig { k, hub, fs }
}

impl Rig {
    fn run(&mut self, id: &str, params: Value) -> Value {
        let out = self.k.dispatch_as(Origin::Ui, id, params).unwrap().output;
        self.k.settle().unwrap();
        out
    }

    /// Opens the session of the recording, as the recorder leaves it, for a recorded window.
    fn open_session(&mut self) {
        let video = recording();
        let manifest = SessionManifest::path_for(&video.to_string_lossy());
        self.fs.seed(
            Path::new(&manifest),
            br#"{"version":2,"videoFileName":"screen-720p30-10s.mkv","captureSourceKind":"window"}"#,
        );
        self.run("studio.open", json!({ "path": manifest }));
    }

    fn state(&self) -> StudioState {
        self.k.view().get::<StudioState>().unwrap().clone()
    }

    fn until(&self, what: &str, holds: impl Fn(&StudioHub) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(20);
        // Polls until it holds
        while !holds(&self.hub) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// E-K08-2 without the window: the picture at 2.0 s is the scene drawn from frame 60. A recorded window starts with padding.
/// Covers: [F-RL-AP-07]
#[test]
fn a_seek_shows_the_scene_of_that_frame() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let mut r = rig(Some(program.clone()));
    r.open_session();
    let state = r.state();
    assert_eq!(state.status, StudioStatus::Ready);
    assert_eq!(state.name, "screen-720p30-10s");
    let look = state.project.clone().unwrap().editor.frame.clone();
    assert_eq!(look.padding, Padding::all(25.0));
    r.run("studio.seek", json!({ "ms": 2000 }));
    r.until("the picture at 2 s", |hub| {
        hub.preview().is_some_and(|p| p.time_ms == 2000)
    });
    let shown = r.hub.preview().unwrap();

    // The same picture made by hand: frame 60 of 30 a second
    let source = FrameSource::open(Arc::new(NativeProcessRunner), &program, &recording()).unwrap();
    let canvas = canvas_size(&look, source.size(), Some(960));
    let size = shown.decoded;
    let frame = source.frame_at(2000, size).unwrap();
    assert_eq!(frame.number, 60);
    let frame = RgbaImage::new(size.0, size.1, frame.rgba.clone()).unwrap();
    let expected = SceneRenderer::new(&look, &BackgroundSources::default(), source.size(), canvas)
        .unwrap()
        .render(&frame, 2000.0, &[])
        .unwrap();
    assert!(*shown.picture == expected);
}

/// Play moves on in real time, a pause holds the place, and the end stops playback on the last moment.
/// Covers: [F-RL-AP-07]
#[test]
fn playback_runs_in_real_time_and_stops_at_the_end() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let mut r = rig(Some(program));
    r.open_session();
    r.run("studio.play", json!({}));
    r.until("movement", |hub| hub.position_ms() > 300);
    let (at, began) = (r.hub.position_ms(), Instant::now());
    r.until("one more second", |hub| {
        // Somebody must look, or playback stops by itself
        hub.preview();
        hub.position_ms() >= at + 1000
    });
    let took = began.elapsed().as_millis();
    assert!((900..1400).contains(&took), "one second of video took {took} ms");
    // The same command pauses
    r.run("studio.play", json!({}));
    let held = r.hub.position_ms();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!((r.hub.playing(), r.hub.position_ms()), (false, held));
    // The last half second
    r.run("studio.seek", json!({ "ms": 9500 }));
    r.run("studio.play", json!({ "playing": true }));
    r.until("the end", |hub| {
        hub.preview();
        !hub.playing()
    });
    assert_eq!(r.hub.position_ms(), r.state().duration_ms);
    // Play at the end begins again
    r.run("studio.play", json!({ "playing": true }));
    r.until("the start", |hub| hub.position_ms() < 5000);
}

/// A seek past the end stops at the end. Covers: [F-RL-AP-07]
#[test]
fn a_seek_stays_inside_the_recording() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let mut r = rig(Some(program));
    r.open_session();
    let end = r.state().duration_ms;
    r.run("studio.seek", json!({ "ms": 99_000 }));
    assert_eq!(r.hub.position_ms(), end);
    let said = r.run("studio.state", json!({}));
    assert_eq!(said["positionMs"], end);
    assert_eq!(said["status"], "ready");
}

/// RL-AP-08: a project or a video opens in the editor; without a path the window shows Home.
/// Covers: [F-RL-AP-08]
#[test]
fn a_path_opens_the_editor_and_none_opens_home() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let mut r = rig(Some(program));
    r.run("studio.open", json!({}));
    assert_eq!((r.state().opens, r.state().status), (1, StudioStatus::Home));
    // A plain video starts with a default project
    r.run("studio.open", json!({ "path": recording() }));
    assert_eq!((r.state().opens, r.state().status), (2, StudioStatus::Ready));
    // A project file brings its edits; its recording is named relative to it
    let project = recording().with_file_name("project-v1.sxstudio");
    r.fs.seed(&project, &std::fs::read(&project).unwrap());
    r.run("studio.open", json!({ "path": project }));
    assert_eq!((r.state().opens, r.state().status), (3, StudioStatus::Ready));
    assert_eq!(r.state().project.unwrap().editor.frame.aspect_ratio, "16:9");
    assert_eq!(r.state().name, "project-v1");
}

/// What cannot be opened says why and keeps the window usable. Covers: [F-RL-AP-08]
#[test]
fn what_cannot_be_opened_says_why() {
    let mut none = rig(None);
    none.run("studio.open", json!({ "path": recording() }));
    assert_eq!(none.state().status, StudioStatus::Failed("studio-failed-ffmpeg"));
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let mut r = rig(Some(program));
    r.run("studio.open", json!({ "path": "/nowhere/gone.session.json" }));
    assert_eq!(r.state().status, StudioStatus::Failed("studio-failed-read"));
    r.fs.seed(Path::new("/v/broken.sxstudio"), b"not a project");
    r.run("studio.open", json!({ "path": "/v/broken.sxstudio" }));
    assert_eq!(r.state().status, StudioStatus::Failed("studio-failed-read"));
    r.run("studio.open", json!({ "path": "/v/no-video.mkv" }));
    assert_eq!(r.state().status, StudioStatus::Failed("studio-failed-video"));
    // The controls do nothing harmful without a recording
    r.run("studio.play", json!({}));
    r.run("studio.seek", json!({ "ms": 5 }));
    assert!(!r.hub.playing());
}

/// Nobody looks at the pictures: playback stops by itself, so a closed window costs nothing.
/// Covers: [F-RL-AP-07]
#[test]
fn playback_without_a_viewer_stops() {
    // Nothing to test without it
    let Some(program) = ffmpeg() else { return };
    let mut r = rig(Some(program));
    r.open_session();
    r.run("studio.play", json!({}));
    r.until("the stop", |hub| !hub.playing());
    assert!(r.hub.position_ms() < 5000, "{}", r.hub.position_ms());
}
