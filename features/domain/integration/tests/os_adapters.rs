//! The per-OS adapters of the integration feature (card R9-09, flow 18).
//!
//! Original: `IntegrationHelpers`, `StartupManager`, `FileTypeRegistration`. Ported from:
//! `$TS apps/desktop/test/os-integration.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use support::{setup, text};
use sx_feature_integration::{Adapter, IntegrationId as Id, IntegrationState as State, Os, combine};
use sx_platform::fake::MemoryFileSystem;

/// The ids an OS offers, sorted by their wire names.
fn ids(os: Os) -> Vec<String> {
    let mut v: Vec<String> = setup(os, true)
        .adapters
        .keys()
        .map(|k| format!("{k:?}"))
        .collect();
    v.sort();
    v
}

/// Whether a path exists in the memory files.
fn exists(fs: &MemoryFileSystem, path: &str) -> bool {
    fs.exists(std::path::Path::new(path))
}

/// Covers: [F-INT-05][F-INT-06][F-INT-07][F-INT-08][F-INT-09][FS-18-05]
#[test]
fn each_os_offers_its_own_set_of_integrations() {
    // Scenario: ids per OS.
    assert_eq!(
        ids(Os::Windows),
        [
            "Chrome",
            "FileTypeSxcu",
            "FileTypeSxie",
            "Firefox",
            "SendTo",
            "ShellEdit",
            "ShellUpload",
            "Startup"
        ]
    );
    assert_eq!(ids(Os::Macos), ["Chrome", "Firefox", "Startup"]);
    assert_eq!(
        ids(Os::Linux),
        ["Chrome", "FileTypeSxcu", "FileTypeSxie", "Firefox", "Startup"]
    );
}

/// Covers: [F-INT-06][FS-18-12]
#[test]
fn windows_shell_entries_round_trip_through_the_registry_and_chrome_writes_manifest_and_key() {
    // Scenario: shell upload and Chrome on and off.
    let t = setup(Os::Windows, true);
    let upload = &t.adapters[&Id::ShellUpload];
    assert_eq!(upload.check().unwrap(), State::Disabled);
    upload.create().unwrap();
    assert!(
        t.reg
            .keys
            .lock()
            .unwrap()
            .contains("HKCU\\Software\\Classes\\*\\shell\\ShareX\\command")
    );
    assert_eq!(upload.check().unwrap(), State::Enabled);
    // Chrome: manifest file plus registry key, both read back.
    let chrome = &t.adapters[&Id::Chrome];
    chrome.create().unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&text(
        &t.fs,
        "C:\\Data\\NativeMessaging\\host-manifest-chrome.json",
    ))
    .unwrap();
    assert_eq!(manifest["name"], "com.getsharex.sharex");
    assert_eq!(manifest["path"], "C:\\ShareX\\host.exe");
    assert_eq!(
        manifest["allowed_origins"],
        serde_json::json!(["chrome-extension://nlkoigbdolhchiicbonbihbphgamnaoc/"])
    );
    assert_eq!(chrome.check().unwrap(), State::Enabled);
    // Off removes the manifest and the key.
    chrome.remove().unwrap();
    assert!(!exists(
        &t.fs,
        "C:\\Data\\NativeMessaging\\host-manifest-chrome.json"
    ));
    assert_eq!(chrome.check().unwrap(), State::Disabled);
    upload.remove().unwrap();
    assert_eq!(upload.check().unwrap(), State::Disabled);
}

/// Covers: [F-INT-06]
#[test]
fn windows_edit_with_sharex_writes_the_image_editor_verb() {
    let t = setup(Os::Windows, true);
    t.adapters[&Id::ShellEdit].create().unwrap();
    let calls = t.reg.calls.lock().unwrap().join("\n");
    // The command line opens the image editor with the clicked file.
    assert!(calls.contains("-ImageEditor \"%1\""), "{calls}");
}

