//! The project as a file: what opens where, autosave, the question before something is lost and a missing recording (plan v8 U-39),
//! over real files and a real FFmpeg. Without an installed FFmpeg the tests say so and stop.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::image::{EncodedImage, ImageFormat};
use sx_contracts::origin::Origin;
use sx_feature_studio::commands::Desktop;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::project::AUTOSAVE;
use sx_feature_studio::{Studio, StudioState, StudioStatus};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::capture::{DesktopWallpaper, WallpaperLayout};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeCursorAndWallpaper, RecordingLauncher, ScriptedDialogs};
use sx_platform::fs::{DirEntry, FileStat, FileSystem};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;

/// The real files, with saves that can be slow or fail.
#[derive(Default)]
struct Disk {
    /// Saves that were begun.
    begun: AtomicUsize,
    /// Every save waits while the test holds this.
    slow: Mutex<()>,
    full: AtomicBool,
}

impl FileSystem for Disk {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        NativeFileSystem.read(path)
    }
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        // Only projects count: the library and the pictures have files of their own
        if path.extension().is_none_or(|end| end != "sxstudio") {
            return NativeFileSystem.write_atomic(path, bytes, keep_backup);
        }
        self.begun.fetch_add(1, Ordering::SeqCst);
        drop(self.slow.lock().unwrap());
        // As when no space is left
        if self.full.load(Ordering::SeqCst) {
            return Err(PlatformError::Io("no space left".into()));
        }
        NativeFileSystem.write_atomic(path, bytes, keep_backup)
    }
    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        NativeFileSystem.write_if_absent(path, bytes)
    }
    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        NativeFileSystem.append(path, bytes)
    }
    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        NativeFileSystem.copy(from, to)
    }
    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        NativeFileSystem.list(path)
    }
    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        NativeFileSystem.stat(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        NativeFileSystem.rename(from, to)
    }
    fn delete(&self, path: &Path) -> PlatformResult<()> {
        NativeFileSystem.delete(path)
    }
    fn trash(&self, path: &Path) -> PlatformResult<()> {
        NativeFileSystem.trash(path)
    }
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        NativeFileSystem.create_dir_all(path)
    }
    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        NativeFileSystem.free_space(path)
    }
}

struct Rig {
    k: TestKernel,
    hub: Arc<StudioHub>,
    disk: Arc<Disk>,
    dialogs: Arc<ScriptedDialogs>,
    wallpaper: FakeCursorAndWallpaper,
    /// A folder of its own with the fixture recording `take.mkv`.
    folder: PathBuf,
}

