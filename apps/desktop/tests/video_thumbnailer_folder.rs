//! The video thumbnailer's "Default screenshots folder" location writes into the screenshots folder of the settings.
//!
//! Spec (`$ORIG` = ShareX 21 pinned in commit `6f1119d1`, `$TS` = the same commit):
//! - `$ORIG` `ShareX/TaskHelpers.cs` `OpenVideoThumbnailer` sets
//!   `VideoThumbnailOptions.DefaultOutputDirectory = GetScreenshotsFolder(taskSettings)` every time the tool opens.
//! - `$ORIG` `TaskHelpers.GetScreenshotsFolder` (no per-task override) is `Path.Combine(ScreenshotsParentFolder,
//!   Parse(SaveImageSubFolderPattern))`: the screenshots root, then the sub-folder the pattern names.
//! - `$ORIG` `VideoThumbnailer` `ThumbnailLocationType.DefaultFolder` writes into `DefaultOutputDirectory`; `$TS`
//!   `main/index.ts` `defaultFolder` is the same value with the pictures folder as the fallback.
//! - A folder that is never set is the empty string, and the thumbnails are written into whatever folder the app process
//!   runs in (the bug this file pins).
//!
//! The tests drive the real app path: `compose` (the real tasks pipeline), `settings.load`, the runtime settings frame hook
//! and the real `DesktopVideoHost` that the thumbnailer window asks. Only the OS is fake (in-memory file system).
//! Covers: [F-T-20] [S-TOOL-16] [FS-15-11]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use sharex_desktop::video_host::{DesktopVideoHost, native_host};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_tools_video::ui::host::VideoHost;
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_tools_data::video::ThumbnailLocation;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";

/// The app as one run of it: the real catalog over an in-memory platform, the app's runtime settings hook and the host the
/// thumbnailer window asks.
struct App {
    composed: Composed,
    hook: FrameHook,
    host: Arc<DesktopVideoHost>,
}

/// Starts the app the way `lib.rs` does: compose, load the settings, install the hook and build the video host.
fn start() -> App {
    let fs = MemoryFileSystem::new();
    let mut platform = Platform::unsupported(Arc::new(fs), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new`; the real clock, no waker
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
        PathBuf::from(PERSONAL),
        http,
        Box::new(|_| {}),
    );
    // The host is built once at start-up, before any setting is edited (the window keeps it for the whole run)
    let host = native_host(
        &composed.platform,
        String::new(),
        Arc::clone(&composed.pipeline),
        composed.tool_options.thumbnail.clone(),
    );
    let mut app = App { composed, hook, host };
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
            .expect("set a setting");
        self.frame();
    }

    /// One frame of the app: the hook looks at the settings.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }
}

/// Spec (`GetScreenshotsFolder`): with no sub-folder pattern the default folder is the screenshots root.
#[test]
fn the_default_folder_is_the_screenshots_root_when_the_pattern_is_empty() {
    let mut app = start();
    app.set("SaveImageSubFolderPattern", json!(""));
    // `<personal>/Screenshots` is the root the settings give when no custom path is on
    assert_eq!(
        app.host.thumbnail_options().default_output_directory.as_deref(),
        Some("/p/Screenshots")
    );
}

/// Spec (`GetScreenshotsFolder`): the sub-folder the pattern names is part of the folder.
#[test]
fn the_default_folder_includes_the_sub_folder_of_the_pattern() {
    let mut app = start();
    app.set("SaveImageSubFolderPattern", json!("shots"));
    assert_eq!(
        app.host.thumbnail_options().default_output_directory.as_deref(),
        Some("/p/Screenshots/shots")
    );
}

/// Spec (`AppPaths.ScreenshotsParentFolder`): a custom screenshots path replaces the root.
#[test]
fn the_default_folder_follows_a_custom_screenshots_path() {
    let mut app = start();
    // The custom path only counts while its switch is on; with no secondary path it is used without a folder check
    app.set("UseCustomScreenshotsPath", json!(true));
    app.set("CustomScreenshotsPath", json!("/custom"));
    app.set("SaveImageSubFolderPattern", json!(""));
    assert_eq!(
        app.host.thumbnail_options().default_output_directory.as_deref(),
        Some("/custom")
    );
}

/// Spec (`OpenVideoThumbnailer` runs at every open): an edit made after the host was built reaches the next read.
#[test]
fn a_settings_edit_after_start_up_reaches_the_next_read() {
    let mut app = start();
    app.set("SaveImageSubFolderPattern", json!("first"));
    assert_eq!(
        app.host.thumbnail_options().default_output_directory.as_deref(),
        Some("/p/Screenshots/first")
    );
    // The same host, a new pattern
    app.set("SaveImageSubFolderPattern", json!("second"));
    assert_eq!(
        app.host.thumbnail_options().default_output_directory.as_deref(),
        Some("/p/Screenshots/second")
    );
}

/// The folder is added to the options the user kept; nothing else of them changes.
#[test]
fn the_kept_options_stay_and_only_the_folder_is_added() {
    let mut app = start();
    app.set("SaveImageSubFolderPattern", json!(""));
    // The user picked "same folder as the video" and 7 thumbnails
    let mut kept = app.host.thumbnail_options();
    kept.output_location = ThumbnailLocation::ParentFolder;
    kept.thumbnail_count = 7;
    app.host.save_thumbnail_options(&kept, "/v/a.mp4");
    let again = app.host.thumbnail_options();
    // The user's choices are kept as they were
    assert_eq!(again.output_location, ThumbnailLocation::ParentFolder);
    assert_eq!(again.thumbnail_count, 7);
    // And the folder is still the screenshots folder
    assert_eq!(again.default_output_directory.as_deref(), Some("/p/Screenshots"));
}
