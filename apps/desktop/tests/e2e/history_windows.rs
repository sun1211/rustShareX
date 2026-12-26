//! E2E: the history window and the image history window open on request and draw their search box and empty state.
//! Ported from `$TS apps/desktop/e2e/history.test.ts` (open cases).

use serde_json::json;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for, when_idle};
use sx_e2e_client::session::{FileSession, Session, SessionOptions, run_test};

static APP: FileSession = OnceLock::new();

/// The app with no seeded history.
fn options() -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        ..SessionOptions::default()
    }
}

/// Opens the window through the history command and waits for the node `id` of `viewport`.
fn open_and_find(
    s: &mut sx_e2e_client::session::Session,
    image: bool,
    viewport: &str,
    id: &str,
) -> Result<(), String> {
    // Ask for the window, then wait until the node is drawn
    when_idle(&mut s.client)?;
    trigger_job(
        &mut s.client,
        "history.open_window",
        json!({ "image": image, "open": true }),
    )?;
    wait_for(Duration::from_secs(20), id, || {
        let tree = s.client.inspect(viewport).ok()?;
        tree["nodes"]
            .as_array()?
            .iter()
            .find(|n| n["id"].as_str() == Some(id))
            .map(|_| ())
    })
}

/// Covers: [F-HIST-01] the history window opens with its search box
#[test]
fn the_history_window_opens_with_its_search_box() {
    run_test(&APP, &options(), "history_windows", "history", |s| {
        open_and_find(s, false, "history", "s-hist-search")
    })
    .unwrap();
}

/// Covers: [F-HIST-02] the image history window opens with its search box
#[test]
fn the_image_history_window_opens_with_its_search_box() {
    run_test(&APP, &options(), "history_windows", "image_history", |s| {
        open_and_find(s, true, "image-history", "s-hist-search")
    })
    .unwrap();
}

/// Covers: [F-HIST-01] the OpenHistory job opens the history window
#[test]
fn the_open_history_job_opens_the_window() {
    run_test(&APP, &options(), "history_windows", "job_history", |s| {
        when_idle(&mut s.client)?;
        // The job, not the window command, is what the tray and the hotkeys run
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "OpenHistory" }))?;
        wait_for(Duration::from_secs(20), "s-hist-search", || {
            let tree = s.client.inspect("history").ok()?;
            tree["nodes"]
                .as_array()?
                .iter()
                .find(|n| n["id"].as_str() == Some("s-hist-search"))
                .map(|_| ())
        })
    })
    .unwrap();
}

/// Covers: [F-HIST-02] the OpenImageHistory job opens the image history window
#[test]
fn the_open_image_history_job_opens_the_window() {
    run_test(&APP, &options(), "history_windows", "job_image_history", |s| {
        when_idle(&mut s.client)?;
        // The job, not the window command, is what the tray and the hotkeys run
        trigger_job(&mut s.client, "jobs.run", json!({ "job": "OpenImageHistory" }))?;
        wait_for(Duration::from_secs(20), "s-hist-search", || {
            let tree = s.client.inspect("image-history").ok()?;
            tree["nodes"]
                .as_array()?
                .iter()
                .find(|n| n["id"].as_str() == Some("s-hist-search"))
                .map(|_| ())
        })
    })
    .unwrap();
}

/// An app whose `ApplicationConfig.json` holds `section` (`HistorySettings` / `ImageHistorySettings`) with `state`.
fn app_remembering(section: &str, remember: bool, state: serde_json::Value) -> Result<Session, String> {
    let document = json!({ section: { "RememberWindowState": remember, "WindowState": state } });
    let mut options = options();
    // The state of the last session is on disk before the app starts
    options.seed = vec![("ApplicationConfig.json".to_owned(), document.to_string())];
    Session::start(&options)
}

/// Asks for the history window (`image`: the image history) and waits until the OS reports it.
fn open_and_read(s: &mut Session, image: bool, viewport: &str) -> Result<serde_json::Value, String> {
    when_idle(&mut s.client)?;
    trigger_job(
        &mut s.client,
        "history.open_window",
        json!({ "image": image, "open": true }),
    )?;
    wait_for(Duration::from_secs(20), &format!("the {viewport} window"), || {
        s.client
            .call("window.state", json!({ "viewport": viewport }))
            .ok()
            .filter(|state| state["width"].is_number())
    })
}

/// Whether the number `key` of `state` is `want` (a pixel of tolerance for the OS's rounding).
fn near(state: &serde_json::Value, key: &str, want: f64) -> bool {
    state[key].as_f64().is_some_and(|v| (v - want).abs() < 1.5)
}