/// The feature over the disk. `None` without FFmpeg.
fn rig(name: &str) -> Option<Rig> {
    // Real FFmpeg, from one of its usual places
    let ffmpeg = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    let Some(ffmpeg) = ffmpeg else {
        eprintln!("skipped: no FFmpeg installed");
        return None;
    };
    let folder = std::env::temp_dir().join(format!("sx-studio-project-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(fixture("screen-720p30-10s.mkv"), folder.join("take.mkv")).unwrap();
    let disk = Arc::new(Disk::default());
    let hub = StudioHub::new(
        Arc::new(NativeProcessRunner),
        disk.clone(),
        Arc::new(move |_| Some(ffmpeg.to_owned())),
    );
    let dialogs = Arc::new(ScriptedDialogs::default());
    let wallpaper = FakeCursorAndWallpaper::new();
    let desktop = Desktop {
        wallpaper: Arc::new(wallpaper.clone()),
        dialogs: dialogs.clone(),
        launcher: Arc::new(RecordingLauncher::default()),
    };
    let studio = Studio::new(Arc::clone(&hub))
        .with_personal_folder(&folder)
        .with_desktop(desktop);
    let k = TestKernel::with(KernelBuilder::new().add(studio))
        .platform(fake_platform())
        .start()
        .unwrap();
    Some(Rig {
        k,
        hub,
        disk,
        dialogs,
        wallpaper,
        folder,
    })
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/studio")
        .join(name)
}

impl Rig {
    /// Runs a command without waiting for its jobs.
    fn send(&mut self, id: &str, params: Value) {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap();
    }

    fn run(&mut self, id: &str, params: Value) {
        self.send(id, params);
        self.k.settle().unwrap();
    }

    fn open(&mut self, file: &str) {
        let path = self.folder.join(file);
        self.run("studio.open", json!({ "path": path }));
    }

    /// Splits the clip at `at`.
    fn split(&mut self, at: i64) {
        self.send("studio.edit", json!({ "op": "splitClip", "at": at }));
    }

    fn state(&self) -> StudioState {
        self.k.view().get::<StudioState>().unwrap().clone()
    }

    /// Saves the open recording as `name`.
    fn name_it(&mut self, name: &str) -> PathBuf {
        let path = self.folder.join(name);
        self.dialogs.answer_save(Some(path.clone()));
        self.run("studio.save", json!({}));
        path
    }

    /// Lets `time` pass without waiting for the disk.
    fn pass(&mut self, time: Duration) {
        self.k.clock().advance(time);
        self.k.dispatcher().pump(64);
    }

    fn begun(&self) -> usize {
        self.disk.begun.load(Ordering::SeqCst)
    }
}

/// Waits for `holds`.
fn until(what: &str, holds: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    // Polls until it holds
    while !holds() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn stored(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn clip_count(path: &Path) -> usize {
    stored(path)["editor"]["clipRegions"].as_array().unwrap().len()
}

/// U-U39-1: a session, a project and a video open the editor, nothing opens Home; only a project has a file of its own to save into.
/// Covers: [F-RL-AP-01][F-RL-AP-08]
#[test]
fn each_kind_of_file_opens_where_it_belongs() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("routing") else { return };
    let session = json!({ "version": 2, "videoFileName": "take.mkv" });
    std::fs::write(r.folder.join("take.session.json"), session.to_string()).unwrap();
    let project = json!({ "version": 1, "projectId": "p", "videoPath": "take.mkv", "editor": {} });
    std::fs::write(r.folder.join("trip.sxstudio"), project.to_string()).unwrap();
    // File, status, whether it is a named project
    for (file, status, named) in [
        (Some("trip.sxstudio"), StudioStatus::Ready, true),
        (Some("take.mkv"), StudioStatus::Ready, false),
        (Some("take.session.json"), StudioStatus::Ready, false),
        (None, StudioStatus::Home, false),
    ] {
        let path = file.map(|file| r.folder.join(file));
        r.run("studio.open", json!({ "path": path }));
        let state = r.state();
        assert_eq!(
            (state.status, state.file.path.is_some()),
            (status, named),
            "{file:?}"
        );
        assert!(!state.is_changed(), "{file:?}");
    }
}

/// U-45: a Recordly project opens with its edits, the picture inside it becomes a file, and saving asks for a new name: the file of
/// Recordly is never written. Covers: [F-RL-AP-10]
#[test]
fn a_recordly_project_opens_and_stays_as_it_is() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("recordly") else { return };
    let text = std::fs::read_to_string(fixture("project-v2.recordly")).unwrap();
    let path = r.folder.join("trip.recordly");
    std::fs::write(&path, text.replace("screen-720p30-10s.mkv", "take.mkv")).unwrap();
    let before = std::fs::read(&path).unwrap();
    r.dialogs.answer_open(vec![path.clone()]);
    r.run("studio.open_dialog", json!({}));
    let state = r.state();
    assert_eq!(
        (state.status, state.file.path.clone()),
        (StudioStatus::Ready, None)
    );
    assert_eq!(state.name, "trip");
    let editor = state.project.unwrap().editor.clone();
    assert_eq!((editor.clips.len(), editor.zooms.len()), (2, 1));
    // The picture is a file now, with the bytes of the project
    let picture = std::fs::read(&editor.annotations[1].content).unwrap();
    assert!(picture.starts_with(b"\x89PNG"));
    r.split(1000);
    let saved = r.name_it("trip.sxstudio");
    assert_eq!(clip_count(&saved), 3);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

/// The FFmpeg of the tests.
fn ffmpeg(args: &[&str]) -> std::process::Output {
    let program = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ]
    .into_iter()
    .find(|path| Path::new(path).is_file());
    let done = std::process::Command::new(program.unwrap()).args(args).output();
    done.unwrap()
}

/// How loud the sound number `track` of `file` is at most between `from` and one second later, in dB.
fn loudest(file: &str, track: usize, from: f64) -> f64 {
    // Silence before the first sound counts, as it does when the file is played
    let filter = format!(
        "[0:a:{track}]aresample=async=1:first_pts=0,atrim={from}:{},volumedetect",
        from + 1.0
    );
    let done = ffmpeg(&[
        "-hide_banner",
        "-i",
        file,
        "-filter_complex",
        &filter,
        "-f",
        "null",
        "-",
    ]);
    let said = String::from_utf8_lossy(&done.stderr).into_owned();
    let found = said
        .lines()
        .find_map(|line| line.split("max_volume: ").nth(1)?.strip_suffix(" dB"));
    found.expect("FFmpeg says how loud it is").parse().unwrap()
}

/// U-45: the sound of a Recordly recording lies in files beside its video. The project opens with both sounds, each as late as Recordly
/// noted; the pointer comes along, the files of Recordly stay as they are, and a second look does not join them again.
/// Covers: [F-RL-AP-10]
#[test]
fn a_recordly_project_brings_its_sound() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("recordly-sound") else {
        return;
    };
    let folder = r.folder.clone();
    let at = |name: &str| folder.join(name).to_string_lossy().into_owned();
    // A silent video as the recorder of macOS writes it, with a tone for each sound
    ffmpeg(&["-y", "-i", &at("take.mkv"), "-an", "-c", "copy", &at("trip.mp4")]);
    let tone = |hertz: u32, name: &str| {
        let source = format!("sine=frequency={hertz}:duration=5");
        ffmpeg(&["-y", "-f", "lavfi", "-i", &source, &at(name)]);
    };
    tone(440, "trip.system.m4a");
    tone(880, "trip.mic.wav");
    std::fs::write(at("trip.mic.wav.json"), "\u{feff}{\"startDelayMs\": 2000}").unwrap();
    std::fs::write(
        at("trip.mp4.cursor.json"),
        r#"[{"timeMs": 5, "cx": 0.5, "cy": 0.5}]"#,
    )
    .unwrap();
    let text = std::fs::read_to_string(fixture("project-v2.recordly")).unwrap();
    std::fs::write(
        at("trip.recordly"),
        text.replace("screen-720p30-10s.mkv", "trip.mp4"),
    )
    .unwrap();
    let before = std::fs::read(at("trip.mp4")).unwrap();
    r.open("trip.recordly");
    let state = r.state();
    assert_eq!((state.status, state.notice), (StudioStatus::Ready, None));
    let video = state.project.unwrap().video_path.clone();
    assert_eq!(r.hub.footage().unwrap().1, ["system", "mic"]);
    // Both are heard in the third second, the microphone not before
    assert!(loudest(&video, 0, 0.0) > -30.0);
    assert!(loudest(&video, 1, 0.5) < -60.0);
    assert!(loudest(&video, 1, 2.5) > -30.0);
    assert_eq!(r.hub.recording().unwrap().1.len(), 1);
    assert_eq!(std::fs::read(at("trip.mp4")).unwrap(), before);
    let joined = std::fs::metadata(&video).unwrap().modified().unwrap();
    r.open("trip.recordly");
    assert_eq!(std::fs::metadata(&video).unwrap().modified().unwrap(), joined);
}

/// U-45: a sound file that is broken does not keep the project closed, but the user is told. Covers: [F-RL-AP-10]
#[test]
fn a_broken_recordly_sound_is_told() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("recordly-broken") else {
        return;
    };
    let text = std::fs::read_to_string(fixture("project-v2.recordly")).unwrap();
    let project = r.folder.join("trip.recordly");
    std::fs::write(project, text.replace("screen-720p30-10s.mkv", "take.mkv")).unwrap();
    std::fs::write(r.folder.join("take.mic.wav"), "no sound").unwrap();
    r.open("trip.recordly");
    let state = r.state();
    assert_eq!(
        (state.status, state.notice),
        (StudioStatus::Ready, Some("studio-import-no-sound"))
    );
    assert!(state.project.unwrap().video_path.ends_with("take.mkv"));
}

