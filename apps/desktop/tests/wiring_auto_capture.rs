//! A shot of the auto capture window is an image task of the capture pipeline (FR-23, v4/03 B-4): it is saved under the
//! screenshots folder and the name pattern of the settings and runs the after-capture tasks of the default task settings,
//! minus the annotation.
//!
//! Spec (`$TS` = commit `6f1119d1`): `packages/core/src/services/auto-capture-service.ts` takes `settings = taskSettings ??
//! application.defaultTaskSettings`, deletes `AnnotateImage` from its `AfterCaptureJob` and hands the picture to
//! `capture.capture(kind, settings)`, so the shot is saved and named like any capture. Original: `AutoCaptureForm` runs
//! `TaskHelpers`/`UploadManager.RunImageTask` with the default task settings.
//!
//! The tests drive the real desktop path: `compose` (the real tasks pipeline), `settings.set` as the settings window sends it,
//! the app's frame hooks, and the app's own `ImageShotSink`; only the OS is fake (the file system is in memory).
//! Covers: [F-AUTO-02] [S-CAP-05]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::auto_capture_host::ImageShotSink;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::image::RgbaImage;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::{TaskList, TaskPhase};
use sx_feature_auto_capture::{Shot, ShotKind, ShotSink};
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore, RecordingClipboard};
use sx_platform::fs::FileSystem;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// The captures are saved here (no dated sub-folder).
const SHOTS: &str = "/p/Screenshots";

/// The app as one run of it: the real catalog over an in-memory platform, with the app's frame hooks.
struct App {
    composed: Composed,
    hooks: Vec<FrameHook>,
    fs: MemoryFileSystem,
    clipboard: RecordingClipboard,
}

/// A fresh install whose shots are named `shot` and saved straight into the screenshots folder, with `tasks` as the
/// after-capture tasks of the default task settings.
fn started(tasks: &str) -> App {
    let fs = MemoryFileSystem::new();
    let clipboard = RecordingClipboard::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.clipboard = Arc::new(clipboard.clone());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new` (task steps run through it)
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The hooks `lib.rs` installs that matter here: the document reaches the pipeline, the queue of handed-over pictures starts
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hooks = vec![
        frame_hook(
            Arc::clone(&composed.pipeline),
            PathBuf::from(PERSONAL),
            http,
            Box::new(|_| {}),
        ),
        sharex_desktop::editor_host::frame_hook(
            sx_catalog::editor_tasks::EditorTasks::new(
                composed.editor.clone(),
                Arc::clone(&composed.pipeline),
            ),
            composed.editor_uploads.clone(),
        ),
    ];
    let mut app = App {
        composed,
        hooks,
        fs,
        clipboard,
    };
    // The user's settings, as the settings pages send them
    for (path, value) in [
        (
            "DefaultTaskSettings.UploadSettings.NameFormatPattern",
            json!("shot"),
        ),
        ("SaveImageSubFolderPattern", json!("")),
        ("DefaultTaskSettings.AfterCaptureJob", json!(tasks)),
    ] {
        app.set(path, value);
    }
    app.frame();
    app
}

impl App {
    /// A setting of the application document, as the settings pages send it.
    fn set(&mut self, path: &str, value: Value) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application", "path": path, "value": value,
            })))
            .unwrap_or_else(|e| panic!("set {path}: {e:?}"));
        self.frame();
    }

    /// One frame of the app: every hook looks at the settings and the queue.
    fn frame(&mut self) {
        for hook in &mut self.hooks {
            hook(&mut self.composed.dispatcher);
        }
    }

    /// Pumps frames until `done` holds (10 s at most); the message says what was waited for.
    fn wait(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        // Frame, pump, look again
        loop {
            self.frame();
            self.composed.dispatcher.pump(256);
            // What was waited for happened
            if done(self) {
                return;
            }
            assert!(Instant::now() < end, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Pumps until the shot's task has ended: a row exists and every row is completed.
    fn wait_done(&mut self) {
        self.wait("the shot's task to complete", |a| {
            let view = a.composed.dispatcher.view();
            // The row appears with the frame that starts the task
            view.get::<TaskList>()
                .is_some_and(|l| !l.rows.is_empty() && l.rows.iter().all(|r| r.phase == TaskPhase::Completed))
        });
    }

    /// The files of the screenshots folder, sorted by name.
    fn saved(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .fs
            .list(Path::new(SHOTS))
            .map(|entries| entries.into_iter().map(|e| e.name).collect())
            .unwrap_or_default();
        names.sort();
        names
    }

    /// The sink the window's run delivers its shots to, as `install_auto_capture` builds it.
    fn sink(&self) -> ImageShotSink {
        ImageShotSink::new(self.composed.editor_uploads.clone())
    }
}

/// A shot of the whole screen: a flat 8 x 6 picture that names `after_capture` as its run's tasks.
fn shot(after_capture: Option<u32>) -> Shot {
    Shot {
        kind: ShotKind::Fullscreen,
        region: None,
        image: RgbaImage {
            width: 8,
            height: 6,
            data: Arc::from(vec![200u8; 8 * 6 * 4]),
        },
        after_capture,
    }
}

/// Covers: [F-AUTO-02] [S-CAP-05] FR-23: a shot that names no tasks follows the default task settings: the picture is saved
/// in the screenshots folder under the name pattern and nothing else runs.
#[test]
fn a_shot_is_saved_under_the_name_pattern_in_the_screenshots_folder() {
    let mut app = started("SaveImageToFile");
    app.sink().deliver(shot(None)).unwrap();
    app.wait_done();
    // The pattern's name, not a name of the host's own
    assert_eq!(app.saved(), ["shot.png"]);
    assert!(
        app.clipboard.read_image().unwrap().is_none(),
        "Copy was not ticked"
    );
}

/// Covers: [F-AUTO-02] FR-23: the tasks of the default task settings run for the shot: Copy puts the picture on the clipboard
/// and the unticked Save writes no file.
#[test]
fn a_shot_runs_the_after_capture_tasks_of_the_default_task_settings() {
    let mut app = started("CopyImageToClipboard");
    app.sink().deliver(shot(None)).unwrap();
    // The task has ended, so a file that was going to be written would be there
    app.wait_done();
    assert!(
        app.clipboard.read_image().unwrap().is_some(),
        "the picture was not copied"
    );
    assert!(app.saved().is_empty(), "Save was not ticked");
}

/// Covers: [F-AUTO-02] FR-23 (`$TS` `flags.delete("AnnotateImage")`): nobody is there to annotate, so a default that ticks the
/// editor still saves the shot instead of waiting in the editor.
#[test]
fn a_default_that_ticks_the_editor_still_saves_the_shot() {
    let mut app = started("AnnotateImage, SaveImageToFile");
    app.sink().deliver(shot(None)).unwrap();
    app.wait_done();
    assert_eq!(app.saved(), ["shot.png"]);
}

/// Covers: [F-AUTO-02] FR-23: a run that names its own tasks keeps them over the default ones (the run's win, as `$TS`
/// `start(taskSettings)` does).
#[test]
fn the_tasks_a_run_names_win_over_the_default_ones() {
    let mut app = started("SaveImageToFile");
    // The run asks for Copy only (a mask of one bit: CopyImageToClipboard)
    let copy = sx_contracts::flags::AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD.bits();
    app.sink().deliver(shot(Some(copy))).unwrap();
    // The task has ended, so a file that was going to be written would be there
    app.wait_done();
    assert!(
        app.clipboard.read_image().unwrap().is_some(),
        "the run's Copy did not run"
    );
    assert!(
        app.saved().is_empty(),
        "the default Save ran over the run's own tasks"
    );
}
