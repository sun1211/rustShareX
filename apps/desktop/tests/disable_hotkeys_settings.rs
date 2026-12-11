//! A `DisableHotkeys` edit in the Settings window is applied at once, not at the next start (BUG-05).
//!
//! Spec, in the order of authority:
//! - Original `HotkeyManager.RegisterHotkey` registers a hotkey only `if (!ApplicationState.Settings.DisableHotkeys ||
//!   hotkeySetting.TaskSettings.Job == HotkeyType.DisableHotkeys)`; `HotkeyManager.ToggleHotkeys(bool hotkeysDisabled)`
//!   calls `RegisterAllHotkeys()` when enabled and `UnregisterAllHotkeys(false, true)` when disabled. The Settings window
//!   (`ApplicationSettingsWindow.axaml`, `ApplicationSettingsViewModel.DisableHotkeys`) edits the same
//!   `ApplicationConfig.DisableHotkeys` member.
//! - `$TS` `apps/desktop/e2e/runtime-settings.test.ts` "[FS-01-10][F-APP-14] Disable hotkeys unregisters the workflow
//!   hotkeys and re-enabling registers them again" (E2E-REPORT, settings-runtime case 3): tick it, the count drops; untick
//!   it, "the sorted list equals the original". `runtime-settings-host.ts` re-registers silently on a `DisableHotkeys`
//!   edit, and `runtime-apply.ts` (`changedRuntimeSubsystems`, `sameValue`) re-runs a subsystem only when one of its keys
//!   changed, so an unrelated or an unchanged value touches nothing.
//!
//! One difference, on purpose: the original Avalonia window applies its edits when the window closes
//! (`ApplicationSettingsViewModel.Dispose` → `ApplicationSettingsRuntime.Apply`); `$TS` applies each edit at once, and so
//! does the bug report ("saved but not applied"). These tests follow `$TS`: the registration must follow the edit before
//! the save pause has passed.
//!
//! The Settings window sends `settings.set` with `{ section: "application", path: "DisableHotkeys", value }` as `Origin::Ui`
//! (`features/core/settings/src/ui/events.rs`, `action_intent`); the tests send exactly that into the real catalog of the
//! desktop app on native files in a temporary personal folder. Only the OS hotkey registration is the fake, wrapped to log
//! every call it gets so "nothing was touched" can be told from "touched and put back".

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::compose::{Composed, compose, current_os, machine_capabilities};
use sharex_desktop::config::parse;
use sharex_desktop::logging::Logger;
use sharex_desktop::startup;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_catalog::capabilities::rows;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::hotkey_status::HotkeyStatus;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::FakeClock;
use sx_kernel::{CommandError, Dispatcher, Request};
use sx_platform::PlatformResult;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakeGlobalHotkeys, MemorySecureStore};
use sx_platform::input::{GlobalHotkeys, HotkeySink};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;

/// The workflows a fresh install has (original `HotkeyManager.GetDefaultHotkeyList`: five), each with a hotkey.
const DEFAULT_WORKFLOWS: usize = 5;

/// What the OS holds on a macOS install: the macOS defaults Ctrl+Option+1..5 (`$TS` `settings-hotkeys.test.ts`,
/// `MAC_DEFAULTS`), as the fake spells them at registration.
const MACOS_DEFAULTS: [&str; 5] = [
    "Control+Alt+1",
    "Control+Alt+2",
    "Control+Alt+3",
    "Control+Alt+4",
    "Control+Alt+5",
];

/// A fresh empty personal folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sharex-disable-hotkeys-settings-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// The OS hotkey registration of the test: the platform fake, plus a log of every register and unregister it received.
#[derive(Clone)]
struct OsHotkeys {
    inner: FakeGlobalHotkeys,
    calls: Arc<Mutex<Vec<String>>>,
}

