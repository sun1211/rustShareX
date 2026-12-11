//! DisableHotkeys is saved with the application settings and restored at start (BUG-02).
//!
//! Original: `TaskHelpers.ToggleHotkeys` sets `Program.Settings.DisableHotkeys` (an `ApplicationConfig` member that the
//! settings save writes) and `HotkeyManager.RegisterHotkey` registers nothing but the `DisableHotkeys` workflow while it
//! is set, so the next start keeps the hotkeys off. `$TS`: `HotkeyService.toggleDisabled` flips the member and calls
//! `saveSoon("application")`; `settings-hotkeys.test.ts` reads `ApplicationConfig.json` for `DisableHotkeys`.
//!
//! The toggle belongs to the hotkeys feature and the document to the settings feature, and features never call each
//! other, so only a composition sees both. These tests run the real catalog of the desktop app on native files in a
//! temporary personal folder; only the OS hotkey registration is the fake. The unit tests of `features/domain/hotkeys`
//! cannot see the settings document, which is why the tests live here and not there.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::compose::{Composed, compose, current_os, machine_capabilities};
use sharex_desktop::config::parse;
use sharex_desktop::logging::Logger;
use sharex_desktop::startup;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_catalog::capabilities::rows;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::hotkey_status::HotkeyStatus;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::FakeClock;
use sx_kernel::{Dispatcher, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakeGlobalHotkeys, MemorySecureStore};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;

/// The workflows a fresh install has (original `HotkeyManager.GetDefaultHotkeyList`: five), each with a hotkey.
const DEFAULT_WORKFLOWS: usize = 5;

/// A fresh empty personal folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharex-disable-hotkeys-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// The app as one run of it: the real catalog on native files, a runtime on a clock the test moves, the fake OS hotkeys.
struct App {
    composed: Composed,
    clock: FakeClock,
    os: FakeGlobalHotkeys,
}

