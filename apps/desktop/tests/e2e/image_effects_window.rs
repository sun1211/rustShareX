//! Port of `$TS` `image-effects-window` e2e (S-FX-01, S-FX-02, F-FX-03): the ImageEffects window opens from its job, lists
//! the presets and effects, and opens the `.sxie` packager.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::harness::wait_for;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Waits until the window draws `marker` and returns its tree.
fn drawn(s: &mut Session, marker: &str) -> Result<Value, String> {
    wait_for(Duration::from_secs(15), "the image effects window", || {
        s.client
            .inspect("image-effects")
            .ok()
            .filter(|tree| test_ids_in(tree).iter().any(|i| i == marker))
    })
}

/// Opens the window the way the `ImageEffects` job does.
fn open(s: &mut Session) -> Result<(), String> {
    s.client
        .call("engine.execute", json!({"id": "effects.open", "params": {}}))?;
    drawn(s, "s-fx-01").map(|_| ())
}

/// Clicks a widget of the window and waits for the frame to settle.
fn click(s: &mut Session, id: &str) -> Result<(), String> {
    s.client
        .call("ui.clickId", json!({"id": id, "viewport": "image-effects"}))?;
    s.client.settle(Duration::from_secs(5))
}

/// Covers: [S-FX-01] the window opens from the effects command with the preset and effect tools and the footer
#[test]
fn the_window_opens_with_the_preset_and_effect_tools() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        open(&mut s)?;
        let tree = drawn(&mut s, "s-fx-preset-add")?;
        let ids = test_ids_in(&tree);
        // Each id must be present in the window tree
        for id in [
            "s-fx-preset-add",
            "s-fx-effect-add",
            "s-fx-page",
            "s-fx-package",
            "s-fx-close",
        ] {
            assert!(ids.iter().any(|i| i == id), "{id} in {ids:?}");
        }
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-FX-01][F-FX-03] adding a preset lists it and selects it
#[test]
fn adding_a_preset_lists_it() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        open(&mut s)?;
        // The new preset is appended to the default list, so the list offers a second row
        click(&mut s, "s-fx-preset-add")?;
        click(&mut s, "s-fx-preset-select")?;
        drawn(&mut s, "s-fx-preset-select-opt-1").map(|_| ())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [S-FX-02] the package button opens the packager dialog and its close button closes it
#[test]
fn the_package_button_opens_the_packager() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        open(&mut s)?;
        // Package opens the dialog, Close removes it again
        click(&mut s, "s-fx-package")?;
        drawn(&mut s, "s-fx-02")?;
        click(&mut s, "s-fx-pack-close")?;
        wait_for(Duration::from_secs(10), "the packager closed", || {
            s.client
                .inspect("image-effects")
                .ok()
                .filter(|tree| !test_ids_in(tree).iter().any(|i| i == "s-fx-02"))
        })
        .map(|_| ())
    })();
    s.close();
    outcome.unwrap();
}
