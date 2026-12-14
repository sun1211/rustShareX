//! The mouse highlighter's two app-driven commands (FR-42, v4/03 A-3): it can start with the app and a recording can hold it on.
//!
//! Spec (`$TS` `mouse-highlighter-service.ts`, `recording-service.ts:242`; original `MouseHighlighterService.ActivateOnStartup`,
//! `BeginRecordingAsync`): with `MouseHighlighterOptions.AutoActivate` the highlighter turns on at start-up; a recording that asks for
//! it (`ScreenRecordMouseHighlighter`) keeps it on until the recording ends, and ending it never turns off what the user turned on.
//! The tests run the real host over the fake platform (`platform_host_with`) on the test kernel.
//! Covers: [F-T-27]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_tools_screen::host::{ScreenToolsHost, ToolsScreenWindows};
use sx_feature_tools_screen::real::{ScreenOptions, platform_host_with};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem};
use sx_tools_data::mouse_highlighter::HighlighterOptions;

/// A kernel with the screen tools over `platform`; the highlighter reads `options` each time it starts.
fn rig(platform: Platform, options: Arc<Mutex<HighlighterOptions>>) -> (TestKernel, ScreenToolsHost) {
    let host = platform_host_with(
        &platform,
        Box::new(|_| {}),
        ScreenOptions {
            picker: None,
            highlighter: Some(Arc::new(move || options.lock().unwrap().clone())),
        },
    );
    let k = TestKernel::with(KernelBuilder::new().add(ToolsScreenWindows::new(host.clone())))
        .platform(platform)
        .start()
        .unwrap();
    (k, host)
}

/// Options that start with the app.
fn auto() -> Arc<Mutex<HighlighterOptions>> {
    Arc::new(Mutex::new(HighlighterOptions {
        auto_activate: true,
        ..HighlighterOptions::default()
    }))
}

/// Covers: [F-T-27] the start-up command turns the highlighter on when the options ask for it.
#[test]
fn the_startup_command_turns_the_highlighter_on_when_the_options_ask_for_it() {
    let (mut k, host) = rig(fake_platform(), auto());
    k.dispatch_as(Origin::Ui, "tools_screen.highlighter.startup", json!({}))
        .unwrap();
    let state = host.highlighter().unwrap().state();
    // On by the user's own setting, as if they had pressed Start
    assert!(
        (state.active, state.manual, state.recording) == (true, true, false),
        "{state:?}"
    );
    host.highlighter().unwrap().set_active(false);
}

/// Covers: [F-T-27] the start-up command leaves the highlighter off when the options do not ask for it (the default).
#[test]
fn the_startup_command_leaves_it_off_without_the_option() {
    let (mut k, host) = rig(
        fake_platform(),
        Arc::new(Mutex::new(HighlighterOptions::default())),
    );
    k.dispatch_as(Origin::Ui, "tools_screen.highlighter.startup", json!({}))
        .unwrap();
    assert!(!host.highlighter().unwrap().state().active);
}

/// Covers: [F-T-27] a refused start at start-up leaves it off and says why in the window's error line.
#[test]
fn a_refused_start_at_startup_leaves_it_off_and_reports_the_reason() {
    // The bare platform has no mouse hook: the OS refuses
    let bare = Platform::unsupported(Arc::new(MemoryFileSystem::new()), Arc::new(FakePaths::new("/p")));
    let (mut k, host) = rig(bare, auto());
    k.dispatch_as(Origin::Ui, "tools_screen.highlighter.startup", json!({}))
        .unwrap();
    assert!(!host.highlighter().unwrap().state().active);
    assert!(host.hub().highlighter_error().is_some());
}

/// Covers: [F-T-27] a recording holds the highlighter on, and releasing turns it off again.
#[test]
fn a_recording_hold_turns_it_on_and_its_release_turns_it_off() {
    let (mut k, host) = rig(
        fake_platform(),
        Arc::new(Mutex::new(HighlighterOptions::default())),
    );
    k.dispatch_as(
        Origin::Ui,
        "tools_screen.highlighter.recording",
        json!({ "on": true }),
    )
    .unwrap();
    let held = host.highlighter().unwrap().state();
    // On for the recording only: not the user's own choice
    assert!(
        (held.active, held.manual, held.recording) == (true, false, true),
        "{held:?}"
    );
    // A second hold does not leak a second lease: one release ends it
    k.dispatch_as(
        Origin::Ui,
        "tools_screen.highlighter.recording",
        json!({ "on": true }),
    )
    .unwrap();
    k.dispatch_as(
        Origin::Ui,
        "tools_screen.highlighter.recording",
        json!({ "on": false }),
    )
    .unwrap();
    assert!(!host.highlighter().unwrap().state().active);
}

/// Covers: [F-T-27] releasing a hold that was never taken changes nothing, and the user's own highlighting survives a recording.
#[test]
fn a_release_without_a_hold_changes_nothing_and_the_users_own_highlighting_survives() {
    let (mut k, host) = rig(
        fake_platform(),
        Arc::new(Mutex::new(HighlighterOptions::default())),
    );
    // A release with nothing held
    k.dispatch_as(
        Origin::Ui,
        "tools_screen.highlighter.recording",
        json!({ "on": false }),
    )
    .unwrap();
    assert!(!host.highlighter().unwrap().state().active);
    // The user turns it on, a recording holds it and lets go: it is still the user's
    host.highlighter().unwrap().set_active(true);
    k.dispatch_as(
        Origin::Ui,
        "tools_screen.highlighter.recording",
        json!({ "on": true }),
    )
    .unwrap();
    k.dispatch_as(
        Origin::Ui,
        "tools_screen.highlighter.recording",
        json!({ "on": false }),
    )
    .unwrap();
    let state = host.highlighter().unwrap().state();
    assert!(
        (state.active, state.manual, state.recording) == (true, true, false),
        "{state:?}"
    );
    host.highlighter().unwrap().set_active(false);
}