/// Covers: [F-HIST-10][S-HIST-01][S-HIST-02] FR-53 (`$TS` `openHistoryWindow`): a history window opens at its saved size and at
/// its saved place; a saved place on no display is dropped and the saved size stays; with Remember window state off both
/// open as the shell makes them (1300 x 700 and 1100 x 720).
#[test]
fn a_history_window_opens_at_its_saved_size_and_place() {
    // On a display: both are used
    let mut s = app_remembering(
        "HistorySettings",
        true,
        json!({ "Location": "60, 80", "Size": "900, 600" }),
    )
    .unwrap();
    let placed = open_and_read(&mut s, false, "history").map(|first| {
        // On X11 the window manager puts its frame around the window after it is shown; until then the place is that of the content
        let mut seen = first;
        let _ = wait_for(Duration::from_secs(5), "the framed window", || {
            seen = s
                .client
                .call("window.state", json!({ "viewport": "history" }))
                .ok()?;
            (near(&seen, "x", 60.0) && near(&seen, "y", 80.0)).then_some(())
        });
        seen
    });
    s.close();
    let state = placed.unwrap();
    assert!(
        near(&state, "width", 900.0)
            && near(&state, "height", 600.0)
            && near(&state, "x", 60.0)
            && near(&state, "y", 80.0),
        "wanted 900x600 at (60, 80): {state}"
    );
    // Off every display: the size stays, the place is the system's
    let mut s = app_remembering(
        "ImageHistorySettings",
        true,
        json!({ "Location": "99999, 99999", "Size": "800, 500" }),
    )
    .unwrap();
    let state = open_and_read(&mut s, true, "image-history");
    s.close();
    let state = state.unwrap();
    assert!(
        near(&state, "width", 800.0) && near(&state, "height", 500.0),
        "wanted 800x500: {state}"
    );
    assert!(
        state["x"].as_f64().is_some_and(|x| x < 5000.0),
        "the place off every display was used: {state}"
    );
    // The switch off: the stored size is not used
    let mut s = app_remembering(
        "HistorySettings",
        false,
        json!({ "Location": "60, 80", "Size": "900, 600" }),
    )
    .unwrap();
    let state = open_and_read(&mut s, false, "history");
    s.close();
    let state = state.unwrap();
    assert!(
        near(&state, "width", 1300.0) && near(&state, "height", 700.0),
        "wanted the default 1300x700: {state}"
    );
}

/// Covers: [F-HIST-10][S-HIST-02] FR-53: a resized image history window stores its size (the file on disk), and
/// the window opens at that size again after it was closed.
#[test]
fn a_resized_history_window_stores_its_size_and_opens_at_it_again() {
    let mut s = Session::start(&options()).unwrap();
    let outcome = (|| -> Result<(), String> {
        open_and_read(&mut s, true, "image-history")?;
        // The window holds still where it opened (longer than the quiet period): a person cannot resize it sooner
        std::thread::sleep(Duration::from_millis(1500));
        // The user drags the corner
        s.client.call(
            "ui.resize",
            json!({ "viewport": "image-history", "width": 1000.0, "height": 650.0 }),
        )?;
        // The size is in the document once the window holds still, and on disk once the settings are saved
        let personal = s.personal_folder.clone();
        let mut seen = json!("no file yet");
        let waited = wait_for(Duration::from_secs(20), "the stored size", || {
            let file = read_application_config(&personal).ok()??;
            seen = file["ImageHistorySettings"].clone();
            (seen["WindowState"]["Size"] == json!("1000, 650")).then_some(())
        });
        // A timeout names what the OS says about the window and what the file holds
        if let Err(e) = waited {
            let os = s
                .client
                .call("window.state", json!({ "viewport": "image-history" }));
            // The test fails here, with both facts in its message
            return Err(format!("{e}: the file holds {seen}; the OS says {os:?}"));
        }
        // Closed and asked for again: it opens at the stored size
        trigger_job(
            &mut s.client,
            "history.open_window",
            json!({ "image": true, "open": false }),
        )?;
        wait_for(Duration::from_secs(15), "the window closed", || {
            s.client
                .call("window.state", json!({ "viewport": "image-history" }))
                .is_err()
                .then_some(())
        })?;
        let state = open_and_read(&mut s, true, "image-history")?;
        assert!(
            near(&state, "width", 1000.0) && near(&state, "height", 650.0),
            "wanted 1000x650: {state}"
        );
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [F-HIST-10][S-HIST-01] FR-53: with Remember window state off a resize stores nothing.
#[test]
fn nothing_is_stored_while_a_history_window_does_not_remember() {
    let mut s = app_remembering("HistorySettings", false, json!({})).unwrap();
    let outcome = (|| -> Result<(), String> {
        open_and_read(&mut s, false, "history")?;
        s.client.call(
            "ui.resize",
            json!({ "viewport": "history", "width": 1000.0, "height": 650.0 }),
        )?;
        // Past the quiet period and the save delay of the settings
        std::thread::sleep(Duration::from_secs(4));
        let file = read_application_config(&s.personal_folder)?.unwrap_or_default();
        assert!(
            file["HistorySettings"]["WindowState"]["Size"].is_null(),
            "{}",
            file["HistorySettings"]
        );
        Ok(())
    })();
    s.close();
    outcome.unwrap();
}

/// Covers: [F-HIST-10][S-HIST-01] FR-53: a history window that is opened and closed again and again without being moved stays where it
/// is; the frame the system draws around it must not add to the stored place each time.
#[test]
fn a_history_window_that_is_not_moved_keeps_its_place() {
    let mut s = app_remembering(
        "HistorySettings",
        true,
        json!({ "Location": "60, 80", "Size": "900, 600" }),
    )
    .unwrap();
    let mut places = Vec::new();
    // Three times: a place that creeps moves by the height of the title bar each time
    for _ in 0..3 {
        let outcome = open_and_read(&mut s, false, "history").and_then(|_| {
            // Longer than the quiet period after which the place is stored
            std::thread::sleep(Duration::from_millis(1500));
            let state = s.client.call("window.state", json!({ "viewport": "history" }))?;
            places.push((state["x"].clone(), state["y"].clone()));
            trigger_job(
                &mut s.client,
                "history.open_window",
                json!({ "image": false, "open": false }),
            )?;
            wait_for(Duration::from_secs(10), "the closed window", || {
                s.client.inspect("history").is_err().then_some(())
            })
        });
        outcome.unwrap();
    }
    let stored = read_application_config(&s.personal_folder);
    s.close();
    let stored = stored
        .unwrap()
        .map(|file| file["HistorySettings"]["WindowState"].clone());
    assert!(
        places.iter().all(|place| *place == (json!(60.0), json!(80.0))),
        "the window was opened at {places:?}; stored: {stored:?}"
    );
}
