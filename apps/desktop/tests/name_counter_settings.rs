//! The `%i` counter of the file names is kept in the application settings (`NameParserAutoIncrementNumber`): a capture is
//! named from the stored number and the new number is saved, so the next app start continues where this one stopped
//! (BUG-03). The tests drive the real app path: an `ApplicationConfig.json` on native files, `compose`, `settings.load`,
//! the runtime settings frame hook the app installs, a capture through `tasks.start_image`, `settings.save`, and the file.
//!
//! Original: `ApplicationConfig.NameParserAutoIncrementNumber`; `TaskHelpers.GetFileName` seeds the `NameParser` with it
//! (`AutoIncrementNumber = ApplicationState.Settings.NameParserAutoIncrementNumber`) and writes the parser's number
//! back after every name; `NameParser.Parse` advances the number only when the pattern holds an increment token (`%i`,
//! `%ia`, `%iA`, `%ib`, `%iB`, `%iAa`, `%iaA`, `%ix`, `%iX`). Ported from: `$TS packages/core/src/services/image-task-service.ts`
//! (the returned `autoIncrementNumber` is written back to `nameParserAutoIncrementNumber`; a typed name keeps the stored one).
//! Covers: [F-PIPE-31]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_tasks::{AwaitKind, TaskState, TasksState};
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_raster::RgbaImage;

/// The key of the counter in the application document.
const KEY: &str = "NameParserAutoIncrementNumber";

/// A fresh empty personal folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharex-name-counter-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// Writes the application document a previous run left: the file name pattern and, when given, the stored counter.
fn write_document(personal: &Path, counter: Option<i64>, pattern: &str) {
    let mut document =
        json!({ "DefaultTaskSettings": { "UploadSettings": { "NameFormatPattern": pattern } } });
    // A document from before the counter was kept has no such key
    if let Some(counter) = counter {
        document[KEY] = json!(counter);
    }
    std::fs::write(
        personal.join("ApplicationConfig.json"),
        serde_json::to_string_pretty(&document).unwrap(),
    )
    .expect("write the document");
}

/// The app on native files in `personal`, with the settings loaded and the frame hook of the real app installed.
struct App {
    composed: Composed,
    hook: FrameHook,
    personal: PathBuf,
}

impl App {
    /// Starts the app the way `main` does: compose, load the settings, install the runtime settings hook, run one frame.
    fn start(personal: &Path) -> Self {
        let mut platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
        // The settings save splits secrets off first, so a secret store must exist
        platform.secure_store = Arc::new(sx_platform::fake::MemorySecureStore::new());
        let mut composed = compose(platform, personal, &|_| None).expect("compose");
        // The runtime the shell attaches in `Shell::new` (task steps and timers run through it); the real clock, no waker
        let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
            .expect("start the runtime");
        composed.dispatcher.attach_runtime(runtime);
        composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load");
        // The same hook `lib.rs` installs: it hands the document to the capture pipeline
        let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
        let hook = frame_hook(
            Arc::clone(&composed.pipeline),
            personal.to_path_buf(),
            http,
            Box::new(|_| {}),
        );
        let mut app = Self {
            composed,
            hook,
            personal: personal.to_path_buf(),
        };
        app.frame();
        app
    }

