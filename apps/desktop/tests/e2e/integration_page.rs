//! The Integration page of the application settings in the real app (macOS): a browser row's switch, its store button and the page it
//! opens (S-SET-01, F-INT-05, UI-F-9-02, UI-F-9-05). The app runs with its own `HOME`, so the manifest the Chrome switch writes goes
//! to a folder of the test and never to the user's browser folders.
#![cfg(all(feature = "e2e", target_os = "macos"))]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

#[path = "settings_sweep.rs"]
mod settings_sweep;
use settings_sweep::{APPLICATION, goto_page, node, open_window};

static APP: FileSession = OnceLock::new();

/// The folder the app sees as the user's home.
fn home() -> PathBuf {
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/e2e/home-integration");
    // A clean one per run: no manifest of an earlier run is there
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("the home folder of the run");
    home.canonicalize().expect("exists")
}

/// The app launch: its own `HOME`, and the launcher records the pages it is asked to open.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![
            ("HOME".to_owned(), home().to_string_lossy().into_owned()),
            ("SHAREX_E2E_SHELL_STUB".to_owned(), "1".to_owned()),
        ],
        ..SessionOptions::default()
    }
}

/// The settings window's tree.
fn tree(s: &mut Session) -> Result<Value, String> {
    s.client.inspect("settings")
}

/// Clicks a control of the settings window and lets the frame settle.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({ "id": id, "viewport": "settings" }))?;
    s.client.settle(Duration::from_secs(5))
}

/// Whether the control `id` is drawn and reacts.
fn enabled(tree: &Value, id: &str) -> Option<bool> {
    node(tree, id).map(|n| n["enabled"].as_bool().unwrap_or(false))
}

/// Covers: [UI-F-9-02][UI-F-9-05][S-SET-01][F-INT-05] the Chrome store button is off until the Chrome switch is on; the switch writes the
/// browser's manifest and the button then opens the Chrome Web Store page of `$TS`
#[test]
fn the_chrome_store_button_follows_the_switch_and_opens_the_store_page() {
    run_test(&APP, &options(), "integration_page", "chrome", |s| {
        open_window(s, &APPLICATION)?;
        goto_page(s, &APPLICATION, "integration")?;
        // 1. Both store buttons are drawn and off while their integrations are off
        let first = wait_for(Duration::from_secs(15), "the store buttons", || {
            tree(s)
                .ok()
                .filter(|t| node(t, "s-integration-firefox-store").is_some())
        })?;
        assert_eq!(enabled(&first, "s-integration-chrome-store"), Some(false));
        assert_eq!(enabled(&first, "s-integration-firefox-store"), Some(false));
        // 2. The Chrome switch on: the button reacts, the Firefox one stays off
        click(s, "s-integration-chrome-toggle")?;
        let on = wait_for(Duration::from_secs(15), "the Chrome store button on", || {
            tree(s)
                .ok()
                .filter(|t| enabled(t, "s-integration-chrome-store") == Some(true))
        })?;
        assert_eq!(enabled(&on, "s-integration-firefox-store"), Some(false));
        // 3. The manifest of the browser is in the home folder of the run
        let manifest = home_manifest();
        assert!(manifest.exists(), "{} was not written", manifest.display());
        // 4. The button asks the launcher for the store page of the old app
        click(s, "s-integration-chrome-store")?;
        let url = wait_for(
            Duration::from_secs(15),
            "the store page in the launcher log",
            || {
                let log = s.client.call("platform.fake.shell.log", json!({})).ok()?;
                log.as_array()?
                    .iter()
                    .find(|c| c["kind"] == "url")
                    .and_then(|c| c["target"].as_str().map(str::to_owned))
            },
        )?;
        assert_eq!(
            url,
            "https://chrome.google.com/webstore/detail/sharex/nlkoigbdolhchiicbonbihbphgamnaoc"
        );
        Ok(())
    })
    .unwrap();
}

/// Where the Chrome switch writes its manifest below the home of the run.
fn home_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/e2e/home-integration/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.getsharex.sharex.json")
}
