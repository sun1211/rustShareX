//! The OS integration feature is installed in the desktop app (plan E5, gap G6): the composed app answers
//! `integration.list`, `integration.set` and `integration.register_missing`, and on macOS they reach the OS files.
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `IntegrationHelpers`,
//! `StartupManager`, `FileTypeRegistration`):
//! - `packages/core/src/features/integration/model.ts:17-26` `INTEGRATIONS`: `startup` ("Start ShareX when the computer
//!   starts") has `platforms: ["windows", "macos", "linux"]`; `shellUpload`, `shellEdit` and `sendTo` have
//!   `platforms: ["windows"]`; `fileTypeSxcu` and `fileTypeSxie` have `platforms: ["windows", "linux"]`; `chrome`
//!   ("Enable Chrome extension support") and `firefox` ("Enable Firefox addon support") have all three. So macOS lists
//!   startup, chrome and firefox, in that order, and has no file type integration.
//! - `packages/core/src/features/integration/model.ts:46` `STARTUP_ARGUMENTS = ["-silent"]`, and
//!   `apps/desktop/src/main/login-item.ts:51` `setLoginItemSettings({ openAtLogin: enabled, args: ["-silent"] })`: the
//!   login item starts the app with `-silent`.
//! - `apps/desktop/src/main/os-integration.ts:63-71` the macOS adapters: `startup` is the login item, `chrome` is
//!   `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json`, `firefox` is
//!   `~/Library/Application Support/Mozilla/NativeMessagingHosts/ShareX.json`; no other integration has an adapter.
//! - `apps/desktop/src/main/os-integration.ts:41` the manifest text and `packages/core/src/features/native-messaging/host.ts:45-52`
//!   `nativeHostManifest`: `name`, `description: "ShareX"`, `path` (the host executable), `type: "stdio"`, and
//!   `allowed_origins: ["chrome-extension://<id>/"]` (Chrome) or `allowed_extensions: [<id>]` (Firefox); the ids are
//!   `model.ts:29-30` `nlkoigbdolhchiicbonbihbphgamnaoc` and `firefox@getsharex.com`.
//! - `apps/desktop/src/main/index.ts:745` the app executable is `process.execPath` and the host executable is
//!   `sharex-native-host` in the same folder (not Windows).
//! - `packages/core/src/services/integration-service.ts:33-35` a manifest that is missing or differs from what the app
//!   would write counts as off ("a stale manifest counts as off so it gets rewritten").
//! - `integration-service.ts:107-120` `set`: an integration without an adapter is refused with "This integration is not
//!   available on this system."; an adapter that throws gives `{ ok: false, message: error.message }`; otherwise
//!   `{ ok: true, status: <the live status> }`. `LoginItem.set(enabled): void` (`integration-service.ts:47-50`) has no
//!   failure channel, so a login item the OS did not accept reads back as off.
//! - `integration-service.ts:121-129` `registerMissingFileTypes` only touches `fileTypeSxcu` and `fileTypeSxie`
//!   adapters; macOS has none, so it writes nothing there.
//! - Unit tests: `packages/core/test/services/integration-service.test.ts:85-92` (macOS lists startup, chrome, firefox),
//!   `:94-109` (toggle result, refusals), `apps/desktop/test/os-integration.test.ts:33` (macOS offers exactly
//!   `["chrome", "firefox", "startup"]`), `:73-84` (each browser toggle writes its manifest, reads on, removes it);
//!   E2E `apps/desktop/e2e/integration-cli.test.ts:162-190` (the Integration page writes and removes both manifests under
//!   `$HOME/Library/Application Support`).
//!
//! The only fakes are at the OS boundary: the platform file system (`MemoryFileSystem`, so no real login item and no real
//! browser folder is touched) and the folders (`FakePaths`). The catalog is the real one built by `compose`. The macOS
//! login item is a LaunchAgent file (`LaunchAgentLoginItem`), so its `-silent` argument is read from the fake file system.
//! Home comes from the `HOME` entry of the environment lookup `compose` takes (as the E2E does with `HOME`).