    /// One frame of the app: the hooks look at the settings and the pipeline.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// The state of a task, `None` while the queue does not have it.
    fn state(&self, task: u64) -> Option<TaskState> {
        let view = self.composed.dispatcher.view();
        view.get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(task)).map(|r| r.state))
    }

    /// Pumps the app until `task` reaches `want` (10 s at most).
    fn wait_for(&mut self, task: u64, want: &TaskState) {
        let end = Instant::now() + Duration::from_secs(10);
        // Pump until the task is where the test expects it or the time runs out
        while self.state(task).as_ref() != Some(want) {
            assert!(
                Instant::now() < end,
                "task {task} did not reach {want:?}, it is {:?}",
                self.state(task)
            );
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A capture of a small picture with these after-capture flags, as the capturer hands it to the pipeline.
    fn start_capture(&mut self, task: u64, flags: AfterCaptureTasks) {
        self.composed
            .pipeline
            .put_image(TaskId(task), RgbaImage::new(8, 8, vec![200; 8 * 8 * 4]).unwrap());
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": task, "blob": 0, "afterCapture": flags.bits(),
            })))
            .expect("start the task");
    }

    /// A capture that is only saved to a file, run to its end.
    fn capture(&mut self, task: u64) {
        self.start_capture(task, AfterCaptureTasks::SAVE_IMAGE_TO_FILE);
        self.wait_for(task, &TaskState::Completed);
        // The next frame lets the app see what the capture changed
        self.frame();
    }

    /// The after-capture window of `task` answered with `name` typed into its file name box.
    fn type_name(&mut self, task: u64, name: &str) {
        let choice = json!({
            "fileName": name, "afterCapture": "SaveImageToFile", "afterUpload": "None", "destination": null,
        })
        .to_string();
        self.composed
            .dispatcher
            .dispatch(
                Request::new("tasks.answer", Origin::Control)
                    .params(json!({ "task": task, "decision": { "choice": choice } })),
            )
            .expect("answer the window");
    }

    /// Saves the application settings now and returns the counter the file holds (`Null` when it has none).
    fn stored_counter(&mut self) -> Value {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.save", Origin::Ui).params(json!({ "kind": "application" })))
            .expect("save");
        let text =
            std::fs::read_to_string(self.personal.join("ApplicationConfig.json")).expect("settings file");
        let document: Value = serde_json::from_str(&text).expect("the file is JSON");
        document.get(KEY).cloned().unwrap_or(Value::Null)
    }

    /// The names of the screenshots saved so far, in any dated sub-folder, sorted.
    fn screenshots(&self) -> Vec<String> {
        let mut names = Vec::new();
        // The folders still to look into, starting at the screenshots root
        let mut folders = vec![self.personal.join("Screenshots")];
        // Walk the tree; a root that does not exist yet means nothing was saved
        while let Some(folder) = folders.pop() {
            // A folder that cannot be read (the root before the first save) holds nothing
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            // A folder goes on the list, a file gives its name
            for entry in entries.flatten() {
                let path = entry.path();
                // Sub-folders (the dated one) are searched too
                if path.is_dir() {
                    folders.push(path);
                } else {
                    names.push(entry.file_name().to_string_lossy().into_owned());
                }
            }
        }
        names.sort();
        names
    }
}

