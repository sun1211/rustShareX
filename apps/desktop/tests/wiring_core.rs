//! The desktop app's tray picks reach the UI only as requests (plan v7 card K7-07, steps 2 to 4): on the real `DesktopApp`
//! built the way `main` does it, over the platform fakes, with no window and no frame. A pick on the tray icon goes through
//! the app's own pick queue and the core's click rules; what comes out is what the frame would be asked to execute.
//!
//! Spec (card K7-07): "`wiring_core.rs::a_tray_pick_with_no_ui_emits_one_want_window`"; flow 19 section 2 (the tray icon's
//! double click opens the main window; a single click waits for a possible second click for the OS double-click interval).
//! Covers: [CC-2] [S-SHELL-01]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use eframe::egui;
use sharex_desktop::app::{DesktopApp, LaunchQueue, PICK_CLICK, PICK_DOUBLE_CLICK, ShowIntent, TrayPicks};
use sharex_desktop::compose::compose;
use sharex_desktop::logging::Logger;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_feature_tray::menu::TrayRows;
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_shell::{Shell, ViewportKind};
use sx_shell_core::UiRequest;

/// The app as `main` builds it, with no tray icon of the OS and no window, and the queue its tray picks arrive in.
fn rig() -> (DesktopApp, TrayPicks) {
    let mut platform = Platform::unsupported(
        Arc::new(MemoryFileSystem::new()),
        Arc::new(FakePaths::new("/p-root")),
    );
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    let tray = composed.tray.clone();
    // A shell over an egui context nobody draws into: a pick needs no frame
    let ctx = egui::Context::default();
    let shell = Shell::new(&ctx, composed.dispatcher, Arc::new(SystemClock::new())).expect("shell");
    let mut app = DesktopApp::new(
        shell,
        ShowIntent::default(),
        tray,
        None,
        Arc::new(Logger::new(None)),
        false,
        LaunchQueue::default(),
    );
    // The queue the tray's sink pushes into, shared with the app
    let picks = TrayPicks::default();
    app.set_tray_menu(TrayRows::default(), picks.clone());
    (app, picks)
}

/// A double click on the tray icon (the default action is "open the main window") asks the UI for the main window once, with no
/// window, no frame and no `egui` involved.
#[test]
fn a_tray_pick_with_no_ui_emits_one_want_window() {
    let (mut app, picks) = rig();
    // Nothing asked yet
    assert_eq!(app.take_window_requests(), Vec::<UiRequest>::new());
    picks.push(PICK_DOUBLE_CLICK.to_string());
    // No second click to wait for: the UI is not asked to look again
    assert_eq!(app.run_tray_picks(), None);
    assert_eq!(
        app.take_window_requests(),
        vec![UiRequest::WantWindow(ViewportKind::Main)]
    );
    // One pick is one request
    assert_eq!(app.take_window_requests(), Vec::<UiRequest>::new());
}

/// A single click waits for a possible second one: it asks the UI to look again after the interval, and asks for no window.
#[test]
fn a_single_tray_click_asks_the_ui_to_look_again_when_the_double_click_interval_ends() {
    let (mut app, picks) = rig();
    picks.push(PICK_CLICK.to_string());
    // The default settings have a double-click action, so the single click waits the OS interval
    assert_eq!(app.run_tray_picks(), Some(Duration::from_millis(500)));
    assert_eq!(app.take_window_requests(), Vec::<UiRequest>::new());
}