#![cfg(target_os = "macos")]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::compose::{Composed, compose};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::{CommandError, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::fs::FileSystem;

/// The label of the run-at-login row (`model.ts:18`).
const STARTUP_LABEL: &str = "Start ShareX when the computer starts";
/// The label of the Chrome row (`model.ts:24`).
const CHROME_LABEL: &str = "Enable Chrome extension support";
/// The label of the Firefox row (`model.ts:25`).
const FIREFOX_LABEL: &str = "Enable Firefox addon support";
/// The refusal of an integration this OS does not have (`integration-service.ts:110`).
const NOT_AVAILABLE: &str = "This integration is not available on this system.";

/// The app as one run of it: the real catalog over an in-memory platform file system.
struct App {
    composed: Composed,
}

/// Starts the app on `fs`, the way `main` composes it; a second call on the same `fs` is a restart.
fn launch(fs: &MemoryFileSystem) -> App {
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/e5-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    // Home is read through the environment lookup, as the E2E sets `HOME`; the file system is in memory, so nothing real is written
    let home = real_home();
    let compose_env = move |key: &str| (key == "HOME").then(|| home.clone());
    let composed = compose(platform, Path::new("/e5-root/personal"), &compose_env).expect("compose");
    App { composed }
}

/// The home folder of this machine; it only names the folder in the fake file system.
fn real_home() -> String {
    std::env::var("HOME").expect("HOME is set on a Mac")
}

impl App {
    /// Runs a command from the UI and returns its output, or the error the dispatcher gave.
    fn call(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        self.composed
            .dispatcher
            .dispatch(Request::new(id, Origin::Ui).params(params))
            .map(|done| done.output)
    }

    /// `integration.list`, which must exist and succeed.
    fn list(&mut self) -> Value {
        self.call("integration.list", Value::Null)
            .unwrap_or_else(|e| panic!("integration.list failed: {e:?}"))
    }

    /// `integration.set`, as the Integration page sends it.
    fn set(&mut self, id: &str, on: bool) -> Result<Value, CommandError> {
        self.call("integration.set", json!({ "id": id, "on": on }))
    }
}

/// One row of the Integration page: toggleable, because none of these states is policy-locked.
fn row(id: &str, label: &str, state: &str) -> Value {
    json!({ "id": id, "label": label, "state": state, "on": state == "enabled", "toggleable": true })
}

/// The three rows of macOS, in the order of `INTEGRATIONS`, with the given states.
fn mac_rows(startup: &str, chrome: &str, firefox: &str) -> Value {
    json!([
        row("startup", STARTUP_LABEL, startup),
        row("chrome", CHROME_LABEL, chrome),
        row("firefox", FIREFOX_LABEL, firefox),
    ])
}

/// The file the macOS run-at-login item is (a per-user LaunchAgent).
fn agent_file() -> PathBuf {
    Path::new(&real_home())
        .join("Library")
        .join("LaunchAgents")
        .join("com.getsharex.sharex.plist")
}

/// The Chrome host manifest of `os-integration.ts:68`.
fn chrome_file() -> PathBuf {
    Path::new(&real_home())
        .join("Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json")
}

/// The Firefox host manifest of `os-integration.ts:69`.
fn firefox_file() -> PathBuf {
    Path::new(&real_home()).join("Library/Application Support/Mozilla/NativeMessagingHosts/ShareX.json")
}

/// The host executable: `sharex-native-host` next to the app executable (`index.ts:745`).
fn host_exe() -> String {
    std::env::current_exe()
        .expect("the test has an executable path")
        .parent()
        .expect("the executable has a folder")
        .join("sharex-native-host")
        .to_string_lossy()
        .into_owned()
}

