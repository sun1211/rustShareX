//! Port of `$TS` `apps/desktop/e2e/cov-d-start-screen.test.ts` (S-SHELL-05, F-APP-09): the hero note, the theme and accent
//! pickers and the run-at-startup switch of the start screen.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, wait_for};
use sx_e2e_client::screens::{test_ids_in, texts_in};
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file: the start screen is opened by the environment switch.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![
            ("SHAREX_E2E_START_SCREEN".to_owned(), "1".to_owned()),
            ("SHAREX_E2E_FAKE_INTEGRATION".to_owned(), "1".to_owned()),
        ],
        ..SessionOptions::default()
    }
}

/// Waits until the start screen draws `marker` and returns its tree.
fn drawn(s: &mut Session, marker: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), "the start screen", || {
        s.client
            .inspect("start-screen")
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == marker))
    })
}

/// Covers: [S-SHELL-05][F-APP-09] the hero note names the platform
#[test]
fn the_hero_note_names_the_platform() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = drawn(&mut s, "s-start-hero-note").map(|tree| {
        // Original: "Open source • Built for <OS>"
        let note = texts_in(&tree)
            .into_iter()
            .find(|t| t.starts_with("Open source"))
            .unwrap_or_default();
        assert!(
            ["Windows", "macOS", "Linux"]
                .iter()
                .any(|os| note.ends_with(&format!("Built for {os}"))),
            "{note}"
        );
    });
    s.close();
    outcome.unwrap();
}

/// Covers: [S-SHELL-05][F-APP-09] theme and accent pickers save the choice; the follow-system switches lock them
#[test]
fn theme_and_accent_pickers_save_the_choice_the_follow_system_switches_lock_them() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        drawn(&mut s, "s-start-theme-light")?;
        // The window opens at 1000 x 720 (`ViewportKind::StartScreen`, the old picture `s-shell-05`): every row is in view, and the
        // window is not made narrower than its 840 px minimum
        let click = |s: &mut Session, id: &str| -> Result<(), String> {
            s.client
                .call("ui.clickId", json!({ "id": id, "viewport": "start-screen" }))?;
            s.client.settle(Duration::from_secs(5))
        };
        // Waits until ThemeOptions.<key> of the saved file equals `expected`
        let saved = |s: &mut Session, key: &str, expected: Value| -> Result<(), String> {
            let folder = s.personal_folder.clone();
            wait_for(
                Duration::from_secs(15),
                &format!("ThemeOptions.{key} saved"),
                || {
                    read_application_config(&folder)
                        .ok()
                        .flatten()
                        .filter(|json| json["ThemeOptions"][key] == expected)
                        .map(|_| ())
                },
            )
        };
        // Whether a widget of the screen is enabled
        let enabled = |s: &mut Session, id: &str| -> Result<bool, String> {
            let tree = s.client.inspect("start-screen")?;
            tree["nodes"]
                .as_array()
                .and_then(|nodes| nodes.iter().find(|n| n["id"].as_str() == Some(id)))
                .and_then(|n| n["enabled"].as_bool())
                .ok_or_else(|| format!("no node {id}"))
        };
        // 1. Picking Light is saved
        click(&mut s, "s-start-theme-light")?;
        saved(&mut s, "Theme", json!("Light"))?;
        // 2. A preset accent swatch is saved
        click(&mut s, "s-start-accent-10B981")?;
        saved(&mut s, "AccentColorHex", json!("#10B981"))?;
        // 3. Follow system theme locks the theme choice
        click(&mut s, "s-start-follow-theme")?;
        saved(&mut s, "UseSystemTheme", json!(true))?;
        assert!(!enabled(&mut s, "s-start-theme-dark")?);
        // 4. Follow system accent locks the swatches
        click(&mut s, "s-start-follow-accent")?;
        saved(&mut s, "UseSystemAccentColor", json!(true))?;
        assert!(!enabled(&mut s, "s-start-accent-EF4444")?);
        // 5. Switching them off again unlocks both
        click(&mut s, "s-start-follow-theme")?;
        saved(&mut s, "UseSystemTheme", json!(false))?;
        click(&mut s, "s-start-follow-accent")?;
        saved(&mut s, "UseSystemAccentColor", json!(false))?;
        assert!(enabled(&mut s, "s-start-theme-dark")?);
        assert!(enabled(&mut s, "s-start-accent-EF4444")?);
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [UI-S-03-01][S-SHELL-05][F-APP-09] the startup switch of the rebuilt screen flips on a click and flips back, against the
/// in-memory integration (`SHAREX_E2E_FAKE_INTEGRATION`): it starts off, is enabled, and the OS answer is read back every frame
#[test]
fn the_startup_switch_flips_on_a_click_and_flips_back() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        drawn(&mut s, "s-start-startup")?;
        // The switch's state and whether it takes clicks
        let state = |s: &mut Session| -> Result<(Value, bool), String> {
            let tree = s.client.inspect("start-screen")?;
            tree["nodes"]
                .as_array()
                .and_then(|nodes| nodes.iter().find(|n| n["id"].as_str() == Some("s-start-startup")))
                .map(|n| (n["toggled"].clone(), n["enabled"].as_bool().unwrap_or(false)))
                .ok_or_else(|| "no startup switch".to_owned())
        };
        // 1. Off at the start, and enabled: the fake integration answers "off", not "unknown"
        assert_eq!(state(&mut s)?, (json!("False"), true));
        // 2. A click turns it on
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-start-startup", "viewport": "start-screen" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        assert_eq!(state(&mut s)?, (json!("True"), true));
        // 3. A second click turns it off again
        s.client.call(
            "ui.clickId",
            json!({ "id": "s-start-startup", "viewport": "start-screen" }),
        )?;
        s.client.settle(Duration::from_secs(5))?;
        assert_eq!(state(&mut s)?, (json!("False"), true));
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}