/// A project gets its name once and is then saved by itself, 300 ms after a change; opened again it is as it was, also with its steps.
/// The recording beside it is named without its folder. Covers: [F-RL-AP-02]
#[test]
fn a_named_project_saves_itself() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("autosave") else { return };
    r.open("take.mkv");
    r.split(4000);
    r.k.advance(Duration::from_secs(5)).unwrap();
    // Without a name nothing is written
    assert_eq!(r.begun(), 0);
    // The system leaves the ending to the app
    let path = r.name_it("trip").with_extension("sxstudio");
    assert_eq!(r.state().name, "trip");
    assert_eq!((clip_count(&path), r.state().is_changed()), (2, false));
    assert_eq!(stored(&path)["videoPath"], "take.mkv");
    // ffprobe says 10.021 s, and the last picture ends at 10.02 s
    assert_eq!(stored(&path)["sourceDurationMs"], 10_020);
    r.split(7000);
    r.k.advance(AUTOSAVE - Duration::from_millis(1)).unwrap();
    assert_eq!(clip_count(&path), 2);
    r.k.advance(Duration::from_millis(1)).unwrap();
    assert_eq!((clip_count(&path), r.begun()), (3, 2));
    // Nothing changed, nothing is written
    r.k.advance(Duration::from_secs(5)).unwrap();
    assert_eq!(r.begun(), 2);
    r.open("trip.sxstudio");
    let state = r.state();
    assert_eq!(state.project.unwrap().editor.clips.len(), 3);
    assert!(state.can_undo);
}

