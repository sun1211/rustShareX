//! `$TS` `cov-d-pin-options` e2e case (R6-07 / B-28): the options window's placement, colours and minimized size. The
//! options open from a pin's toolbar (the Rust window has no entry without a pin).
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use sx_e2e_client::editor::{check, click, fill, node, put_clipboard_image, run};
use sx_e2e_client::harness::trigger_job;
use sx_e2e_client::pin::{centre, hover, key_in, wait_drawn, wait_new_pin, wait_probe};
use sx_e2e_client::session::Session;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// The window of the options.
const VP: &str = "pin-options";

/// The value a field of the options window shows.
fn value(s: &mut Session, id: &str) -> String {
    node(&mut s.client, VP, id)
        .and_then(|n| n["value"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Opens the options from the toolbar of the pin; the first call pins a picture.
fn open_options(s: &mut Session, first: bool) -> Result<(), String> {
    // Only the first call needs a pin
    if first {
        put_clipboard_image(s, 200, 100)?;
        trigger_job(&mut s.client, "pin.from_clipboard", json!({}))?;
        wait_new_pin(&mut s.client, 0)?;
    }
    hover(&mut s.client, centre(224, 124))?;
    wait_drawn(&mut s.client, "pin", "pin-options")?;
    click(&mut s.client, "pin", "pin-options")?;
    wait_drawn(&mut s.client, VP, "pin-opt-placement")
}

/// Types `text` into the field `id` and commits it with Enter.
fn set(s: &mut Session, id: &str, text: &str) -> Result<(), String> {
    fill(&mut s.client, VP, id, text)?;
    key_in(&mut s.client, VP, "Enter", &[])?;
    std::thread::sleep(std::time::Duration::from_millis(300));
    Ok(())
}

/// Types `hex` into the colour field `id` (`$TS` `ColorInput` is filled directly): its button opens the hex box, and a press
/// on the window's corner closes the panel again.
fn set_colour(s: &mut Session, id: &str, hex: &str) -> Result<(), String> {
    click(&mut s.client, VP, id)?;
    // The hex box of the panel carries the field's id with `-hex`
    let box_id = format!("{id}-hex");
    wait_drawn(&mut s.client, VP, &box_id)?;
    fill(&mut s.client, VP, &box_id, hex)?;
    s.client
        .call("ui.click", json!({ "x": 4.0, "y": 4.0, "viewport": VP }))?;
    wait_until(s, "colour panel closed", |s| {
        node(&mut s.client, VP, &box_id).is_none()
    })
}

/// Covers: [F-PIN-05][S-PIN-03] shows the defaults, saves edited values and loads them again; Cancel keeps the saved ones
#[test]
fn shows_the_defaults_saves_edited_values_and_loads_them_again_cancel_keeps_the_saved_ones() {
    run(APP, |s| {
        // 1. Defaults of PinToScreenOptions
        open_options(s, true)?;
        let placement = value(s, "pin-opt-placement");
        check(placement == "Bottom Right", || format!("placement {placement:?}"))?;
        // Both minimized sizes default to 100
        for (id, want) in [
            ("pin-opt-minimize-width", "100"),
            ("pin-opt-minimize-height", "100"),
        ] {
            let got = value(s, id);
            check(got == want, || format!("{id} is {got:?}"))?;
        }
        // A colour shows as a hex text
        let background = value(s, "pin-opt-background");
        check(background.starts_with('#') && background.len() >= 7, || {
            format!("background {background:?}")
        })?;
        // 2. The placement lists the nine alignments
        click(&mut s.client, VP, "pin-opt-placement")?;
        wait_drawn(&mut s.client, VP, "pin-opt-placement-opt-8")?;
        // The first click after a layout change can be swallowed: choose until the value changes
        wait_until(s, "Top Left chosen", |s| {
            let _ = click(&mut s.client, VP, "pin-opt-placement-opt-0");
            std::thread::sleep(std::time::Duration::from_millis(300));
            value(s, "pin-opt-placement") == "Top Left"
        })?;
        // 3. The border colour is disabled while the border is off and enabled after switching it on
        let enabled =
            |s: &mut Session| node(&mut s.client, VP, "pin-opt-border-color").map(|n| n["enabled"] == true);
        // Start from an unchecked border so the case can toggle it on
        if node(&mut s.client, VP, "pin-opt-border").is_some_and(|n| n["toggled"] == "True") {
            click(&mut s.client, VP, "pin-opt-border")?;
        }
        wait_until(s, "border colour disabled", |s| enabled(s) == Some(false))?;
        click(&mut s.client, VP, "pin-opt-border")?;
        wait_until(s, "border colour enabled", |s| enabled(s) == Some(true))?;
        // 4. Edit the colours and the minimized size, then save
        set_colour(s, "pin-opt-border-color", "#ff0000")?;
        set_colour(s, "pin-opt-background", "#00ff00")?;
        set(s, "pin-opt-minimize-width", "150")?;
        set(s, "pin-opt-minimize-height", "80")?;
        click(&mut s.client, VP, "pin-opt-save")?;
        wait_probe(&mut s.client, "options closed", |p| p["optionsOpen"] == false)?;
        // 5. A new window loads what was saved
        open_options(s, false)?;
        // Every saved value comes back in the new window
        for (id, want) in [
            ("pin-opt-placement", "Top Left"),
            ("pin-opt-border-color", "#ff0000"),
            ("pin-opt-background", "#00ff00"),
            ("pin-opt-minimize-width", "150"),
            ("pin-opt-minimize-height", "80"),
        ] {
            let got = value(s, id);
            check(got.eq_ignore_ascii_case(want), || {
                format!("{id} is {got:?}, wanted {want:?}")
            })?;
        }
        // 6. Cancel discards a change
        set(s, "pin-opt-minimize-width", "300")?;
        click(&mut s.client, VP, "pin-opt-cancel")?;
        wait_probe(&mut s.client, "options closed again", |p| {
            p["optionsOpen"] == false
        })?;
        open_options(s, false)?;
        let kept = value(s, "pin-opt-minimize-width");
        check(kept == "150", || format!("minimize width {kept:?}"))
    });
}

/// Polls `done` for a few seconds.
fn wait_until(s: &mut Session, what: &str, done: impl Fn(&mut Session) -> bool) -> Result<(), String> {
    sx_e2e_client::harness::wait_for(std::time::Duration::from_secs(10), what, || done(s).then_some(()))
}