/// Starts the app on `personal` the way `main` does: compose, then the start-up commands.
fn launch(personal: &Path) -> App {
    let os = FakeGlobalHotkeys::new();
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
    // This machine's capability table, so the jobs feature accepts `DisableHotkeys`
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

    /// Runs a command and returns its output, settled.
    fn run(&mut self, origin: Origin, id: &str, params: Value) -> Value {
        let out = self
            .dispatcher()
            .dispatch(Request::new(id, origin).params(params))
            .unwrap_or_else(|e| panic!("{id} failed: {e:?}"))
            .output;
        self.settle();
        out
    }

    /// Lets the settings' save pause pass (the pause is 500 ms; a save made at once is also done by then).
    fn wait_for_the_save(&mut self) {
        self.clock.advance(Duration::from_secs(1));
        self.settle();
    }

    /// The hotkeys the OS has registered.
    fn registered(&self) -> usize {
        self.os.accelerators().len()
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

/// An app that was started with `DisableHotkeys` saved as true; the flag is put there with the settings' own commands, so
/// these tests do not depend on the toggle saving anything.
fn leave_a_saved_disable_flag(personal: &Path) {
    let mut app = launch(personal);
    app.run(
        Origin::Ui,
        "settings.set",
        json!({ "section": "application", "path": "DisableHotkeys", "value": true }),
    );
    app.run(Origin::Ui, "settings.save", json!({ "kind": "application" }));
    // The precondition of the tests that use this: the file says true
    assert_eq!(
        saved_flag(personal),
        Some(true),
        "the flag could not be put into the file"
    );
}

/// Covers: [F-HK-05] [FS-03-02] [F-SET-01]
/// Bug (BUG-02): the toggle changed the registration but never the settings, so a restart brought the hotkeys back.
/// Scenario: off then on through the hotkey window's command; each state is in the file and survives a restart.
#[test]
fn the_toggle_is_saved_each_time_and_survives_a_restart() {
    let personal = scratch("round-trip");
    let mut app = launch(&personal);
    // 0. A fresh install: the defaults are registered and nothing says disabled
    assert_eq!(
        app.registered(),
        DEFAULT_WORKFLOWS,
        "the defaults are registered at start"
    );
    assert_ne!(saved_flag(&personal), Some(true), "nothing is disabled at start");
    // 1. Off: nothing stays registered, the banner shows, the tray reads "Enable hotkeys", the file says true
    let disabled = app.run(Origin::Ui, "hotkeys.toggle_disabled", Value::Null);
    app.wait_for_the_save();
    assert_eq!(disabled, json!(true), "the first toggle turns the hotkeys off");
    assert_eq!(app.registered(), 0, "hotkeys are off in the OS");
    assert!(app.banner(), "the hotkey window shows the disabled banner");
    assert_eq!(
        saved_flag(&personal),
        Some(true),
        "the toggle is saved as DisableHotkeys: true"
    );
    assert_eq!(app.tray_flag(), Some(true), "the tray menu reads the flag as set");
    // A later save of the settings (any other edit) must keep it: the toggle is part of the settings in memory
    app.run(Origin::Ui, "settings.save", json!({ "kind": "application" }));
    assert_eq!(
        saved_flag(&personal),
        Some(true),
        "a later save keeps DisableHotkeys: true"
    );
    // 2. Restart: still off, banner and tray as before, and the start did not write the flag away
    drop(app);
    let mut app = launch(&personal);
    assert_eq!(app.registered(), 0, "after a restart the hotkeys stay off");
    assert!(app.banner(), "after a restart the banner shows");
    assert_eq!(
        app.tray_flag(),
        Some(true),
        "after a restart the tray reads the flag as set"
    );
    assert_eq!(
        saved_flag(&personal),
        Some(true),
        "the restart keeps DisableHotkeys: true in the file"
    );
    // 3. On again: all defaults are back and the file says false
    let disabled = app.run(Origin::Ui, "hotkeys.toggle_disabled", Value::Null);
    app.wait_for_the_save();
    assert_eq!(disabled, json!(false), "the second toggle turns the hotkeys on");
    assert_eq!(
        app.registered(),
        DEFAULT_WORKFLOWS,
        "the defaults are registered again"
    );
    assert!(!app.banner(), "the banner is gone");
    assert_eq!(
        saved_flag(&personal),
        Some(false),
        "the toggle is saved as DisableHotkeys: false"
    );
    assert_eq!(app.tray_flag(), Some(false), "the tray reads the flag as unset");
    // 4. Restart: on
    drop(app);
    let app = launch(&personal);
    assert_eq!(
        app.registered(),
        DEFAULT_WORKFLOWS,
        "after the second restart the hotkeys are on"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-HK-05] [FS-03-02] [F-SET-01]
/// Bug (BUG-02), the start half: the file says DisableHotkeys true, and the start registered every hotkey anyway.
/// Scenario: only the settings' own commands wrote the flag, so this fails whatever the toggle does with the file.
#[test]
fn a_saved_disable_flag_keeps_the_hotkeys_off_at_start_and_the_toggle_turns_them_on() {
    let personal = scratch("saved-flag");
    leave_a_saved_disable_flag(&personal);
    // 1. A new start reads the file: nothing is registered, the banner shows, the tray reads "Enable hotkeys"
    let mut app = launch(&personal);
    assert_eq!(app.registered(), 0, "the saved flag keeps the hotkeys off");
    assert!(app.banner(), "the hotkey window shows the disabled banner");
    assert_eq!(app.tray_flag(), Some(true), "the tray menu reads the flag as set");
    assert_eq!(
        saved_flag(&personal),
        Some(true),
        "the start keeps DisableHotkeys: true in the file"
    );
    // 2. The first toggle after that start turns them on (not off again), registers the defaults and saves false
    let disabled = app.run(Origin::Ui, "hotkeys.toggle_disabled", Value::Null);
    app.wait_for_the_save();
    assert_eq!(
        disabled,
        json!(false),
        "the toggle after a disabled start turns the hotkeys on"
    );
    assert_eq!(app.registered(), DEFAULT_WORKFLOWS, "the defaults are registered");
    assert_eq!(
        saved_flag(&personal),
        Some(false),
        "the file says DisableHotkeys: false"
    );
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-HK-05] [FS-03-07] [F-SET-01]
/// The `DisableHotkeys` workflow (job) is the same toggle as the window's: it saves too and survives a restart.
#[test]
fn the_disable_hotkeys_job_is_saved_and_survives_a_restart() {
    let personal = scratch("job");
    let mut app = launch(&personal);
    // 1. The job runs as a workflow hotkey, the command line or the tray would run it
    let answer = app.run(Origin::Control, "jobs.run", json!({ "job": "DisableHotkeys" }));
    app.wait_for_the_save();
    assert_eq!(answer["status"], "dispatched", "the job was accepted: {answer}");
    assert_eq!(app.registered(), 0, "hotkeys are off in the OS");
    assert_eq!(
        saved_flag(&personal),
        Some(true),
        "the job's toggle is saved as DisableHotkeys: true"
    );
    // 2. Restart: still off
    drop(app);
    let app = launch(&personal);
    assert_eq!(app.registered(), 0, "after a restart the hotkeys stay off");
    let _ = std::fs::remove_dir_all(&personal);
}

/// Covers: [F-HK-05] [F-SET-01]
/// Boundary: a settings file that has no DisableHotkeys member (an older file, or one the user trimmed) means enabled.
#[test]
fn a_document_without_the_member_starts_with_the_hotkeys_on() {
    let personal = scratch("no-member");
    // A document of the current version with a single unrelated member
    std::fs::write(
        personal.join("ApplicationConfig.json"),
        r#"{ "ApplicationVersion": "17.0.0", "ShowTray": true }"#,
    )
    .expect("seed the document");
    let mut app = launch(&personal);
    assert_eq!(app.registered(), DEFAULT_WORKFLOWS, "the defaults are registered");
    assert!(!app.banner(), "no banner");
    assert_ne!(
        app.tray_flag(),
        Some(true),
        "the tray does not read the flag as set"
    );
    let _ = std::fs::remove_dir_all(&personal);
}
