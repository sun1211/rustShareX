//! The macOS adapters over the real file system in a throw-away HOME: the LaunchAgent login item and the Chrome and
//! Firefox native messaging manifests.
//!
//! Original: `StartupManager` and `IntegrationHelpers` browser support (flow 18). Ported from:
//! `$TS apps/desktop/src/main/{os-integration,login-item}.ts`, macOS branch.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_feature_integration::macos::{LOGIN_LABEL, LaunchAgentLoginItem, launch_agent_plist, macos_env};
use sx_feature_integration::{
    IntegrationId, IntegrationService, IntegrationState, LoginItem, Os, create_os_adapters,
};
use sx_platform::native::shell::files::NativeFileSystem;

/// A fresh HOME below the target directory.
fn home(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("macos-integration")
        .join(name);
    // Start from nothing so an earlier run cannot satisfy a check
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The login item of a HOME.
fn login(home: &Path, exe: &str) -> LaunchAgentLoginItem {
    LaunchAgentLoginItem::new(Arc::new(NativeFileSystem), &home.to_string_lossy(), exe)
}

/// The agent file of a HOME.
fn agent_file(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{LOGIN_LABEL}.plist"))
}

/// Covers: [F-INT-08] [MAC-24]
#[test]
fn the_plist_starts_the_app_silently_at_login_and_escapes_the_path() {
    // Scenario: a path with markup characters
    let text = launch_agent_plist("/Apps/A&B <x>/sharex");
    assert!(text.contains("<key>Label</key>\n\t<string>com.getsharex.sharex</string>"));
    assert!(text.contains("<string>/Apps/A&amp;B &lt;x&gt;/sharex</string>"));
    assert!(text.contains("<string>-silent</string>"));
    assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
}

/// Covers: [F-INT-08] [MAC-24]
#[test]
fn the_login_item_writes_and_removes_the_launch_agent_in_the_home_folder() {
    // Scenario: off, on, off
    let home = home("login-roundtrip");
    let item = login(&home, "/Applications/ShareX.app/Contents/MacOS/sharex");
    assert_eq!(item.state(), IntegrationState::Disabled);
    item.set(true);
    assert_eq!(item.state(), IntegrationState::Enabled);
    let written = std::fs::read_to_string(agent_file(&home)).unwrap();
    assert_eq!(
        written,
        launch_agent_plist("/Applications/ShareX.app/Contents/MacOS/sharex")
    );
    item.set(false);
    assert!(!agent_file(&home).exists());
    assert_eq!(item.state(), IntegrationState::Disabled);
    // Removing what is not there is fine
    item.set(false);
}

/// Covers: [F-INT-08] [MAC-24]
#[test]
fn a_switched_off_agent_reads_as_disabled_by_user_and_a_stale_one_as_off() {
    // Scenario: the user disabled it in System Settings; the app moved
    let home = home("login-states");
    let item = login(&home, "/new/sharex");
    let file = agent_file(&home);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // A plist that launchd is told to keep disabled
    std::fs::write(
        &file,
        launch_agent_plist("/new/sharex").replace(
            "</dict>\n</plist>",
            "\t<key>Disabled</key>\n\t<true/>\n</dict>\n</plist>",
        ),
    )
    .unwrap();
    assert_eq!(item.state(), IntegrationState::DisabledByUser);
    // An agent that starts another executable is not this app's login item
    std::fs::write(&file, launch_agent_plist("/old/sharex")).unwrap();
    assert_eq!(item.state(), IntegrationState::Disabled);
    // Turning it on rewrites the stale agent
    item.set(true);
    assert_eq!(item.state(), IntegrationState::Enabled);
}

/// Covers: [F-INT-07] [F-INT-08]
#[test]
fn the_service_installs_and_removes_the_browser_manifests_in_the_home_folder() {
    // Scenario: Chrome and Firefox on, off
    let home = home("browsers");
    let fs = Arc::new(NativeFileSystem);
    let env = macos_env(
        &home.to_string_lossy(),
        "/Applications/ShareX.app/Contents/MacOS/sharex",
        "/Applications/ShareX.app/Contents/MacOS/sharex-native-host",
        fs,
    );
    let service = IntegrationService::new(Os::Macos, create_os_adapters(&env));
    let on = |id: IntegrationId| service.list().into_iter().find(|s| s.id == id).unwrap().on;
    assert!(!on(IntegrationId::Chrome));
    service.set(IntegrationId::Chrome, true).unwrap();
    service.set(IntegrationId::Firefox, true).unwrap();
    let chrome =
        home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json");
    let firefox = home.join("Library/Application Support/Mozilla/NativeMessagingHosts/ShareX.json");
    let chrome_json: serde_json::Value = serde_json::from_slice(&std::fs::read(&chrome).unwrap()).unwrap();
    let firefox_json: serde_json::Value = serde_json::from_slice(&std::fs::read(&firefox).unwrap()).unwrap();
    // Both point at the host executable and speak stdio; each browser names its own allow list
    assert_eq!(
        chrome_json["path"],
        "/Applications/ShareX.app/Contents/MacOS/sharex-native-host"
    );
    assert_eq!(chrome_json["type"], "stdio");
    assert!(
        chrome_json["allowed_origins"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert_eq!(
        firefox_json["path"],
        "/Applications/ShareX.app/Contents/MacOS/sharex-native-host"
    );
    assert!(
        firefox_json["allowed_extensions"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert!(on(IntegrationId::Chrome) && on(IntegrationId::Firefox));
    service.set(IntegrationId::Chrome, false).unwrap();
    assert!(!chrome.exists() && firefox.exists());
    assert!(!on(IntegrationId::Chrome));
}

/// Covers: [F-INT-07] [F-INT-08]
#[test]
fn a_stale_manifest_reads_as_off_and_a_read_only_home_is_refused_with_a_message() {
    // Scenario: a manifest of another install; a folder that cannot be written
    let home = home("browsers-stale");
    let fs = Arc::new(NativeFileSystem);
    let env = macos_env(&home.to_string_lossy(), "/a/sharex", "/a/host", fs);
    let service = IntegrationService::new(Os::Macos, create_os_adapters(&env));
    service.set(IntegrationId::Chrome, true).unwrap();
    let chrome =
        home.join("Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json");
    std::fs::write(&chrome, "{\"path\":\"/other/host\"}").unwrap();
    assert!(
        !service
            .list()
            .into_iter()
            .find(|s| s.id == IntegrationId::Chrome)
            .unwrap()
            .on
    );
    // Read-only: skip the check when the process may write anyway (root)
    let locked = self::home("browsers-locked");
    let mut perms = std::fs::metadata(&locked).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o555);
    std::fs::set_permissions(&locked, perms.clone()).unwrap();
    let probe = locked.join("probe");
    // Root can write into a read-only folder, so nothing is refused there
    if std::fs::write(&probe, "x").is_err() {
        let env = macos_env(
            &locked.to_string_lossy(),
            "/a/sharex",
            "/a/host",
            Arc::new(NativeFileSystem),
        );
        let service = IntegrationService::new(Os::Macos, create_os_adapters(&env));
        assert!(service.set(IntegrationId::Chrome, true).is_err());
    }
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&locked, perms).unwrap();
}