/// The Chrome manifest of `host.ts:45-52` with the owner's extension id (`model.ts:29`).
fn chrome_manifest() -> Value {
    json!({
        "name": "com.getsharex.sharex",
        "description": "ShareX",
        "path": host_exe(),
        "type": "stdio",
        "allowed_origins": ["chrome-extension://nlkoigbdolhchiicbonbihbphgamnaoc/"],
    })
}

/// The Firefox manifest of `host.ts:45-52` with the owner's add-on id (`model.ts:30`).
fn firefox_manifest() -> Value {
    json!({
        "name": "ShareX",
        "description": "ShareX",
        "path": host_exe(),
        "type": "stdio",
        "allowed_extensions": ["firefox@getsharex.com"],
    })
}

/// The text of a file in the fake file system; `None` when it is not there.
fn text_of(fs: &MemoryFileSystem, path: &Path) -> Option<String> {
    // A missing file is "not written"; a file that is there is read as text
    fs.read(path)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// A manifest file parsed as JSON; `None` when it is not there.
fn json_of(fs: &MemoryFileSystem, path: &Path) -> Option<Value> {
    text_of(fs, path).map(|text| serde_json::from_str(&text).expect("a manifest is JSON"))
}

/// Every file in the fake file system, so a test can see that something was (not) written anywhere.
fn all_files(fs: &MemoryFileSystem) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
    let mut pending = vec![PathBuf::from("/")];
    // Walk the folders one at a time; a folder that cannot be listed has nothing below it
    while let Some(folder) = pending.pop() {
        // Nothing was ever written below a folder that does not exist
        let Ok(entries) = fs.list(&folder) else {
            continue;
        };
        // A folder is walked later, a file is recorded
        for entry in entries {
            let path = folder.join(&entry.name);
            // A folder goes on the list, anything else is a file
            if entry.is_dir {
                pending.push(path);
            } else {
                files.insert(path);
            }
        }
    }
    files
}

/// The arguments the LaunchAgent starts: the `<string>` items of its `ProgramArguments` array.
fn program_arguments(plist: &str) -> Vec<String> {
    // The text after the key, up to the end of its array
    let after_key = plist
        .split("<key>ProgramArguments</key>")
        .nth(1)
        .expect("the agent has ProgramArguments");
    let array = after_key.split("</array>").next().expect("the array closes");
    // Each `<string>` opens one argument; the text before the first one is the array's opening tag
    array
        .split("<string>")
        .skip(1)
        .map(|piece| {
            piece
                .split("</string>")
                .next()
                .expect("a string closes")
                .to_owned()
        })
        .collect()
}

/// Whether the agent runs when it is loaded, which is at login for a per-user agent.
fn runs_at_load(plist: &str) -> bool {
    // The value that follows the key
    plist
        .split("<key>RunAtLoad</key>")
        .nth(1)
        .is_some_and(|rest| rest.trim_start().starts_with("<true/>"))
}

/// Covers: [F-INT-05] [FS-18-05] [S-SET-01]
/// The composed app has the three integration commands and macOS lists exactly startup, chrome and firefox, all off.
/// Bug (G6): `compose` passed no `IntegrationService`, so every `integration.*` command was `Unknown`.
#[test]
fn the_integration_commands_exist_and_macos_lists_startup_chrome_and_firefox() {
    let fs = MemoryFileSystem::new();
    let mut app = launch(&fs);
    // 1. A fresh machine: the macOS rows in the order of INTEGRATIONS, no file type, no shell verb, no Send To
    assert_eq!(app.list(), mac_rows("disabled", "disabled", "disabled"));
    // 2. The start-up registration of file types and the toggle are known commands too (not `Unknown`)
    let register = app.call("integration.register_missing", Value::Null);
    assert_eq!(
        register,
        Ok(Value::Null),
        "register_missing is installed and succeeds"
    );
    // Turning an integration off that is off is not an error (`rm` of a missing file)
    let off = app.set("startup", false).expect("integration.set is installed");
    assert_eq!(off, row("startup", STARTUP_LABEL, "disabled"));
}

