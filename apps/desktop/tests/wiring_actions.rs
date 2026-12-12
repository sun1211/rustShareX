//! "Perform actions" after a capture runs the user's external programs in the running desktop app (BUG-07).
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `ExternalProgram.Run` and
//! `WorkerTask.PerformActions`):
//! - `packages/core/src/services/image-task-service.ts:363-376` the `run-actions` file job: it runs
//!   `deps.actions.runAll(payload.taskSettings.externalPrograms, file)` on the saved file; when the result differs the task
//!   continues with it (`info.filePath = result.filePath`), so a later step (here "copy file path") sees the last output.
//! - `packages/core/src/services/actions-service.ts:68-86` `runAll`: programs run in list order, an inactive one never runs
//!   (`if (!program.isActive) continue`), each one is given the file the previous one left (`current = result.path`), the
//!   input of a program that made a different output is deleted afterwards when `DeleteInputFile` asks for it, and a
//!   program that was skipped or failed leaves the file as it is (`if (result === undefined) continue`).
//! - `actions-service.ts:42-66` `run`: the program must exist (`!(await deps.fs.exists(path))` skips it), the argv is the
//!   argument template split into elements with `%input` / `%output` replaced by the paths, the output path is the input's
//!   folder and name with `OutputExtension`, the exit code is not judged ("the original only looks for the output file"),
//!   and a program that cannot be started is only logged (`deps.log.warn("Action failed to start")`, no task failure).
//! - Original `ShareX.HelpersLib/ExternalProgram.cs:62-134` `Run`: the same; an exception while starting is only written
//!   to the debug log (`DebugHelper.WriteException`), the capture is never touched.
//! - Convention §11.4 / `$TS` rebuild deviation X2: the capture is on disk before any action runs and a failing action
//!   never deletes it.
//! - Flag: `PerformActions` plans the step only when at least one program is active (`plan-file-jobs.ts:16`:
//!   `flags.has("PerformActions") && options.hasActiveActions`).
//!
//! The tests drive the real app path: `compose`, `settings.load`, the runtime settings frame hook the app installs,
//! `settings.set` for the programs, a capture through `tasks.start_image`, and the task queue. Only the OS side is fake: the
//! file system (in memory), the process runner (`FakeProcessRunner`, which records every spawn and writes a program's output
//! file) and the clipboard. A test with its own `PipelineHooks` would pass while the app stays broken, so none is used.
//! Covers: [F-PIPE-15] [FS-06-07]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_tasks::{TaskState, TasksState};
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{
    FakePaths, FakeProcessRunner, MemoryFileSystem, MemorySecureStore, ProcessRule, RecordingClipboard,
};
use sx_platform::process::ProcessOutput;
use sx_raster::RgbaImage;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// The file the capture is saved as: `<personal>/Screenshots/` and the pattern `shot` with the PNG extension.
const SHOT: &str = "/p/Screenshots/shot.png";
/// Output of the first program (`OutputExtension` `jpg`), next to the capture.
const JPG: &str = "/p/Screenshots/shot.jpg";
/// Output of the last program (`OutputExtension` `webp`), next to the capture.
const WEBP: &str = "/p/Screenshots/shot.webp";

/// The app as one run of it: the real catalog over an in-memory platform, with the app's runtime settings hook.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
    runner: FakeProcessRunner,
    clipboard: RecordingClipboard,
}

/// One scripted program: the executable exists, and the process it starts writes `output` as its last argument.
fn rule(program: &str, output: Option<&[u8]>, code: i32) -> ProcessRule {
    ProcessRule {
        program: Some(program.to_owned()),
        output: ProcessOutput {
            code: Some(code),
            ..ProcessOutput::default()
        },
        writes_last_arg: output.map(<[u8]>::to_vec),
        ..ProcessRule::default()
    }
}

/// One entry of `DefaultTaskSettings.ExternalPrograms` in the document's spelling.
fn program(name: &str, active: bool, args: &str, output_ext: &str, delete_input: bool) -> Value {
    json!({
        "IsActive": active,
        "Name": name,
        "Path": format!("/opt/tools/{name}"),
        "Args": args,
        "OutputExtension": output_ext,
        "Extensions": "",
        "HiddenWindow": true,
        "DeleteInputFile": delete_input,
    })
}