/// Covers: [F-PIPE-31] a stored counter of 41 seeds the name: `shot_%i` becomes `shot_42.png`
#[test]
fn the_stored_counter_seeds_the_next_name() {
    // 1. A previous run stopped at 41
    let personal = scratch("seed");
    write_document(&personal, Some(41), "shot_%i");
    let mut app = App::start(&personal);
    // 2. The capture continues at 42
    app.capture(1);
    assert_eq!(app.screenshots(), ["shot_42.png"]);
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-PIPE-31] the number the name used is saved in the document, so a restart would continue at 43
#[test]
fn the_counter_a_name_used_is_saved_in_the_settings_document() {
    // 1. Stored 41, one capture named `shot_%i`
    let personal = scratch("save");
    write_document(&personal, Some(41), "shot_%i");
    let mut app = App::start(&personal);
    app.capture(1);
    // 2. The saved document holds 42
    assert_eq!(app.stored_counter(), json!(42));
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-PIPE-31] boundary: a document without the key starts at 1 and saves 1
#[test]
fn a_document_without_the_counter_starts_at_one_and_saves_it() {
    // 1. A document with no counter key
    let personal = scratch("fresh");
    write_document(&personal, None, "shot_%i");
    let mut app = App::start(&personal);
    // 2. The first name is 1 and the saved document holds 1 (both are compared together, so a failure shows both)
    app.capture(1);
    let (names, stored) = (app.screenshots(), app.stored_counter());
    assert_eq!((names, stored), (vec!["shot_1.png".to_owned()], json!(1)));
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-PIPE-31] a restart continues where the last run stopped (the symptom of BUG-03: it restarted at every start)
#[test]
fn a_restart_continues_the_counter_where_the_last_run_stopped() {
    // 1. First run: stored 41, one capture, settings saved, app closed
    let personal = scratch("restart");
    write_document(&personal, Some(41), "shot_%i");
    let mut first = App::start(&personal);
    first.capture(1);
    let _ = first.stored_counter();
    drop(first);
    // 2. Second run on the same folder: the next capture is 43
    let mut second = App::start(&personal);
    second.capture(1);
    assert_eq!(second.screenshots(), ["shot_42.png", "shot_43.png"]);
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-PIPE-31] a typed name (after-capture window) keeps the stored counter; the next generated name still gets 42
#[test]
fn a_typed_name_leaves_the_stored_counter_unchanged() {
    // 1. Stored 41; the after-capture window is asked and the user types a name
    let personal = scratch("typed");
    write_document(&personal, Some(41), "shot_%i");
    let mut app = App::start(&personal);
    app.start_capture(
        1,
        AfterCaptureTasks::SHOW_AFTER_CAPTURE_WINDOW | AfterCaptureTasks::SAVE_IMAGE_TO_FILE,
    );
    app.wait_for(1, &TaskState::AwaitingUser(AwaitKind::AfterCapture));
    app.type_name(1, "typed.png");
    app.wait_for(1, &TaskState::Completed);
    app.frame();
    // 2. The file has the typed name and the document still holds 41
    assert_eq!(app.screenshots(), ["typed.png"]);
    assert_eq!(app.stored_counter(), json!(41));
    // 3. The next generated name continues at 42: the typed name used no number
    app.capture(2);
    assert_eq!(app.screenshots(), ["shot_42.png", "typed.png"]);
    assert_eq!(app.stored_counter(), json!(42));
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-PIPE-31] the counter moves only for a pattern with an increment token: `shot_%y` keeps 41, the next `shot_%i` is 42
#[test]
fn a_pattern_without_an_increment_token_leaves_the_stored_counter_unchanged() {
    // 1. Stored 41; the pattern has no increment token
    let personal = scratch("no-token");
    write_document(&personal, Some(41), "shot_%y");
    let mut app = App::start(&personal);
    app.capture(1);
    // 2. The name is `shot_` and the four digits of the year; the document still holds 41
    let names = app.screenshots();
    assert_eq!(names.len(), 1, "{names:?}");
    let year = names[0]
        .strip_prefix("shot_")
        .and_then(|rest| rest.strip_suffix(".png"))
        .unwrap_or_default()
        .to_owned();
    assert!(
        year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()),
        "not shot_<year>.png: {names:?}"
    );
    assert_eq!(app.stored_counter(), json!(41));
    // 3. The user edits the pattern to `shot_%i`; the next capture is 42 (the first one used no number)
    app.composed
        .dispatcher
        .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
            "section": "application",
            "path": "DefaultTaskSettings.UploadSettings.NameFormatPattern",
            "value": "shot_%i",
        })))
        .expect("set the pattern");
    app.frame();
    app.capture(2);
    let names = app.screenshots();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names.contains(&"shot_42.png".to_owned()), "{names:?}");
    assert_eq!(app.stored_counter(), json!(42));
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-PIPE-31] every increment token moves the counter, not only `%i`: `%ix` (hex) of 42 is `2a`, and 42 is saved
#[test]
fn another_increment_token_also_moves_and_saves_the_counter() {
    // 1. Stored 41, the pattern uses the hexadecimal token
    let personal = scratch("hex");
    write_document(&personal, Some(41), "shot_%ix");
    let mut app = App::start(&personal);
    app.capture(1);
    // 2. The name has 42 in hex and the document holds 42 (both are compared together, so a failure shows both)
    let (names, stored) = (app.screenshots(), app.stored_counter());
    assert_eq!((names, stored), (vec!["shot_2a.png".to_owned()], json!(42)));
    let _ = std::fs::remove_dir_all(&personal);
}