/// Covers: [F-INT-07]
#[test]
fn windows_send_to_is_a_shortcut_removed_by_deleting_it_and_a_refusal_is_reported() {
    // Scenario: ok and refused.
    let t = setup(Os::Windows, true);
    let send_to = &t.adapters[&Id::SendTo];
    send_to.create().unwrap();
    assert_eq!(send_to.check().unwrap(), State::Enabled);
    send_to.remove().unwrap();
    assert_eq!(send_to.check().unwrap(), State::Disabled);
    // Refusal: the message names the shortcut.
    let refused = setup(Os::Windows, false);
    let err = refused.adapters[&Id::SendTo].create().unwrap_err();
    assert!(err.contains("SendTo shortcut"), "{err}");
}

/// Covers: [FS-18-12]
#[test]
fn macos_and_linux_write_the_native_messaging_manifests_where_the_browsers_look() {
    // Scenario: mac Chrome, Linux Firefox.
    let mac = setup(Os::Macos, true);
    mac.adapters[&Id::Chrome].create().unwrap();
    assert!(exists(
        &mac.fs,
        "/home/u/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json"
    ));
    let linux = setup(Os::Linux, true);
    linux.adapters[&Id::Firefox].create().unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&text(
        &linux.fs,
        "/home/u/.mozilla/native-messaging-hosts/ShareX.json",
    ))
    .unwrap();
    assert_eq!(manifest["name"], "ShareX");
    assert_eq!(
        manifest["allowed_extensions"],
        serde_json::json!(["firefox@getsharex.com"])
    );
}

/// Covers: [FS-18-12][F-INT-03][F-INT-04]
#[test]
fn macos_each_browser_toggle_writes_its_manifest_reports_on_and_removes_it_again() {
    // Scenario: Chrome and Firefox on, then off.
    let mac = setup(Os::Macos, true);
    let paths = [
        (
            Id::Chrome,
            "/home/u/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json",
        ),
        (
            Id::Firefox,
            "/home/u/Library/Application Support/Mozilla/NativeMessagingHosts/ShareX.json",
        ),
    ];
    // Both browsers behave the same.
    for (id, path) in paths {
        let a = &mac.adapters[&id];
        a.create().unwrap();
        assert_eq!(
            (a.check().unwrap(), exists(&mac.fs, path)),
            (State::Enabled, true)
        );
        a.remove().unwrap();
        assert_eq!(
            (a.check().unwrap(), exists(&mac.fs, path)),
            (State::Disabled, false)
        );
    }
}

/// Covers: [F-INT-08][F-INT-09]
#[test]
fn linux_run_at_login_is_an_autostart_entry_and_file_types_write_handler_and_mime_definition() {
    // Scenario: startup and sxcu.
    let t = setup(Os::Linux, true);
    t.adapters[&Id::Startup].create().unwrap();
    assert!(
        text(&t.fs, "/home/u/.config/autostart/sharex.desktop").contains("Exec=/opt/sharex/sharex -silent")
    );
    t.adapters[&Id::FileTypeSxcu].create().unwrap();
    assert!(
        text(&t.fs, "/home/u/.local/share/applications/sharex-sxcu.desktop").contains("-CustomUploader %f")
    );
    assert!(exists(
        &t.fs,
        "/home/u/.local/share/mime/packages/sharex-sxcu.xml"
    ));
}

/// Covers: [F-INT-08]
#[test]
fn macos_run_at_login_goes_through_the_login_item() {
    // Scenario: toggle through the adapter.
    let t = setup(Os::Macos, true);
    let startup = &t.adapters[&Id::Startup];
    assert_eq!(startup.check().unwrap(), State::Disabled);
    startup.create().unwrap();
    assert_eq!(startup.check().unwrap(), State::Enabled);
}

/// A fixed adapter for `combine`.
struct Fixed(State);

impl Adapter for Fixed {
    fn check(&self) -> Result<State, String> {
        Ok(self.0)
    }
    fn create(&self) -> Result<(), String> {
        Ok(())
    }
    fn remove(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Covers: [F-INT-06]
#[test]
fn combined_integrations_are_on_only_when_every_part_is_on() {
    // Scenario: one part off.
    let both = combine(vec![
        Box::new(Fixed(State::Enabled)),
        Box::new(Fixed(State::Enabled)),
    ]);
    assert_eq!(both.check().unwrap(), State::Enabled);
    let one_off = combine(vec![
        Box::new(Fixed(State::Enabled)),
        Box::new(Fixed(State::Disabled)),
    ]);
    assert_eq!(one_off.check().unwrap(), State::Disabled);
}