/// Starts the app the way `main` does with `programs` as the Actions list: compose, load the settings, write the document,
/// install the runtime settings hook, run one frame.
fn start(programs: Vec<Value>) -> App {
    let fs = MemoryFileSystem::new();
    // The programs `a`, `b`, `x`, `crash` and `nostart` exist as files; `missing` does not
    for exe in ["a", "b", "x", "crash", "nostart"] {
        fs.seed(Path::new(&format!("/opt/tools/{exe}")), b"#!/bin/sh");
    }
    // `a` and `b` write the output file they are given; `x` would (it must never run); `crash` exits 2 and writes nothing;
    // `nostart` has no rule, so the runner refuses to start it
    let runner = FakeProcessRunner::with_fs(fs.clone());
    runner.rule(rule("a", Some(b"A-OUT"), 0));
    runner.rule(rule("b", Some(b"B-OUT"), 0));
    runner.rule(rule("x", Some(b"X-OUT"), 0));
    runner.rule(rule("crash", None, 2));
    let clipboard = RecordingClipboard::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.process = Arc::new(runner.clone());
    platform.clipboard = Arc::new(clipboard.clone());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new` (task steps run through it); the real clock, no waker
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The user's settings: a fixed capture name, no dated sub-folder (the paths stay the same on every day), the Actions list
    for (path, value) in [
        ("SaveImageSubFolderPattern", json!("")),
        (
            "DefaultTaskSettings.UploadSettings.NameFormatPattern",
            json!("shot"),
        ),
        ("DefaultTaskSettings.ExternalPrograms", Value::Array(programs)),
    ] {
        composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application", "path": path, "value": value,
            })))
            .expect("set a setting");
    }
    // The same hook `lib.rs` installs: it hands the document to the capture pipeline
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        Path::new(PERSONAL).to_path_buf(),
        http,
        Box::new(|_| {}),
    );
    let mut app = App {
        composed,
        hook,
        fs,
        runner,
        clipboard,
    };
    app.frame();
    app
}

impl App {
    /// One frame of the app: the hooks look at the settings and the pipeline.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// The task as the queue holds it.
    fn task(&self, id: u64) -> Option<sx_feature_tasks::TaskRecord> {
        let view = self.composed.dispatcher.view();
        view.get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(id)).cloned())
    }

    /// Pumps the app until the task ends (10 s at most); returns its state.
    fn finish(&mut self, id: u64) -> TaskState {
        let end = Instant::now() + Duration::from_secs(10);
        // Pump until the task reached an end state or the time runs out
        loop {
            let state = self.task(id).map(|t| t.state);
            // A task that ended is done
            if let Some(done) = state.filter(|s| {
                matches!(
                    s,
                    TaskState::Completed | TaskState::Failed(_) | TaskState::Stopped
                )
            }) {
                // The state it ended in
                return done;
            }
            assert!(Instant::now() < end, "task {id} did not end, it is {state:?}");
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A capture of a small picture with `flags`, as the capturer hands it to the pipeline; returns how the task ended.
    fn capture(&mut self, id: u64, flags: AfterCaptureTasks) -> TaskState {
        self.composed
            .pipeline
            .put_image(TaskId(id), RgbaImage::new(8, 8, vec![200; 8 * 8 * 4]).unwrap());
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": id, "blob": 0, "afterCapture": flags.bits(),
            })))
            .expect("start the task");
        let state = self.finish(id);
        // The next frame lets the app see what the capture changed
        self.frame();
        state
    }

    /// What the process runner was asked to start, in order: the program's file name and its exact argv.
    fn spawned(&self) -> Vec<(String, Vec<String>)> {
        self.runner
            .spawned()
            .into_iter()
            .map(|s| {
                (
                    s.program.rsplit('/').next().unwrap_or_default().to_owned(),
                    s.args,
                )
            })
            .collect()
    }

    /// The text on the clipboard.
    fn clipboard_text(&self) -> Option<String> {
        self.clipboard.read_text().unwrap()
    }

    /// The bytes of a file in the memory file system, `None` when it is not there.
    fn bytes_of(&self, path: &str) -> Option<Vec<u8>> {
        use sx_platform::fs::FileSystem;
        self.fs.read(Path::new(path)).ok()
    }
}

/// A list of strings from literals.
fn argv(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// The flags of the scenario: save the capture, run the actions, then copy the path of the file the actions left.
fn save_run_copy_path() -> AfterCaptureTasks {
    AfterCaptureTasks::SAVE_IMAGE_TO_FILE
        | AfterCaptureTasks::PERFORM_ACTIONS
        | AfterCaptureTasks::COPY_FILE_PATH_TO_CLIPBOARD
}

/// Covers: [F-PIPE-15] [FS-06-07]
/// Bug (BUG-07): `PipelineHooks::run_actions` was never overridden by the desktop's hooks and the pipeline was never told
/// that a program is active, so "Perform actions" did nothing.
/// Scenario (`actions-service.ts:68-86`): programs `a` (active), `x` (inactive) and `b` (active, `DeleteInputFile`).
/// Spec: `a` and `b` run in list order with the exact argv, `b` gets `a`'s output file as its input, `x` never runs, `b`
/// deletes `a`'s output (a different file was made), the capture stays, and the task's final file is `b`'s output.
#[test]
fn two_active_programs_run_in_order_the_second_on_the_output_of_the_first_and_the_inactive_one_never() {
    // 1. Three programs in the list, the middle one inactive
    let mut app = start(vec![
        program("a", true, "--in \"%input\" --out \"%output\"", "jpg", false),
        program("x", false, "\"%input\" \"%output\"", "zzz", false),
        program("b", true, "\"%input\" \"%output\"", "webp", true),
    ]);
    // 2. A capture that is saved, runs the actions and copies the path of its file
    let state = app.capture(1, save_run_copy_path());
    assert_eq!(state, TaskState::Completed, "the task: {:?}", app.task(1));
    // 3. Exactly the two active programs ran, in order, with argv elements (a path is one element, no shell)
    assert_eq!(
        app.spawned(),
        vec![
            ("a".to_owned(), argv(&["--in", SHOT, "--out", JPG])),
            ("b".to_owned(), argv(&[JPG, WEBP])),
        ]
    );
    // 4. The capture is still there and untouched by the programs; `b`'s output is the last file; `a`'s output was deleted
    // by `b` (`DeleteInputFile` and a different file was made); the inactive program made nothing
    assert!(
        app.bytes_of(SHOT).is_some_and(|b| b.starts_with(b"\x89PNG")),
        "the capture is gone"
    );
    assert_eq!(app.bytes_of(WEBP), Some(b"B-OUT".to_vec()));
    assert_eq!(app.bytes_of(JPG), None, "a's output must be deleted by b");
    assert_eq!(
        app.bytes_of("/p/Screenshots/shot.zzz"),
        None,
        "the inactive program made a file"
    );
    // 5. The task continued with the last output: its file and the path a later step copied
    assert_eq!(app.task(1).and_then(|t| t.file_path), Some(WEBP.to_owned()));
    assert_eq!(app.clipboard_text(), Some(WEBP.to_owned()));
}

/// Covers: [F-PIPE-15] [FS-06-07]
/// Spec (`actions-service.ts:42-66`, `ExternalProgram.cs:62-134`): a program that is missing, cannot be started, or exits
/// with an error without making an output is skipped quietly: no task failure, the file stays what it was, the next
/// program gets that same file, and the capture is never lost (§11.4).
/// Scenario: `missing` (no such file), `nostart` (the runner refuses it), `crash` (exit code 2, no output), then `b`.
#[test]
fn programs_that_are_missing_cannot_start_or_fail_leave_the_file_alone_and_the_capture_is_kept() {
    // 1. Three failing programs in front of a good one; `crash` has an output extension but writes nothing
    let mut app = start(vec![
        program("missing", true, "\"%input\"", "", false),
        program("nostart", true, "\"%input\"", "", false),
        program("crash", true, "\"%input\"", "out", false),
        program("b", true, "\"%input\" \"%output\"", "webp", false),
    ]);
    // 2. The task is not failed by any of them
    let state = app.capture(1, save_run_copy_path());
    assert_eq!(state, TaskState::Completed, "the task: {:?}", app.task(1));
    // 3. Only `crash` and `b` were started (`missing` is not a file, `nostart` was refused before it ran); `b` still gets
    // the capture as its input because nothing replaced it
    assert_eq!(
        app.spawned(),
        vec![
            ("crash".to_owned(), argv(&[SHOT])),
            ("b".to_owned(), argv(&[SHOT, WEBP])),
        ]
    );
    // 4. The capture is there, `b` made its output, and the task continues with that output
    assert!(
        app.bytes_of(SHOT).is_some_and(|b| b.starts_with(b"\x89PNG")),
        "the capture is gone"
    );
    assert_eq!(app.bytes_of(WEBP), Some(b"B-OUT".to_vec()));
    assert_eq!(app.task(1).and_then(|t| t.file_path), Some(WEBP.to_owned()));
    assert_eq!(app.clipboard_text(), Some(WEBP.to_owned()));
}

/// Covers: [F-PIPE-15] [FS-06-07]
/// Spec (`actions-service.ts:68-86`): when every program fails nothing changes: the task keeps the capture as its file.
/// Boundary: the only active program crashes without making an output.
#[test]
fn when_every_program_fails_the_task_keeps_the_capture_as_its_file() {
    // 1. One active program that exits with an error and writes nothing
    let mut app = start(vec![program("crash", true, "\"%input\"", "out", false)]);
    // 2. The task completes and still has the capture as its file
    let state = app.capture(1, save_run_copy_path());
    assert_eq!(state, TaskState::Completed, "the task: {:?}", app.task(1));
    assert_eq!(app.spawned(), vec![("crash".to_owned(), argv(&[SHOT]))]);
    assert_eq!(app.task(1).and_then(|t| t.file_path), Some(SHOT.to_owned()));
    assert_eq!(app.clipboard_text(), Some(SHOT.to_owned()));
    assert!(
        app.bytes_of(SHOT).is_some_and(|b| b.starts_with(b"\x89PNG")),
        "the capture is gone"
    );
}

/// Covers: [F-PIPE-15] [FS-06-07]
/// Control (green today, proves the rig): no program is active, so `PerformActions` plans nothing (`plan-file-jobs.ts:16`),
/// no process starts and the file stays the capture. The same flags and scenario as the red tests.
#[test]
fn without_an_active_program_nothing_runs_and_the_file_stays_the_capture() {
    // 1. The only program is inactive
    let mut app = start(vec![program("x", false, "\"%input\" \"%output\"", "zzz", false)]);
    // 2. The capture is saved and its path copied; no program was started
    let state = app.capture(1, save_run_copy_path());
    assert_eq!(state, TaskState::Completed, "the task: {:?}", app.task(1));
    assert_eq!(app.spawned(), Vec::<(String, Vec<String>)>::new());
    assert_eq!(app.bytes_of("/p/Screenshots/shot.zzz"), None);
    assert_eq!(app.task(1).and_then(|t| t.file_path), Some(SHOT.to_owned()));
    assert_eq!(app.clipboard_text(), Some(SHOT.to_owned()));
}

/// Covers: [F-PIPE-15] [FS-06-07]
/// Boundary: an active program does not run when the capture does not ask for `PerformActions`.
#[test]
fn an_active_program_does_not_run_without_the_perform_actions_flag() {
    // 1. An active program, but the flags are only "save"
    let mut app = start(vec![program("a", true, "\"%input\" \"%output\"", "jpg", false)]);
    // 2. The capture is saved and nothing else happens
    let state = app.capture(1, AfterCaptureTasks::SAVE_IMAGE_TO_FILE);
    assert_eq!(state, TaskState::Completed, "the task: {:?}", app.task(1));
    assert_eq!(app.spawned(), Vec::<(String, Vec<String>)>::new());
    assert_eq!(app.bytes_of(JPG), None);
    assert_eq!(app.task(1).and_then(|t| t.file_path), Some(SHOT.to_owned()));
}