/// IT-U39-2: while a save takes its time no second one starts; what changed meanwhile is saved after it. Covers: [F-RL-AP-02]
#[test]
fn a_slow_save_is_never_overtaken() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("slow") else { return };
    r.open("take.mkv");
    let path = r.name_it("trip.sxstudio");
    let disk = Arc::clone(&r.disk);
    let slow = disk.slow.lock().unwrap();
    r.split(4000);
    r.pass(AUTOSAVE);
    until("the slow save", || r.begun() == 2);
    // Three more changes, each with the time for a save of its own
    for at in [5000, 6000, 7000] {
        r.split(at);
        r.pass(AUTOSAVE);
    }
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(r.begun(), 2);
    drop(slow);
    r.k.settle().unwrap();
    r.k.advance(AUTOSAVE).unwrap();
    assert_eq!((r.begun(), clip_count(&path)), (3, 5));
}

/// IT-U39-3: a save that failed is said once, and the next tick tries again. Covers: [F-RL-AP-02]
#[test]
fn a_failed_save_is_tried_again() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("failed") else { return };
    r.open("take.mkv");
    let path = r.name_it("trip.sxstudio");
    r.disk.full.store(true, Ordering::SeqCst);
    r.split(4000);
    r.k.advance(AUTOSAVE).unwrap();
    r.k.advance(AUTOSAVE).unwrap();
    assert_eq!(
        (r.state().notice, r.state().notices),
        (Some("studio-save-failed"), 1)
    );
    // The old file is whole
    assert_eq!(clip_count(&path), 1);
    r.disk.full.store(false, Ordering::SeqCst);
    r.k.advance(AUTOSAVE).unwrap();
    assert_eq!((clip_count(&path), r.state().is_changed()), (2, false));
}

/// Step 3: whoever leaves changes that are in no file is asked; Cancel stays, Don't Save goes on, Save asks for a name first. A named
/// project is saved without a question. Covers: [F-RL-AP-02]
#[test]
fn leaving_changes_asks_first() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("leaving") else { return };
    r.open("take.mkv");
    r.split(4000);
    r.run("studio.open", json!({}));
    assert_eq!(
        (r.state().status, r.state().file.asking),
        (StudioStatus::Ready, true)
    );
    r.run("studio.answer_leave", json!({ "choice": "cancel" }));
    assert_eq!(
        (r.state().status, r.state().file.asking),
        (StudioStatus::Ready, false)
    );
    // A cancelled name dialog also stays
    r.run("studio.leave", json!({ "to": "close" }));
    r.dialogs.answer_save(None);
    r.run("studio.answer_leave", json!({ "choice": "save" }));
    assert_eq!((r.state().file.closes, r.state().is_changed()), (0, true));
    // Saved, then closed
    r.run("studio.leave", json!({ "to": "close" }));
    let path = r.folder.join("left.sxstudio");
    r.dialogs.answer_save(Some(path.clone()));
    r.run("studio.answer_leave", json!({ "choice": "save" }));
    assert_eq!((r.state().file.closes, r.state().status), (1, StudioStatus::Home));
    assert_eq!(clip_count(&path), 2);
    // A named one goes at once, with its last change
    r.open("left.sxstudio");
    r.split(7000);
    r.run("studio.leave", json!({ "to": "quit" }));
    assert_eq!((r.state().file.quits, clip_count(&path)), (true, 3));
    // Given up
    r.open("take.mkv");
    r.split(2000);
    r.run("studio.open", json!({ "path": path }));
    r.run("studio.answer_leave", json!({ "choice": "discard" }));
    assert_eq!(
        (r.state().name, r.state().file.asking),
        ("left".to_owned(), false)
    );
}

