//! "Save image to file as...": the task that waits for a path gets the system's save dialog (flow 06 row 9).
//!
//! Spec: `docs/flow/06-image-task-pipeline.md`: the dialog starts at the last save folder (else the screenshots folder), offers the
//! extension of the picture, is asked once, a cancel skips the save, and the folder is remembered.
//!
//! The tests drive the real desktop path: `compose`, the settings as the settings window sends them and the app's frame hooks; only
//! the OS is fake (the file system is in memory, the dialogs answer from a script).
//! Covers: [F-PIPE-09]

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
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore, ScriptedDialogs};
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
    dialogs: ScriptedDialogs,
}

/// A fresh install whose shots are named `shot` and saved straight into the screenshots folder, with `tasks` as the
/// after-capture tasks of the default task settings.
fn started(tasks: &str) -> App {
    let fs = MemoryFileSystem::new();
    let dialogs = ScriptedDialogs::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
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
        sharex_desktop::save_as_host::frame_hook(Arc::new(dialogs.clone())),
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
        dialogs,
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

    /// Takes one picture and waits until its task has ended.
    fn capture(&mut self) {
        let picture = Shot {
            kind: ShotKind::Fullscreen,
            region: None,
            image: RgbaImage {
                width: 8,
                height: 6,
                data: Arc::from(vec![200u8; 8 * 6 * 4]),
            },
            after_capture: None,
        };
        ImageShotSink::new(self.composed.editor_uploads.clone())
            .deliver(picture)
            .unwrap();
        self.wait_done();
    }
}

/// Covers: [F-PIPE-09] the dialog opens in the screenshots folder with the picture's name and extension, and the picture is written
/// where the user says; the next dialog starts in that folder.
#[test]
fn save_as_asks_for_the_path_writes_there_and_remembers_the_folder() {
    let mut app = started("SaveImageToFileWithDialog");
    app.dialogs.answer_save(Some(PathBuf::from("/chosen/mine.png")));
    app.capture();
    let bytes = app
        .fs
        .read(Path::new("/chosen/mine.png"))
        .expect("the picture is saved");
    assert_eq!(bytes[..4], [0x89, b'P', b'N', b'G']);
    // The dialog offered the place an unasked save would use
    let shown = app.dialogs.shown();
    assert_eq!(shown.len(), 1, "the dialog is asked once");
    assert_eq!(shown[0].directory.as_deref(), Some(Path::new(SHOTS)));
    assert_eq!(shown[0].file_name.as_deref(), Some("shot.png"));
    assert_eq!(shown[0].extensions, ["png"]);
    // The second dialog starts where the first one saved
    app.dialogs.answer_save(Some(PathBuf::from("/chosen/second.png")));
    app.composed
        .dispatcher
        .dispatch(Request::new("tasks.clear", Origin::Ui).params(json!({})))
        .ok();
    app.capture();
    app.wait("the second file", |a| {
        a.fs.stat(Path::new("/chosen/second.png")).is_ok()
    });
    assert_eq!(
        app.dialogs.shown()[1].directory.as_deref(),
        Some(Path::new("/chosen"))
    );
}

/// Covers: [F-PIPE-09] a cancelled dialog writes nothing and the task still ends.
#[test]
fn a_cancelled_save_as_writes_nothing_and_ends_the_task() {
    let mut app = started("SaveImageToFileWithDialog");
    // The user presses Cancel
    app.dialogs.answer_save(None);
    app.capture();
    assert_eq!(app.dialogs.shown().len(), 1);
    assert!(app.saved().is_empty());
    // The system's dialog ignores a start folder that does not exist (a fresh install has none yet)
    assert!(app.fs.stat(Path::new(SHOTS)).is_ok());
}
