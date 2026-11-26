//! A `Platform` made only of fakes (R1-09): the bundle every feature test starts from.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/fakes/` wiring.

use std::path::Path;
use std::sync::Arc;
use sx_platform::bundle::Platform;
use sx_platform::fake::{
    FakeCursorAndWallpaper, FakeGlobalHotkeys, FakeInputHooks, FakeInputSynthesizer, FakeIntegration,
    FakeMediaDevices, FakeNetworkStats, FakeOcr, FakePaths, FakePermissions, FakePolicySource,
    FakeProcessRunner, FakeRedirectReceiver, FakeRemoteServers, FakeSingleInstance, FakeSmtp, FakeUpdater,
    FixtureScreenCapturer, ManualWatcher, MemoryFileSystem, MemoryHistoryDb, MemorySecureStore,
    RecordingClipboard, RecordingLauncher, RecordingPrinter, RecordingSoundPlayer, RecordingTray,
    ReplayHttpClient, ScriptedDialogs, ScriptedWindowInspector,
};

/// Folder of the single-display layout used for the default fake screen.
fn single_display_folder() -> std::path::PathBuf {
    // crates/kernel -> crates -> repo root.
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/single")
}

/// Every service is an in-memory fake rooted at `/test`. `ml` stays `Unsupported` (tests register models on
/// their own `FakeMl` and replace the field).
pub fn fake_platform() -> Platform {
    let mut p = Platform::unsupported(
        Arc::new(MemoryFileSystem::new()),
        Arc::new(FakePaths::new("/test")),
    );
    p.watcher = Arc::new(ManualWatcher::new());
    // The screen fake needs the fixture folder; without it the fields keep their `Unsupported` stubs.
    if let Ok(screen) = FixtureScreenCapturer::from_folder(&single_display_folder()) {
        let screen = Arc::new(screen);
        p.displays = screen.clone();
        p.capturer = screen;
    }
    // Window list and control share one scripted fake.
    let windows = Arc::new(ScriptedWindowInspector::new());
    p.windows = windows.clone();
    p.window_controller = windows;
    // Cursor and wallpaper share one fake too.
    let cursor = Arc::new(FakeCursorAndWallpaper::new());
    p.cursor = cursor.clone();
    p.wallpaper = cursor;
    // Input and clipboard.
    p.hotkeys = Arc::new(FakeGlobalHotkeys::new());
    p.input = Arc::new(FakeInputSynthesizer::new());
    p.hooks = Arc::new(FakeInputHooks::new());
    p.clipboard = Arc::new(RecordingClipboard::new());
    // Shell and system services.
    p.launcher = Arc::new(RecordingLauncher::new());
    p.process = Arc::new(FakeProcessRunner::new());
    p.tray = Arc::new(RecordingTray::new());
    p.dialogs = Arc::new(ScriptedDialogs::new());
    p.sound = Arc::new(RecordingSoundPlayer::new());
    p.printer = Arc::new(RecordingPrinter::new());
    p.integration = Arc::new(FakeIntegration::new());
    p.policy = Arc::new(FakePolicySource::new());
    p.permissions = Arc::new(FakePermissions::new());
    p.single_instance = Arc::new(FakeSingleInstance::new());
    p.updater = Arc::new(FakeUpdater::new());
    p.network_stats = Arc::new(FakeNetworkStats::default());
    // Data, network and media services.
    p.secure_store = Arc::new(MemorySecureStore::new());
    p.history = Arc::new(MemoryHistoryDb::new());
    p.http = Arc::new(ReplayHttpClient::new(Vec::new()));
    let remote = Arc::new(FakeRemoteServers::new());
    p.ftp = remote.clone();
    p.sftp = remote;
    p.smtp = Arc::new(FakeSmtp::new());
    p.oauth = Arc::new(FakeRedirectReceiver::new());
    let media = Arc::new(FakeMediaDevices::default());
    p.media = media.clone();
    p.system_audio = media;
    p.ocr = Arc::new(FakeOcr::new(&[("en", "English")], ""));
    p
}
