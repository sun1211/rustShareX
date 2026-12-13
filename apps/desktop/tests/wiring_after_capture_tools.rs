//! R-12: the after-capture tasks "Recognize text (OCR)", "Analyze image" and "Scan QR code" run in the desktop app.
//!
//! Spec (`docs/flow/06-image-task-pipeline.md` §4): "`DoOCR` flag → OCR the image (flow 15 §1) — **after** saving, so the
//! `.txt` lands next to the file." "`AnalyzeImage` (§7.4) opens Analyze image with the PNG image, not the saved file;
//! `ScanQRCode` (§7.5) uses the saved file when it exists." `$TS` `image-task-service.ts:291-312`: the `ocr` and
//! `analyze-image` steps hand the encoded picture to the host, `scan-qr-code` hands the saved file's path.
//!
//! Bug: the desktop's `PipelineHooks` implemented only effects, pin, print and actions. The trait answers "unavailable"
//! for every other method, so the three steps were skipped without a message while each feature worked on its own.
//!
//! The tests drive the real app path: `compose`, `settings.load`, a capture through `tasks.start_image`, the task queue,
//! and then the hubs the windows draw from (`OcrHub`, `ImageToolsHub`, `DataToolsHub`). Only the OS side is fake: the file
//! system (in memory), the clipboard and the OCR engine. A hook of the test's own would pass while the app stays broken.
//! Covers: [F-PIPE-14] [FS-06-04]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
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
use sx_feature_tools_data::data_tools::hub::Tool;
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{FakeOcr, FakePaths, MemoryFileSystem, MemorySecureStore, RecordingClipboard};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// The capture saved as `<personal>/Screenshots/` and the pattern `shot` with the PNG extension.
const SHOT: &str = "/p/Screenshots/shot.png";
/// The text file OCR writes beside the capture.
const SHOT_TXT: &str = "/p/Screenshots/shot.txt";
/// What the engine reads in every picture.
const READ: &str = "hello from the capture";

/// The app as one run of it: the real catalog over an in-memory platform.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
    clipboard: RecordingClipboard,
}