/// Step 4: a project whose recording is gone asks for it; one of another length is refused, the right one opens with every edit.
/// Covers: [F-RL-AP-02]
#[test]
fn a_moved_recording_is_found_again() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("relink") else { return };
    r.open("take.mkv");
    r.split(4000);
    let path = r.name_it("trip.sxstudio");
    let moved = r.folder.join("moved.mkv");
    r.run("studio.open", json!({}));
    std::fs::rename(r.folder.join("take.mkv"), &moved).unwrap();
    r.open("trip.sxstudio");
    assert_eq!(r.state().status, StudioStatus::Missing);
    // Two seconds long
    let short = r.folder.join("short.mkv");
    let cut = std::process::Command::new("/usr/bin/env")
        .args(["ffmpeg", "-v", "error", "-y", "-t", "2", "-i"])
        .args([
            moved.as_os_str(),
            "-c".as_ref(),
            "copy".as_ref(),
            short.as_os_str(),
        ])
        .status();
    assert!(cut.unwrap().success());
    // The file, and what is said about it
    for (file, notice) in [
        (&short, "studio-relink-length"),
        (&path, "studio-relink-unreadable"),
    ] {
        r.dialogs.answer_open(vec![file.clone()]);
        r.run("studio.relink", json!({}));
        assert_eq!(
            (r.state().status, r.state().notice),
            (StudioStatus::Missing, Some(notice))
        );
    }
    assert_eq!(stored(&path)["videoPath"], "take.mkv");
    r.dialogs.answer_open(vec![moved]);
    r.run("studio.relink", json!({}));
    let state = r.state();
    assert_eq!(state.status, StudioStatus::Ready);
    assert_eq!(state.project.unwrap().editor.clips.len(), 2);
    assert_eq!(stored(&path)["videoPath"], "moved.mkv");
}