impl OsHotkeys {
    fn new() -> Self {
        Self {
            inner: FakeGlobalHotkeys::new(),
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Notes one call of the feature on the OS.
    fn note(&self, call: String) {
        self.calls.lock().expect("the call log").push(call);
    }

    /// The calls since the last `forget_calls`.
    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("the call log").clone()
    }

    /// Starts a fresh log (what happened before it is not the subject of the next assertion).
    fn forget_calls(&self) {
        self.calls.lock().expect("the call log").clear();
    }

    /// The registered accelerators, sorted (the e2e compares "the sorted list").
    fn sorted(&self) -> Vec<String> {
        let mut list = self.inner.accelerators();
        list.sort();
        list
    }
}

impl GlobalHotkeys for OsHotkeys {
    fn register(&self, id: &str, accelerator: &str) -> PlatformResult<()> {
        self.note(format!("register {accelerator}"));
        self.inner.register(id, accelerator)
    }

    fn unregister(&self, id: &str) -> PlatformResult<()> {
        self.note(format!("unregister {id}"));
        self.inner.unregister(id)
    }

    fn status(&self, id: &str) -> sx_platform::input::HotkeyStatus {
        self.inner.status(id)
    }

    fn set_sink(&self, sink: HotkeySink) -> PlatformResult<()> {
        self.inner.set_sink(sink)
    }
}

/// The app as one run of it: the real catalog on native files, a runtime on a clock the test moves, the fake OS hotkeys.
struct App {
    composed: Composed,
    clock: FakeClock,
    os: OsHotkeys,
}

/// Starts the app on `personal` the way `main` does: compose, then the start-up commands.
fn launch(personal: &Path) -> App {
    let os = OsHotkeys::new();
    let mut platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    // The one fake: the OS registration the hotkeys feature talks to (a real one would grab keys of the machine)
    platform.hotkeys = Arc::new(os.clone());
    let mut composed = compose(platform, personal, &|_| None).expect("compose");
    // Timers (the settings' save pause) and effects (the registration) need a runtime, which the shell gives the real app
    let clock = FakeClock::new();
    composed.dispatcher.set_clock(Arc::new(clock.clone()));
    let runtime = Runtime::new(
        RuntimeConfig {
            cpu_threads: 2,
            io_threads: 2,
        },
        Arc::new(clock.clone()),
        None,
    )
    .expect("runtime");
    composed.dispatcher.attach_runtime(runtime);
    let mut app = App { composed, clock, os };
    // This machine's capability table, so the jobs feature accepts its jobs
    let table = rows(&machine_capabilities(current_os(), Arch::Arm64, &|_| None));
    startup::run(
        &mut app.composed.dispatcher,
        &parse(&[]).options,
        &table,
        &Logger::new(None),
    );
    app.settle();
    app
}

impl App {
    fn dispatcher(&mut self) -> &mut Dispatcher {
        &mut self.composed.dispatcher
    }