/// Starts the app the way `main` does: compose, load the settings, a fixed capture name; the OCR engine reads `read` in
/// every picture.
fn start_reading(read: &str) -> App {
    let fs = MemoryFileSystem::new();
    let clipboard = RecordingClipboard::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.clipboard = Arc::new(clipboard.clone());
    // The OCR engine knows English and reads the same words in every picture
    platform.ocr = Arc::new(FakeOcr::new(&[("en-US", "English")], read));
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new` (task steps run through it)
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // A fixed capture name and no dated sub-folder, so the paths are the same on every day
    for (path, value) in [
        ("SaveImageSubFolderPattern", json!("")),
        (
            "DefaultTaskSettings.UploadSettings.NameFormatPattern",
            json!("shot"),
        ),
    ] {
        composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application", "path": path, "value": value,
            })))
            .expect("set a setting");
    }
    // The same hook `lib.rs` installs: it hands the settings document to the capture pipeline (the capture's name)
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
        clipboard,
    };
    app.frame();
    app
}

/// The app with an engine that reads [`READ`].
fn start() -> App {
    start_reading(READ)
}

impl App {
    /// One frame of the app: the hook looks at the settings and the pipeline.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// The task as the queue holds it.
    fn state_of(&self, id: u64) -> Option<TaskState> {
        let view = self.composed.dispatcher.view();
        view.get::<TasksState>()
            .and_then(|s| s.queue.get(TaskId(id)).map(|t| t.state))
    }

    /// Pumps the app until the task ends (10 s at most); returns its state.
    fn finish(&mut self, id: u64) -> TaskState {
        let end = Instant::now() + Duration::from_secs(10);
        // Pump until the task reached an end state or the time runs out
        loop {
            let state = self.state_of(id);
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

    /// A capture of an 8 x 8 picture with `flags`, as the capturer hands it to the pipeline; returns how the task ended.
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
        self.finish(id)
    }

    /// The bytes of a file in the memory file system, `None` when it is not there.
    fn bytes_of(&self, path: &str) -> Option<Vec<u8>> {
        self.fs.read(Path::new(path)).ok()
    }

    /// Sets the OCR options the way the window's checkboxes do: silent mode and automatic copy.
    fn ocr_silent(&self, silent: bool) {
        // The saved options are read, changed in the two fields and saved again
        let io = self.composed.ocr.io();
        let mut options = io.options();
        // Silent mode has no window; the text goes to the clipboard on its own
        options.silent = silent;
        options.auto_copy = silent;
        io.set_options(options);
    }
}

/// Covers: [FS-06-04] `DoOCR` in silent mode: the text is copied and written beside the saved capture
#[test]
fn ocr_in_silent_mode_copies_the_text_and_writes_it_beside_the_capture() {
    let mut app = start();
    app.ocr_silent(true);
    // 1. The capture is saved, then read
    let state = app.capture(
        1,
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::DO_OCR,
    );
    assert_eq!(state, TaskState::Completed);
    assert!(app.bytes_of(SHOT).is_some(), "the capture is saved first");
    // 2. The recognized text is on the clipboard and in `shot.txt` next to `shot.png`
    assert_eq!(app.clipboard.read_text().unwrap().as_deref(), Some(READ));
    assert_eq!(app.bytes_of(SHOT_TXT).as_deref(), Some(READ.as_bytes()));
}

/// Covers: [FS-06-04] `DoOCR` with the window: the OCR window opens on the capture, knowing its file
#[test]
fn ocr_with_the_window_opens_the_session_on_the_capture() {
    let mut app = start();
    app.ocr_silent(false);
    let state = app.capture(
        2,
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::DO_OCR,
    );
    assert_eq!(state, TaskState::Completed);
    // The session holds the picture and the saved file's path (the text is saved beside it from the window)
    let session = app
        .composed
        .ocr
        .hub()
        .session()
        .expect("the OCR window has a session");
    assert!(
        session.png.is_some_and(|png| png.starts_with(b"\x89PNG")),
        "a PNG picture"
    );
    assert_eq!(session.source.as_deref(), Some(SHOT));
    // Nothing was written without the user asking
    assert!(app.bytes_of(SHOT_TXT).is_none());
}

/// Covers: [FS-06-04] `DoOCR` where the engine finds no text: nothing copied and no empty `.txt`
#[test]
fn ocr_that_finds_no_text_copies_nothing_and_writes_no_file() {
    // An engine that reads nothing
    let mut app = start_reading("");
    app.ocr_silent(true);
    let state = app.capture(
        3,
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::DO_OCR,
    );
    // The task still ends well: finding no text is not a failure of the capture
    assert_eq!(state, TaskState::Completed);
    assert!(app.clipboard.read_text().unwrap().is_none_or(|t| t.is_empty()));
    assert!(app.bytes_of(SHOT_TXT).is_none(), "no empty text file");
}

/// Covers: [FS-06-04] `AnalyzeImage` opens Analyze image on the PNG of the capture, not on the saved file
#[test]
fn analyze_image_opens_the_analyze_session_with_the_capture_picture() {
    let mut app = start();
    let state = app.capture(
        4,
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::ANALYZE_IMAGE,
    );
    assert_eq!(state, TaskState::Completed);
    // The session holds PNG bytes whose pixels are the capture's
    let session = app
        .composed
        .image_tools
        .hub()
        .analyze()
        .expect("an Analyze session");
    let png = session.image.expect("the session has the picture");
    let decoded = sx_codecs::decode_image(&png, true).expect("the session picture is a PNG");
    assert_eq!((decoded.width(), decoded.height()), (8, 8));
    assert_eq!(decoded.data(), &[200u8; 8 * 8 * 4][..]);
}

/// Covers: [FS-06-04] `ScanQRCode` opens the QR window scanning the saved file
#[test]
fn scan_qr_code_opens_the_qr_window_on_the_saved_file() {
    let mut app = start();
    let state = app.capture(
        5,
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::SCAN_QR_CODE,
    );
    assert_eq!(state, TaskState::Completed);
    // The window's request names the saved file
    let slot = app
        .composed
        .data_tools
        .hub()
        .slot(Tool::Qr)
        .expect("the QR window was asked to open");
    assert!(slot.open);
    assert_eq!(slot.arg.as_deref(), Some(format!("scan:file:{SHOT}").as_str()));
}

/// Covers: [FS-06-04] `ScanQRCode` with no saved file: no window, and the task still ends `Completed`
#[test]
fn scan_qr_code_without_a_saved_file_opens_nothing_and_the_task_completes() {
    let mut app = start();
    // The picture is only copied: there is no file to scan
    let state = app.capture(
        6,
        AfterCaptureTasks::COPY_IMAGE_TO_CLIPBOARD | AfterCaptureTasks::SCAN_QR_CODE,
    );
    assert_eq!(state, TaskState::Completed);
    assert!(
        app.composed
            .data_tools
            .hub()
            .slot(Tool::Qr)
            .is_none_or(|s| !s.open)
    );
}
