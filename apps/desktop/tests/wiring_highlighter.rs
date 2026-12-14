//! The mouse highlighter starts with the app and a recording holds it on (FR-42, v4/03 A-3).
//!
//! Spec (`$TS` / original): `MouseHighlighterOptions.AutoActivate` turns the highlighter on once, when the app starts
//! (`ActivateOnStartup`, flow 01 §7); a recording whose settings have `ScreenRecordMouseHighlighter` holds it on from the start
//! of the recording to its end (`BeginRecordingAsync`, flow 11 §3), and the end never turns off what the user turned on.
//!
//! The tests run the real settings feature and the real screen tools host with the app's own frame hooks. The recorder's state
//! is the one thing played by a stand-in (a real recording needs FFmpeg and the screen): a feature that owns the real
//! `RecordingState` slice and lets the test set it.
//! Covers: [F-T-27]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, VERSION, compose};
use sharex_desktop::highlighter_hooks::frame_hook;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_recording::commands::RecordingState;
use sx_feature_tools_screen::host::{ScreenToolsHost, ToolsScreenWindows};
use sx_feature_tools_screen::real::{ScreenOptions, platform_host_with};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
    Request,
};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::fs::FileSystem;
use sx_tools_data::mouse_highlighter::HighlighterOptions;

/// The app with its settings loaded from `file`, and the hook under test running after the tool options' hooks.
struct App {
    composed: Composed,
    hooks: Vec<FrameHook>,
}

/// An app whose `ApplicationConfig.json` holds `auto_activate` for the highlighter; `fake_hook` = the mouse hook accepts a start.
fn started(auto_activate: bool, fake_hook: bool) -> App {
    let mut app = unloaded(auto_activate, fake_hook);
    app.load();
    app
}

/// [`started`] before the settings are loaded (the app's first frames run before the load finishes).
fn unloaded(auto_activate: bool, fake_hook: bool) -> App {
    let fs = MemoryFileSystem::new();
    let text = json!({
        "ApplicationVersion": VERSION,
        "DefaultTaskSettings": { "ToolsSettings": { "MouseHighlighterOptions": { "AutoActivate": auto_activate } } },
    })
    .to_string();
    fs.write_atomic(Path::new("/p/ApplicationConfig.json"), text.as_bytes(), false)
        .unwrap();
    let mut platform = Platform::unsupported(Arc::new(fs), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    // A hook that accepts a start (the bare platform refuses it, as an OS without the grant would)
    if fake_hook {
        platform.hooks = Arc::new(sx_platform::fake::FakeInputHooks::new());
    }
    let composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    // The hooks as `lib.rs` installs them: the tool options first, then the highlighter's
    let mut hooks = composed.tool_options.frame_hooks();
    hooks.push(frame_hook());
    App { composed, hooks }
}

impl App {
    /// The start-up load of the settings.
    fn load(&mut self) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load");
    }

    /// One frame of the app.
    fn frame(&mut self) {
        for hook in &mut self.hooks {
            hook(&mut self.composed.dispatcher);
        }
    }
}

/// Covers: [F-T-27] FR-42: with `AutoActivate` the highlighter is on after the first frames, as if the user pressed Start.
#[test]
fn the_highlighter_starts_with_the_app_when_auto_activate_is_set() {
    let mut app = started(true, true);
    // Two frames: the options are read, then the start-up command runs
    app.frame();
    app.frame();
    // On by the user's own setting, not by a recording
    let state = app.composed.screen_tools.highlighter().unwrap().state();
    assert!((state.active, state.manual) == (true, true), "{state:?}");
    app.composed.screen_tools.highlighter().unwrap().set_active(false);
}

/// Covers: [F-T-27] the start waits for the settings: frames before the load do not use the defaults and forget the option.
#[test]
fn the_start_waits_until_the_settings_are_loaded() {
    let mut app = unloaded(true, true);
    // The first frames run before the settings are there
    app.frame();
    app.frame();
    assert!(!app.composed.screen_tools.highlighter().unwrap().state().active);
    // The load finishes: the saved option is used
    app.load();
    app.frame();
    app.frame();
    assert!(app.composed.screen_tools.highlighter().unwrap().state().active);
    app.composed.screen_tools.highlighter().unwrap().set_active(false);
}

/// Covers: [F-T-27] without `AutoActivate` (the default) the highlighter stays off.
#[test]
fn the_highlighter_stays_off_without_auto_activate() {
    let mut app = started(false, true);
    app.frame();
    app.frame();
    assert!(!app.composed.screen_tools.highlighter().unwrap().state().active);
}

/// Covers: [F-T-27] the start is asked for once: a user who turns the highlighter off keeps it off.
#[test]
fn the_user_who_turns_it_off_keeps_it_off() {
    let mut app = started(true, true);
    app.frame();
    assert!(app.composed.screen_tools.highlighter().unwrap().state().active);
    // The user stops it; later frames must not start it again
    app.composed.screen_tools.highlighter().unwrap().set_active(false);
    app.frame();
    app.frame();
    assert!(!app.composed.screen_tools.highlighter().unwrap().state().active);
}