/// Covers: [F-INT-08] [FS-18-11] [FS-18-05]
/// Run at startup reaches the OS login item with `-silent`, reads back as on, survives a restart, and off removes it.
#[test]
fn run_at_startup_sets_the_login_item_with_silent_and_is_kept_across_a_restart() {
    let fs = MemoryFileSystem::new();
    let mut app = launch(&fs);
    // 1. Off at the start: the OS has no login item
    assert_eq!(
        text_of(&fs, &agent_file()),
        None,
        "no login item before the toggle"
    );
    // 2. On: the result is the live status and the OS login item starts this app with -silent when the user logs in
    let on = app.set("startup", true).expect("run at startup on");
    assert_eq!(on, row("startup", STARTUP_LABEL, "enabled"));
    let plist = text_of(&fs, &agent_file()).expect("the login item is written");
    let exe = std::env::current_exe().expect("the test has an executable path");
    assert_eq!(
        program_arguments(&plist),
        vec![exe.to_string_lossy().into_owned(), "-silent".to_owned()],
        "the login item starts the app executable with -silent"
    );
    assert!(runs_at_load(&plist), "the login item runs when the user logs in");
    // The other integrations were not touched
    assert_eq!(app.list(), mac_rows("enabled", "disabled", "disabled"));
    // 3. A restart reads the OS again: still on
    drop(app);
    let mut app = launch(&fs);
    assert_eq!(app.list(), mac_rows("enabled", "disabled", "disabled"));
    // 4. Off: the login item is gone, the live status says off, and a restart keeps it off
    let off = app.set("startup", false).expect("run at startup off");
    assert_eq!(off, row("startup", STARTUP_LABEL, "disabled"));
    assert_eq!(text_of(&fs, &agent_file()), None, "the login item is removed");
    drop(app);
    let mut app = launch(&fs);
    assert_eq!(app.list(), mac_rows("disabled", "disabled", "disabled"));
}