/// Under a countdown the video runs before the time zero of the telemetry: a click 1 s after the countdown is 4 s into the video, for the
/// session and for a project of the same video. Without a session the times are those of the video. Covers: [F-RL-REC-11]
#[test]
fn a_countdown_moves_the_pointer_to_the_time_of_the_video() {
    let folder = std::env::temp_dir().join(format!("sx-studio-countdown-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    // One click, first without a session
    let video = folder.join("take.mkv").to_string_lossy().into_owned();
    let click = json!({ "timeMs": 1000, "cx": 0.5, "cy": 0.5, "interactionType": "click" });
    let telemetry = json!({ "version": 1, "samples": [click] });
    std::fs::write(folder.join("take.mkv.cursor.json"), telemetry.to_string()).unwrap();
    let times = || -> Vec<f64> {
        let samples = sx_feature_studio::open::read_telemetry(&NativeFileSystem, &video);
        samples.iter().map(|sample| sample.time_ms).collect()
    };
    assert_eq!(times(), [1000.0]);
    // The session says how long the countdown was
    let session = json!({ "version": 2, "videoFileName": "take.mkv", "startOffsetMs": 3000 });
    std::fs::write(folder.join("take.session.json"), session.to_string()).unwrap();
    assert_eq!(times(), [4000.0]);
    std::fs::remove_dir_all(folder).unwrap();
}

/// A recorded camera is in the picture as soon as its session is opened, at the time it started; a session without one shows none.
/// Covers: [F-RL-LK-11]
#[test]
fn a_recorded_camera_is_shown() {
    let folder = std::env::temp_dir().join(format!("sx-studio-camera-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("take.session.json");
    // The camera started 120 ms after the screen
    let mut session = json!({ "version": 2, "videoFileName": "take.mkv", "timeOffsetMs": 120 });
    let webcam = |session: &Value| {
        std::fs::write(&path, session.to_string()).unwrap();
        let project = sx_feature_studio::open::read_project(&NativeFileSystem, &path.to_string_lossy());
        project.unwrap().editor.webcam
    };
    assert!(!webcam(&session).enabled);
    // The same with a camera
    session["webcamFileName"] = json!("take.webcam.mkv");
    let shown = webcam(&session);
    let file = folder.join("take.webcam.mkv").to_string_lossy().into_owned();
    assert_eq!(
        (shown.enabled, shown.source_path, shown.time_offset_ms),
        (true, Some(file), 120)
    );
    std::fs::remove_dir_all(folder).unwrap();
}

/// The desktop picture goes behind the recording as a copy, which stays when the desktop changes; the same picture is kept once.
/// Covers: [F-RL-LK-01]
#[test]
fn the_desktop_picture_becomes_the_background() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("desktop") else { return };
    let behind = |r: &Rig| r.state().project.unwrap().editor.frame.wallpaper.clone();
    let desktop = |bytes: &[u8]| DesktopWallpaper {
        image: EncodedImage {
            bytes: bytes.into(),
            format: ImageFormat::Jpeg,
        },
        layout: WallpaperLayout::Fill,
    };
    r.open("take.mkv");
    let before = behind(&r);
    // A desktop without a picture changes nothing and says so
    r.run("studio.use_desktop_picture", json!(null));
    assert_eq!(behind(&r), before);
    assert_eq!(r.state().notice, Some("studio-file-unreadable"));
    r.wallpaper.set_wallpaper(Some(desktop(b"sea")));
    r.run("studio.use_desktop_picture", json!(null));
    let sea = PathBuf::from(behind(&r));
    assert!(sea.starts_with(r.folder.join("StudioWallpapers")), "{sea:?}");
    assert_eq!(sea.extension().unwrap(), "jpg");
    r.wallpaper.set_wallpaper(Some(desktop(b"hills")));
    r.run("studio.use_desktop_picture", json!(null));
    assert_ne!(PathBuf::from(behind(&r)), sea);
    assert_eq!(std::fs::read(&sea).unwrap(), b"sea");
    r.run("studio.use_desktop_picture", json!(null));
    assert_eq!(std::fs::read_dir(sea.parent().unwrap()).unwrap().count(), 2);
}

/// A video as the background is checked before it is taken, so that a broken file does not leave a black background. Covers: [F-RL-LK-01]
#[test]
fn only_a_readable_video_becomes_the_background() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("behind") else { return };
    let behind = |r: &Rig| r.state().project.unwrap().editor.frame.wallpaper.clone();
    r.open("take.mkv");
    let before = behind(&r);
    let broken = r.folder.join("broken.mp4");
    std::fs::write(&broken, b"no video").unwrap();
    r.dialogs.answer_open(vec![broken]);
    r.run("studio.choose_file", json!({ "for": "background" }));
    assert_eq!(
        (behind(&r), r.state().notice),
        (before, Some("studio-file-unreadable"))
    );
    // The camera fixture will do as a background
    let good = fixture("webcam-320x240-10s.mkv").canonicalize().unwrap();
    r.dialogs.answer_open(vec![good.clone()]);
    r.run("studio.choose_file", json!({ "for": "background" }));
    assert_eq!(behind(&r), good.to_string_lossy());
}

/// An added sound is read in the background, so that the timeline can show it. Covers: [F-RL-TL-07]
#[test]
fn an_added_sound_gets_its_waveform() {
    // Nothing to test without FFmpeg
    let Some(mut r) = rig("wave") else { return };
    r.open("take.mkv");
    // A WAV file of three seconds with a loud square wave: 16 bit, one channel, 8000 values a second
    let sound = r.folder.join("beep.wav");
    let data: Vec<u8> = (0..24_000_u32)
        // Eight values up, eight values down
        .flat_map(|at| (if at / 8 % 2 == 0 { 16_000_i16 } else { -16_000 }).to_le_bytes())
        .collect();
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(&data);
    std::fs::write(&sound, wav).unwrap();
    r.dialogs.answer_open(vec![sound.clone()]);
    r.run("studio.choose_file", json!({ "for": "audio", "at": 1000 }));
    let audio = r.state().project.unwrap().editor.audio.clone();
    assert_eq!((audio[0].start_ms, audio[0].end_ms), (1000, 4000));
    let sound = sound.to_string_lossy().into_owned();
    let sounds = Arc::clone(&r.hub.sounds);
    until("the waveform", || {
        let peaks = sounds.known(&sound, 0);
        peaks.is_some_and(|peaks| peaks.len() == 300 && peaks[5..295].iter().all(|peak| *peak > 0.4))
    });
}