/// Covers: [F-T-27] a refused start (no mouse access) leaves it off and is not retried every frame.
#[test]
fn a_refused_start_leaves_it_off_without_a_retry_loop() {
    // The bare platform's mouse hook refuses to start
    let mut app = started(true, false);
    app.frame();
    app.frame();
    assert!(!app.composed.screen_tools.highlighter().unwrap().state().active);
    // The refusal is told to the window's error line
    assert!(app.composed.screen_tools.hub().highlighter_error().is_some());
    // Cleared by hand: another frame does not ask again
    app.composed.screen_tools.hub().set_highlighter_error(None);
    app.frame();
    assert!(app.composed.screen_tools.hub().highlighter_error().is_none());
}

/// Sets the recorder's state in the stand-in below.
struct SetRecording;

impl Command for SetRecording {
    const ID: &'static str = "test.recording_state";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.recording_state")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        // The phase names the recorder reports
        let phase = match p["phase"].as_str().unwrap_or("idle") {
            "countdown" => "countdown",
            "recording" => "recording",
            "paused" => "paused",
            "done" => "done",
            _ => "idle",
        };
        ctx.write::<RecordingState, _>(|s| {
            s.running = p["running"].as_bool().unwrap_or(false);
            s.highlighter = p["highlighter"].as_bool().unwrap_or(false);
            s.phase = phase;
        })
    }
}

/// Owns the real `RecordingState` slice.
struct Recorder;

impl Feature for Recorder {
    fn id(&self) -> &'static str {
        "recorder-stand-in"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, RecordingState::default())?;
        ins.command::<SetRecording>()
    }
}

/// The real screen tools host with a mouse hook that accepts a start, and the recorder's stand-in, on one kernel.
struct Rig {
    k: TestKernel,
    host: ScreenToolsHost,
    hook: FrameHook,
}

fn rig() -> Rig {
    let platform = fake_platform();
    let host = platform_host_with(
        &platform,
        Box::new(|_| {}),
        ScreenOptions {
            picker: None,
            highlighter: Some(Arc::new(HighlighterOptions::default)),
        },
    );
    let k = TestKernel::with(
        KernelBuilder::new()
            .add(Recorder)
            .add(ToolsScreenWindows::new(host.clone())),
    )
    .platform(platform)
    .start()
    .unwrap();
    Rig {
        k,
        host,
        hook: frame_hook(),
    }
}

impl Rig {
    /// The recorder reports `state`, then one frame of the app runs.
    fn recorder_says(&mut self, running: bool, highlighter: bool, phase: &str) {
        self.k
            .dispatch_as(
                Origin::Ui,
                "test.recording_state",
                json!({ "running": running, "highlighter": highlighter, "phase": phase }),
            )
            .unwrap();
        (self.hook)(self.k.dispatcher());
        self.k.settle().unwrap();
    }

    fn state(&self) -> sx_feature_tools_screen::highlighter::HighlighterState {
        self.host.highlighter().unwrap().state()
    }
}

/// Covers: [F-T-27] FR-42: a recording that asked for the highlighter holds it on while it records and lets go when it ends.
#[test]
fn a_recording_that_asked_for_it_holds_the_highlighter_on_until_it_ends() {
    let mut r = rig();
    // The run was asked for but the recorder has not started (the region is still being picked): nothing yet
    r.recorder_says(true, true, "idle");
    assert!(!r.state().active);
    // The recording runs: held on, but not the user's own choice
    r.recorder_says(true, true, "recording");
    let held = r.state();
    assert!(
        (held.active, held.manual, held.recording) == (true, false, true),
        "{held:?}"
    );
    // Paused is still the recording
    r.recorder_says(true, true, "paused");
    assert!(r.state().active);
    // The run ends
    r.recorder_says(false, false, "done");
    assert!(!r.state().active);
}

/// Covers: [F-T-27] a recording that did not ask for the highlighter leaves it alone.
#[test]
fn a_recording_that_did_not_ask_leaves_the_highlighter_off() {
    let mut r = rig();
    r.recorder_says(true, false, "recording");
    assert!(!r.state().active);
}

/// Covers: [F-T-27] the end of a recording keeps the highlighter on when the user had turned it on.
#[test]
fn the_end_of_a_recording_keeps_what_the_user_turned_on() {
    let mut r = rig();
    // The user started it by hand
    r.host.highlighter().unwrap().set_active(true);
    // A recording holds it and ends
    r.recorder_says(true, true, "recording");
    r.recorder_says(false, false, "done");
    // Still the user's
    let state = r.state();
    assert!(
        (state.active, state.manual, state.recording) == (true, true, false),
        "{state:?}"
    );
    r.host.highlighter().unwrap().set_active(false);
}
