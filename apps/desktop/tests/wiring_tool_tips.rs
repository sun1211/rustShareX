//! What a tool says to the user reaches a toast: the "Strip metadata" result, an OCR failure and the screen color picker's
//! "Copied to clipboard" were handed to callbacks that dropped them (FR-50, v4/03 B-3).
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`):
//! - `$TS` `apps/desktop/src/main/index.ts:997` `notify` hands a tool's message to `notifications.showTip(text, general)`:
//!   a tip is a toast without a task, drawn with the user's `GeneralSettings` (`notification-service.ts:181`).
//! - `$TS` `apps/desktop/test/tool-jobs.test.ts` "StripMetadata ... tells the user the outcome": the outcome text is the
//!   message ("Metadata removed." / "There was no metadata to remove." / the failure).
//! - Original `ShareX/Tools/...` shows a `MessageBox` or a balloon tip for the same text.
//!
//! The tests drive the real app path: `compose` (the real tool hosts and sinks), the `StripMetadata` command, and the
//! app's runtime settings hook; the shell's inbox is a real inbox that the test drains, as the shell does each frame.
//! Only the OS is fake (the file system is in memory). Covers: [F-T-06] [F-NOTIF-05]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::inbox::{Inbox, InboxItem};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_raster::RgbaImage;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";

/// The app, the shell's inbox the sinks post into, and the runtime settings hook.
struct App {
    composed: Composed,
    inbox: Inbox,
    hook: sharex_desktop::app::FrameHook,
}

/// A fresh app whose late sender is wired to an inbox, as `Shell::new` wires it.
fn start() -> App {
    let mut platform = Platform::unsupported(
        Arc::new(MemoryFileSystem::new()),
        Arc::new(FakePaths::new("/p-root")),
    );
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The shell hands its inbox sender to the app the same way (`lib.rs`: `parts.sender.set(shell.sender())`)
    let (inbox, sender) = Inbox::channel(None);
    composed.toolbar.sender.set(sender);
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from(PERSONAL),
        http,
        Box::new(|_| {}),
    );
    let mut app = App {
        composed,
        inbox,
        hook,
    };
    // The first frame hands the loaded document to the pipeline
    (app.hook)(&mut app.composed.dispatcher);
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
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// Runs the `StripMetadata` command on `file` and pumps the job it starts.
    fn strip(&mut self, file: &str) {
        self.composed
            .dispatcher
            .dispatch(Request::new("tools.metadata.strip", Origin::Ui).params(json!({ "file": file })))
            .expect("the command runs");
        self.composed.dispatcher.pump(64);
    }

    /// The tips the tools asked for so far: the `notifications.show_tip` items of the inbox.
    fn tips(&self) -> Vec<InboxItem> {
        self.inbox
            .drain(64)
            .into_iter()
            .filter(|item| item.request.id == "notifications.show_tip")
            .collect()
    }
}

/// A real file in a folder of its own under the system temp folder (the metadata tool reads real files); the caller removes the folder.
fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
    // One folder per file name and process, so parallel tests never share a folder
    let dir = std::env::temp_dir().join(format!("sharex-tool-tips-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    // The file the tool will read
    std::fs::write(&path, bytes).unwrap();
    path
}

/// A small PNG without metadata.
fn picture_bytes() -> Vec<u8> {
    let image = RgbaImage::new(4, 4, vec![120; 4 * 4 * 4]).unwrap();
    sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap()
}

/// Spec: the outcome of "Strip metadata" is shown as a tip with exactly the tool's text.
#[test]
fn the_strip_metadata_result_is_shown_as_a_tip() {
    let mut app = start();
    let file = temp_file("clean.png", &picture_bytes());
    app.strip(&file.to_string_lossy());
    let tips = app.tips();
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
    // One tip, with the tool's text
    assert_eq!(tips.len(), 1, "one tip expected: {tips:?}");
    assert_eq!(
        tips[0].request.params["text"],
        json!("There was no metadata to remove.")
    );
}

/// Spec: a tip is drawn with the user's toast settings (`showTip(text, general)`), here the duration of the document.
#[test]
fn a_tip_uses_the_toast_settings_of_the_default_task_settings() {
    let mut app = start();
    // The user sets the toast duration on the Notifications page
    app.set(
        "DefaultTaskSettings.GeneralSettings.ToastWindowDuration",
        json!(7.0),
    );
    let file = temp_file("settings.png", &picture_bytes());
    app.strip(&file.to_string_lossy());
    let tips = app.tips();
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
    // The one tip carries the document's duration
    assert_eq!(tips.len(), 1, "one tip expected: {tips:?}");
    assert_eq!(
        tips[0].request.params["settings"]["toastWindowDuration"],
        json!(7.0)
    );
}

/// Edge case (failure path): a file that is no picture gives a tip with the tool's failure text, not silence.
#[test]
fn a_failed_strip_is_told_too() {
    let mut app = start();
    let file = temp_file("notes.txt", b"hello");
    app.strip(&file.to_string_lossy());
    let tips = app.tips();
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
    assert_eq!(tips.len(), 1, "one tip expected: {tips:?}");
    // The failure text is not empty
    assert!(
        tips[0].request.params["text"]
            .as_str()
            .is_some_and(|t| !t.is_empty()),
        "{tips:?}"
    );
}
