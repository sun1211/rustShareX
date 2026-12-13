//! `$TS` `image-viewer` e2e cases (R6-07 / B-28) driven through `viewer.probe` (sessions, zoom, window rectangle) and the
//! `viewer` viewport.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::editor::{answer_dialog, check, click, run, text_of, write_png};
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::session::Session;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// The viewer state (`viewer.probe`).
fn probe(s: &mut Session) -> Result<Value, String> {
    s.client.call("viewer.probe", json!({}))
}

/// Waits until the probe satisfies `ready`; the timeout names the last state.
fn wait_probe(s: &mut Session, what: &str, ready: impl Fn(&Value) -> bool) -> Result<Value, String> {
    let mut last = Value::Null;
    let waited = wait_for(Duration::from_secs(15), what, || {
        // A failed probe is retried, a ready one ends the wait
        let state = probe(s).ok();
        last = state.clone().unwrap_or(Value::Null);
        state.filter(|p| ready(p))
    });
    waited.map_err(|e| format!("{e}; last viewer state: {last}"))
}

/// Waits until the status line reads `text` (or starts with it).
fn wait_status(s: &mut Session, text: &str) -> Result<(), String> {
    // The last status seen goes into the failure message
    let mut seen = String::new();
    let waited = wait_for(Duration::from_secs(15), text, || {
        seen = text_of(&mut s.client, "viewer", "viewer-status");
        seen.starts_with(text).then_some(())
    });
    waited.map_err(|e| format!("{e}; status was {seen:?}"))
}

/// Writes the three pictures of the scenario and a text file; returns the folder.
fn pictures(s: &mut Session) -> Result<std::path::PathBuf, String> {
    let folder = s.personal_folder.join("pictures");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // Each picture is solid grey at its own size
    for (name, w, h) in [("a.png", 40, 20), ("b.png", 60, 30), ("c.png", 80, 40)] {
        write_png(&folder.join(name), w, h, [0x90, 0x90, 0x90, 0xff])?;
    }
    std::fs::write(folder.join("notes.txt"), "not a picture").map_err(|e| e.to_string())?;
    Ok(folder)
}

/// Opens the viewer on `file` and waits until it is open, drawn and still open once the UI is idle.
fn open(s: &mut Session, file: &std::path::Path) -> Result<(), String> {
    // 1. Bring the app to the front first: the OS passes the activation to another app when the previous test's app
    // exits, and a viewer that opens before that is focused first and loses the focus again, which closes it.
    // The request is asked for, never waited out with a fixed sleep
    s.client.call("ui.focus", json!({}))?;
    s.client.settle(Duration::from_secs(5))?;
    // 2. The viewer opens on the file
    trigger_job(
        &mut s.client,
        "viewer.open",
        json!({ "file": file.to_string_lossy() }),
    )?;
    wait_probe(s, "the viewer opens", |p| {
        p["open"] == true && !p["window"].is_null()
    })?;
    // 3. The viewer window takes the focus too, then it must stay open: the UI is idle and the session is still there
    s.client.call("ui.focus", json!({ "viewport": "viewer" }))?;
    wait_for(
        Duration::from_secs(15),
        "the viewer drawn, idle and still open",
        || {
            // The tree of the viewer window says whether its passes have gone quiet
            let tree = s.client.inspect("viewer").ok()?;
            // A viewer that closed on a lost focus has no session any more
            (tree["settled"] == true && probe(s).ok()?["open"] == true).then_some(())
        },
    )
}