    /// Runs what arrived from the effect worker, the pools and the timers until nothing is left (as the shell does each frame).
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        // One pass per batch: handled commands may start more work
        loop {
            self.dispatcher().runtime().expect("runtime").effects.flush();
            // A batch ran: its effects and jobs may need another pass
            if !self.dispatcher().pump(256).is_empty() {
                continue;
            }
            let running = self.dispatcher().runtime().expect("runtime").jobs.running_count();
            // Nothing arrived and nothing runs: settled
            if running == 0 {
                return;
            }
            // A job is still on its pool: wait for its completion, but not forever
            assert!(Instant::now() < deadline, "{running} job(s) still running");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Runs a command as the user's window would and returns its output or its refusal, settled.
    fn try_run(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let out = self
            .dispatcher()
            .dispatch(Request::new(id, Origin::Ui).params(params))
            .map(|done| done.output);
        self.settle();
        out
    }

    /// Runs a command that must be accepted and returns its output.
    fn run(&mut self, id: &str, params: Value) -> Value {
        self.try_run(id, params)
            .unwrap_or_else(|e| panic!("{id} failed: {e:?}"))
    }

    /// An edit in the Settings window: the command its control sends (`action_intent` of `Action::Set`). Returns the refusal, if any.
    fn try_edit(&mut self, path: &str, value: Value) -> Result<Value, CommandError> {
        self.try_run(
            "settings.set",
            json!({ "section": "application", "path": path, "value": value }),
        )
    }

    /// An edit the settings accept.
    fn edit(&mut self, path: &str, value: Value) {
        self.try_edit(path, value)
            .unwrap_or_else(|e| panic!("editing {path} failed: {e:?}"));
    }

    /// Lets the settings' save pause pass (the pause is 500 ms; a save made at once is also done by then).
    fn wait_for_the_save(&mut self) {
        self.clock.advance(Duration::from_secs(1));
        self.settle();
    }

    /// Whether the hotkey settings window shows its "hotkeys are disabled" banner.
    fn banner(&mut self) -> bool {
        let view = self.dispatcher().view();
        !view.get::<HotkeyStatus>().expect("the status view").enabled
    }

    /// `DisableHotkeys` as the tray menu reads it: its label is "Enable hotkeys" while this is true.
    fn tray_flag(&mut self) -> Option<bool> {
        let view = self.dispatcher().view();
        view.get::<AppConfigView>()
            .expect("the config view")
            .menu_settings
            .get("DisableHotkeys")
            .and_then(Value::as_bool)
    }
}

/// `DisableHotkeys` as `ApplicationConfig.json` holds it; `None` when the file or the member is missing.
fn saved_flag(personal: &Path) -> Option<bool> {
    // A missing file is "not saved yet"; any other read failure is a broken test setup
    let text = match std::fs::read_to_string(personal.join("ApplicationConfig.json")) {
        Ok(text) => text,
        // Nothing was saved yet
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => panic!("ApplicationConfig.json is unreadable: {e}"),
    };
    let document: Value = serde_json::from_str(&text).expect("ApplicationConfig.json is JSON");
    document.get("DisableHotkeys").and_then(Value::as_bool)
}

/// Starts an app, checks it holds the five defaults, and returns it with the sorted list the OS holds (the e2e's `before`).
fn start_with_the_defaults(personal: &Path) -> (App, Vec<String>) {
    let app = launch(personal);
    let before = app.os.sorted();
    // The precondition of every test: a fresh install registered its five default hotkeys
    assert_eq!(
        before.len(),
        DEFAULT_WORKFLOWS,
        "the defaults are registered at start: {before:?}"
    );
    // On macOS the five are Ctrl+Option+1..5, which is spelled out in the spec
    if cfg!(target_os = "macos") {
        assert_eq!(
            before, MACOS_DEFAULTS,
            "the macOS defaults are registered at start"
        );
    }
    (app, before)
}

/// Covers: [FS-01-10] [F-APP-14] [F-HK-05]
/// Bug (BUG-05): ticking "Disable hotkeys" in the settings saved the flag but left every hotkey registered.
/// Scenario: tick it; the OS holds nothing before the save pause has passed, the banner shows, the tray reads the flag.
#[test]
fn ticking_disable_hotkeys_unregisters_every_hotkey_at_once() {
    let personal = scratch("tick");
    let (mut app, _before) = start_with_the_defaults(&personal);
    // 1. The edit the window sends; no clock is moved, so the answer is the edit's own, not a later save's
    app.edit("DisableHotkeys", json!(true));
    // 2. Nothing stays registered (the default list has no DisableHotkeys workflow that could stay)
    assert_eq!(
        app.os.sorted(),
        Vec::<String>::new(),
        "every hotkey is unregistered by the edit"
    );
    // 3. The hotkey window and the tray follow the same flag
    assert!(app.banner(), "the hotkey window shows the disabled banner");
    assert_eq!(app.tray_flag(), Some(true), "the tray menu reads the flag as set");
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [FS-01-10] [F-APP-14] [F-HK-05]
/// `$TS` e2e: "re-enabling registers them again ... the sorted list equals the original".
/// Scenario: tick, then untick; the OS holds the same five accelerators as before and the banner is gone.
#[test]
fn unticking_disable_hotkeys_registers_the_same_hotkeys_again() {
    let personal = scratch("untick");
    let (mut app, before) = start_with_the_defaults(&personal);
    app.edit("DisableHotkeys", json!(true));
    // The precondition of this test: the tick took effect
    assert_eq!(
        app.os.sorted(),
        Vec::<String>::new(),
        "the tick unregistered everything"
    );
    // 1. Untick: the same set is back, none missing and none twice
    app.edit("DisableHotkeys", json!(false));
    assert_eq!(
        app.os.sorted(),
        before,
        "the same accelerators are registered again"
    );
    assert_eq!(app.os.sorted().len(), DEFAULT_WORKFLOWS, "all five are back");
    // 2. The banner and the tray follow
    assert!(!app.banner(), "the banner is gone");
    assert_eq!(
        app.tray_flag(),
        Some(false),
        "the tray menu reads the flag as unset"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-APP-14] boundary: the same value twice
/// `$TS` `runtime-apply.ts` `sameValue`: an unchanged key re-runs nothing, so the OS registration is not touched.
/// Scenario: on at start then off again twice; the second edit of each value makes no OS call.
#[test]
fn the_same_value_twice_changes_nothing() {
    let personal = scratch("twice");
    let (mut app, before) = start_with_the_defaults(&personal);
    // 1. Unticked at start and unticked again: nothing to do
    app.os.forget_calls();
    app.edit("DisableHotkeys", json!(false));
    assert_eq!(
        app.os.calls(),
        Vec::<String>::new(),
        "an unchanged false makes no OS call"
    );
    assert_eq!(app.os.sorted(), before, "the registration is as it was");
    // 2. Ticked twice: the first registers nothing, the second makes no call
    app.edit("DisableHotkeys", json!(true));
    app.os.forget_calls();
    app.edit("DisableHotkeys", json!(true));
    assert_eq!(
        app.os.calls(),
        Vec::<String>::new(),
        "an unchanged true makes no OS call"
    );
    assert_eq!(app.os.sorted(), Vec::<String>::new(), "still nothing registered");
    // 3. Unticked twice: the first registers the five, the second registers nothing more
    app.edit("DisableHotkeys", json!(false));
    app.os.forget_calls();
    app.edit("DisableHotkeys", json!(false));
    assert_eq!(
        app.os.calls(),
        Vec::<String>::new(),
        "an unchanged false after a tick makes no OS call"
    );
    assert_eq!(app.os.sorted(), before, "the five stay registered once each");
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-APP-14] boundary: an edit of another application setting
/// `$TS` `runtime-apply.ts` `changedRuntimeSubsystems`: only a subsystem whose own keys changed is re-applied.
/// Scenario: edit `DevMode` and the neighbour `DisableHotkeysOnFullscreen` (a check made when a key is pressed, not when it is
/// registered: original `HotkeyManager` trigger); neither touches the registration, enabled or disabled.
#[test]
fn an_unrelated_application_edit_does_not_touch_the_registration() {
    let personal = scratch("unrelated");
    let (mut app, before) = start_with_the_defaults(&personal);
    // 1. Hotkeys on: the edits leave the five alone
    app.os.forget_calls();
    app.edit("DevMode", json!(true));
    app.edit("DisableHotkeysOnFullscreen", json!(true));
    assert_eq!(
        app.os.calls(),
        Vec::<String>::new(),
        "an unrelated edit makes no OS call while enabled"
    );
    assert_eq!(app.os.sorted(), before, "the five are still registered");
    // 2. Hotkeys off: the edits do not bring them back
    app.edit("DisableHotkeys", json!(true));
    app.os.forget_calls();
    app.edit("DevMode", json!(false));
    app.edit("DisableHotkeysOnFullscreen", json!(false));
    assert_eq!(
        app.os.calls(),
        Vec::<String>::new(),
        "an unrelated edit makes no OS call while disabled"
    );
    assert_eq!(app.os.sorted(), Vec::<String>::new(), "nothing is registered");
    assert!(app.banner(), "the banner still shows");
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-APP-14] [F-SET-01] the edit is saved
/// Original: `DisableHotkeys` is an `ApplicationConfig` member; the settings save writes it.
/// Scenario: tick, let the save pause pass, read the file; untick, same.
#[test]
fn the_saved_document_holds_the_new_value() {
    let personal = scratch("saved");
    let (mut app, _before) = start_with_the_defaults(&personal);
    // 1. Ticked: the file says true
    app.edit("DisableHotkeys", json!(true));
    app.wait_for_the_save();
    assert_eq!(
        saved_flag(&personal),
        Some(true),
        "the tick is saved as DisableHotkeys: true"
    );
    // 2. Saving does not undo the application of the edit
    assert_eq!(
        app.os.sorted(),
        Vec::<String>::new(),
        "the hotkeys stay off after the save"
    );
    // 3. Unticked: the file says false
    app.edit("DisableHotkeys", json!(false));
    app.wait_for_the_save();
    assert_eq!(
        saved_flag(&personal),
        Some(false),
        "the untick is saved as DisableHotkeys: false"
    );
    assert_eq!(
        app.os.sorted().len(),
        DEFAULT_WORKFLOWS,
        "the five stay registered after the save"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-APP-14] failure path: a value the schema refuses
/// `DisableHotkeys` is a bool: a text is refused by `settings.set` and neither applied nor saved.
/// Scenario: send `"yes"`; the edit fails, the five stay registered, the file never says true.
#[test]
fn a_refused_value_is_neither_applied_nor_saved() {
    let personal = scratch("refused");
    let (mut app, before) = start_with_the_defaults(&personal);
    app.os.forget_calls();
    // 1. The window's command with a value of the wrong type
    let refusal = app.try_edit("DisableHotkeys", json!("yes"));
    assert!(
        matches!(refusal, Err(CommandError::InvalidParams(_))),
        "the wrong type is refused as invalid parameters, got {refusal:?}"
    );
    // 2. Nothing was applied
    assert_eq!(
        app.os.calls(),
        Vec::<String>::new(),
        "a refused edit makes no OS call"
    );
    assert_eq!(app.os.sorted(), before, "the five are still registered");
    assert!(!app.banner(), "no banner");
    // 3. Nothing was saved as true
    app.wait_for_the_save();
    assert_ne!(
        saved_flag(&personal),
        Some(true),
        "the refused value is not in the file"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-APP-14] [F-HK-05] the settings edit and the toggle are one flag
/// Original: `TaskHelpers.ToggleHotkeys()` flips `Settings.DisableHotkeys`, whoever set it last.
/// Scenario: tick in the settings, then use the hotkey window's toggle; it turns them on (not off again) and saves false.
#[test]
fn the_toggle_after_a_settings_edit_flips_the_edited_flag() {
    let personal = scratch("toggle-after-edit");
    let (mut app, before) = start_with_the_defaults(&personal);
    app.edit("DisableHotkeys", json!(true));
    // The precondition: the tick took effect
    assert_eq!(
        app.os.sorted(),
        Vec::<String>::new(),
        "the tick unregistered everything"
    );
    // 1. The toggle sees "disabled" and turns the hotkeys on
    let disabled = app.run("hotkeys.toggle_disabled", Value::Null);
    app.wait_for_the_save();
    assert_eq!(
        disabled,
        json!(false),
        "the toggle after a disabling edit turns the hotkeys on"
    );
    assert_eq!(app.os.sorted(), before, "the five are registered again");
    assert_eq!(
        saved_flag(&personal),
        Some(false),
        "the file says DisableHotkeys: false"
    );
    let _ = std::fs::remove_dir_all(&personal);
}