/// Covers: [FS-18-12] [F-INT-03] [F-INT-04]
/// Each browser toggle writes its host manifest where the browser looks, reads on, removes it again; a stale manifest is off.
#[test]
fn the_browser_toggles_write_and_remove_the_native_messaging_manifests() {
    let fs = MemoryFileSystem::new();
    let mut app = launch(&fs);
    // 1. Chrome on: its manifest names the host and the owner's extension; Firefox stays off and unwritten
    let chrome = app.set("chrome", true).expect("chrome on");
    assert_eq!(chrome, row("chrome", CHROME_LABEL, "enabled"));
    assert_eq!(json_of(&fs, &chrome_file()), Some(chrome_manifest()));
    assert_eq!(json_of(&fs, &firefox_file()), None, "firefox is still off");
    // 2. Firefox on: its own manifest with the add-on id
    let firefox = app.set("firefox", true).expect("firefox on");
    assert_eq!(firefox, row("firefox", FIREFOX_LABEL, "enabled"));
    assert_eq!(json_of(&fs, &firefox_file()), Some(firefox_manifest()));
    assert_eq!(app.list(), mac_rows("disabled", "enabled", "enabled"));
    // 3. A restart reads the files again: both still on
    drop(app);
    let mut app = launch(&fs);
    assert_eq!(app.list(), mac_rows("disabled", "enabled", "enabled"));
    // 4. A manifest of another install (a stale host path) counts as off, and switching on rewrites it
    fs.seed(&chrome_file(), br#"{"path":"/other/host"}"#);
    assert_eq!(app.list(), mac_rows("disabled", "disabled", "enabled"));
    app.set("chrome", true).expect("chrome on again");
    assert_eq!(json_of(&fs, &chrome_file()), Some(chrome_manifest()));
    // 5. Chrome off removes only its manifest; Firefox keeps its own
    let chrome = app.set("chrome", false).expect("chrome off");
    assert_eq!(chrome, row("chrome", CHROME_LABEL, "disabled"));
    assert_eq!(
        json_of(&fs, &chrome_file()),
        None,
        "the chrome manifest is removed"
    );
    assert_eq!(json_of(&fs, &firefox_file()), Some(firefox_manifest()));
    // 6. Firefox off, and switching off again is not an error
    let firefox = app.set("firefox", false).expect("firefox off");
    assert_eq!(firefox, row("firefox", FIREFOX_LABEL, "disabled"));
    assert_eq!(
        json_of(&fs, &firefox_file()),
        None,
        "the firefox manifest is removed"
    );
    assert!(app.set("firefox", false).is_ok(), "off twice is not an error");
}

/// Covers: [FS-18-05] [FS-18-10] [F-INT-09]
/// macOS has no file type, shell verb or Send To integration: they are refused, and start-up registration writes nothing.
#[test]
fn the_integrations_macos_does_not_have_are_refused_and_start_up_writes_no_file_types() {
    let fs = MemoryFileSystem::new();
    let mut app = launch(&fs);
    let before = all_files(&fs);
    // 1. Each integration of Windows or Linux only is refused with the spec's message, on and off alike
    for id in [
        "shellUpload",
        "shellEdit",
        "sendTo",
        "fileTypeSxcu",
        "fileTypeSxie",
    ] {
        // Both directions are refused the same way
        for on in [true, false] {
            let refused = app.set(id, on);
            // Only the refusal with the spec's text is right
            match refused {
                Err(CommandError::Failed { detail, .. }) => {
                    assert_eq!(detail, NOT_AVAILABLE, "{id} on={on}");
                }
                other => panic!("{id} on={on} must be refused, got {other:?}"),
            }
        }
    }
    // 2. Start-up registration of the .sxcu and .sxie types has no adapter on macOS: it succeeds and writes nothing
    assert_eq!(
        app.call("integration.register_missing", Value::Null),
        Ok(Value::Null)
    );
    // Nothing was written anywhere: the OS has no new file
    assert_eq!(all_files(&fs), before, "no file type or shell entry was written");
    // 3. The list still shows only the three rows of macOS
    assert_eq!(app.list(), mac_rows("disabled", "disabled", "disabled"));
}

/// Covers: [FS-18-11] [FS-18-05]
/// The OS refusing a write is reported with its message and leaves the integration off; the login item has no error channel.
#[test]
fn an_os_failure_is_reported_with_its_message_and_leaves_the_integration_off() {
    let fs = MemoryFileSystem::new();
    let mut app = launch(&fs);
    // 1. The folder cannot be written: Chrome on is refused with the OS message and nothing is left behind
    fs.set_failing(true);
    let refused = app.set("chrome", true);
    // Only a failed command that carries the OS message is right
    match refused {
        Err(CommandError::Failed { detail, .. }) => {
            assert!(
                detail.contains("disk full"),
                "the message of the OS is reported: {detail}"
            );
        }
        other => panic!("chrome on must fail, got {other:?}"),
    }
    assert_eq!(json_of(&fs, &chrome_file()), None, "no manifest was written");
    // 2. The login item reports no failure (`LoginItem.set` returns void): the answer is the live status, which is off
    let startup = app
        .set("startup", true)
        .expect("the login item has no failure channel");
    assert_eq!(startup, row("startup", STARTUP_LABEL, "disabled"));
    assert_eq!(text_of(&fs, &agent_file()), None, "no login item was written");
    // 3. The list agrees: everything is still off
    assert_eq!(app.list(), mac_rows("disabled", "disabled", "disabled"));
    // 4. Once the OS accepts writes again, the same toggles work (no state was left half done)
    fs.set_failing(false);
    assert_eq!(
        app.set("chrome", true).expect("chrome on after the failure"),
        row("chrome", CHROME_LABEL, "enabled")
    );
    assert_eq!(json_of(&fs, &chrome_file()), Some(chrome_manifest()));
    assert_eq!(
        app.set("startup", true).expect("startup on after the failure"),
        row("startup", STARTUP_LABEL, "enabled")
    );
}