/// The centre of the viewer window.
fn middle(state: &Value) -> (f64, f64) {
    let w = &state["window"];
    (
        w[2].as_f64().unwrap_or(400.0) / 2.0,
        w[3].as_f64().unwrap_or(300.0) / 2.0,
    )
}

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] opens over the screen with the folder's pictures at the given file; arrows, wheel and the chevrons navigate without wrapping
#[test]
fn opens_over_the_screen_with_the_folder_s_pictures_at_the_given_file_arrows_wheel_and_the_chevrons_navigate_without_wrapping()
 {
    run(APP, |s| {
        let folder = pictures(s)?;
        open(s, &folder.join("b.png"))?;
        wait_status(s, "2 / 3  |  b.png  |  60 × 30")?;
        // 1. The window covers the monitor it opened on
        let state = wait_probe(s, "the window covers the monitor", |p| {
            p["window"][2] == p["monitor"][0] && p["window"][3] == p["monitor"][1]
        })?;
        let (x, y) = middle(&state);
        // 2. Arrow keys: right → c, right at the end stays, left twice → a
        s.client
            .call("ui.key", json!({ "key": "ArrowRight", "viewport": "viewer" }))?;
        wait_status(s, "3 / 3  |  c.png")?;
        s.client
            .call("ui.key", json!({ "key": "ArrowRight", "viewport": "viewer" }))?;
        s.client
            .call("ui.key", json!({ "key": "ArrowLeft", "viewport": "viewer" }))?;
        s.client
            .call("ui.key", json!({ "key": "ArrowLeft", "viewport": "viewer" }))?;
        wait_status(s, "1 / 3  |  a.png  |  40 × 20")?;
        // 3. Only the next chevron at the start; the chevron and the wheel step on
        let ids = sx_e2e_client::editor::nodes_with(&mut s.client, "viewer", "viewer-");
        let has = |id: &str| ids.iter().any(|n| n["id"] == id);
        check(!has("viewer-prev") && has("viewer-next"), || {
            "chevrons at the first picture".to_owned()
        })?;
        click(&mut s.client, "viewer", "viewer-next")?;
        wait_status(s, "2 / 3")?;
        // A wheel turn down goes to the next picture, up goes back
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": -100.0, "viewport": "viewer" }),
        )?;
        wait_status(s, "3 / 3")?;
        s.client.call(
            "ui.wheel",
            json!({ "x": x, "y": y, "dy": 100.0, "viewport": "viewer" }),
        )?;
        wait_status(s, "2 / 3")
    });
}

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] Ctrl+wheel zooms by 1.2 per notch within 0.1–10 and a middle click resets; a new picture starts unzoomed
#[test]
fn ctrl_wheel_zooms_by_1_2_per_notch_within_0_1_10_and_a_middle_click_resets_a_new_picture_starts_unzoomed() {
    run(APP, |s| {
        let folder = pictures(s)?;
        open(s, &folder.join("a.png"))?;
        let state = wait_probe(s, "the window is up", |p| !p["window"].is_null())?;
        let (x, y) = middle(&state);
        let wheel = |s: &mut Session, dy: f64| {
            s.client.call(
                "ui.wheel",
                json!({ "x": x, "y": y, "dy": dy, "modifiers": ["command"], "viewport": "viewer" }),
            )
        };
        // 1. Two notches in: 1.2 × 1.2 = 1.44
        wheel(s, 100.0)?;
        wheel(s, 100.0)?;
        wait_probe(s, "zoomed in twice", |p| {
            (p["zoom"].as_f64().unwrap_or(0.0) - 1.44).abs() < 0.001
        })?;
        // 2. Twenty notches out: the zoom stops at the floor
        for _ in 0..20 {
            wheel(s, -100.0)?;
        }
        wait_probe(s, "zoom floor", |p| {
            (p["zoom"].as_f64().unwrap_or(0.0) - 0.1).abs() < 1e-9
        })?;
        // 3. Twenty-five notches in: the zoom stops at the ceiling
        for _ in 0..40 {
            wheel(s, 100.0)?;
        }
        wait_probe(s, "zoom ceiling", |p| {
            (p["zoom"].as_f64().unwrap_or(0.0) - 10.0).abs() < 1e-9
        })?;
        // 4. A middle click resets to fit
        s.client.call(
            "ui.click",
            json!({ "x": x, "y": y, "button": "middle", "viewport": "viewer" }),
        )?;
        wait_probe(s, "reset", |p| p["zoom"] == 1.0)?;
        // 5. A new picture starts unzoomed
        wheel(s, 100.0)?;
        wait_probe(s, "zoomed again", |p| p["zoom"].as_f64().unwrap_or(0.0) > 1.0)?;
        s.client
            .call("ui.key", json!({ "key": "ArrowRight", "viewport": "viewer" }))?;
        wait_probe(s, "new picture unzoomed", |p| p["zoom"] == 1.0).map(|_| ())
    });
}

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] Esc, Enter, Space and a left or right click close the viewer; a non-picture file opens nothing
#[test]
fn esc_enter_space_and_a_left_or_right_click_close_the_viewer_a_non_picture_file_opens_nothing() {
    run(APP, |s| {
        let folder = pictures(s)?;
        // Each way of closing the viewer, one after the other
        for how in ["Escape", "Enter", "Space", "left", "right"] {
            open(s, &folder.join("a.png"))?;
            // The probe keeps the last window's rectangle, so the status line says the new window is drawn
            wait_status(s, "1 / 3")?;
            let state = probe(s)?;
            let (x, y) = middle(&state);
            // A key or a click, as the case names it
            if how == "left" || how == "right" {
                s.client.call(
                    "ui.click",
                    json!({ "x": x, "y": y - 100.0, "button": how, "viewport": "viewer" }),
                )?;
            } else {
                s.client
                    .call("ui.key", json!({ "key": how, "viewport": "viewer" }))?;
            }
            wait_probe(s, &format!("closed by {how}"), |p| p["open"] == false)?;
        }
        // A text file opens nothing
        let refused = trigger_job(
            &mut s.client,
            "viewer.open",
            json!({ "file": folder.join("notes.txt").to_string_lossy() }),
        );
        check(refused.is_err(), || "a text file must not open".to_owned())?;
        check(probe(s)?["sessions"] == 0, || "a session exists".to_owned())
    });
}

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] losing focus closes the viewer
#[test]
fn losing_focus_closes_the_viewer() {
    run(APP, |s| {
        let folder = pictures(s)?;
        open(s, &folder.join("a.png"))?;
        wait_probe(s, "the window is up", |p| !p["window"].is_null())?;
        wait_status(s, "1 / 3")?;
        // A blur, as the OS delivers when another window takes the focus
        s.client.call("ui.blur", json!({ "viewport": "viewer" }))?;
        wait_probe(s, "closed by blur", |p| p["open"] == false).map(|_| ())
    });
}

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] the Default thumbnail click on a picture tile opens the viewer on the shown pictures; Ctrl+click only selects
#[test]
#[ignore = "the main window's `Default` thumbnail click only selects (it must open the viewer on the shown pictures): main-window grid follow-up B-34"]
fn the_default_thumbnail_click_on_a_picture_tile_opens_the_viewer_on_the_shown_pictures_ctrl_click_only_selects()
 {
    // The click action is missing in the app; nothing to drive yet
}

/// Covers: [F-VIEW-01][S-VIEW-01][FS-14-13] the ImageViewer job without a file asks for one; no dialog answer closes it
#[test]
fn the_imageviewer_job_without_a_file_asks_for_one_no_dialog_answer_closes_it() {
    run(APP, |s| {
        let folder = pictures(s)?;
        // 1. The empty viewer opens the picker; the answer is c.png
        answer_dialog(&mut s.client, "open", Some(&folder.join("c.png")))?;
        trigger_job(&mut s.client, "viewer.open", json!({}))?;
        wait_status(s, "3 / 3  |  c.png  |  80 × 40")?;
        s.client
            .call("ui.key", json!({ "key": "Escape", "viewport": "viewer" }))?;
        wait_probe(s, "first viewer closed", |p| p["open"] == false)?;
        // 2. A cancelled dialog closes the window without showing anything
        answer_dialog(&mut s.client, "open", None)?;
        trigger_job(&mut s.client, "viewer.open", json!({}))?;
        wait_probe(s, "cancelled viewer closed", |p| p["open"] == false).map(|_| ())
    });
}
