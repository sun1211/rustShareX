//! Port of `$TS` `tools-background-remover` e2e (S-TOOL-09, F-T-10) plus the Analyze image windows (S-TOOL-13, S-TOOL-13a,
//! F-T-13): the windows open from their jobs, a picture is chosen through the native dialog (answered by the fake
//! platform), and with no model or key the actions stay unavailable. Nothing here compares pixels.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use sx_e2e_client::editor::{answer_dialog, click, node, text_of, write_png};
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};

/// The window names of the shell.
const REMOVER: &str = "background-remover";
const ANALYZE: &str = "analyze-image";
const OPTIONS: &str = "analyze-options";

/// Runs `body` on an app with one fixture picture in the personal folder.
fn run(body: impl FnOnce(&mut Session, PathBuf) -> Result<(), String>) {
    // Launch the app with mock providers so no network is touched
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    let outcome = (|| -> Result<(), String> {
        let picture = s.personal_folder.join("subject.png");
        write_png(&picture, 24, 16, [200, 100, 50, 255])?;
        body(&mut s, picture)
    })();
    s.close();
    outcome.unwrap();
}

/// Waits until `viewport` draws the widget `id`.
fn wait_id(s: &mut Session, viewport: &str, id: &str) -> Result<(), String> {
    wait_for(Duration::from_secs(20), id, || {
        test_ids_in(&s.client.inspect(viewport).unwrap_or_default())
            .iter()
            .any(|i| i == id)
            .then_some(())
    })
}

/// Whether the widget `id` of `viewport` is disabled.
fn is_disabled(s: &mut Session, viewport: &str, id: &str) -> bool {
    node(&mut s.client, viewport, id).is_some_and(|n| n["enabled"] == json!(false))
}

/// Scrolls `viewport` until the widget `id` lies inside the window, then clicks it.
fn click_scrolling(s: &mut Session, viewport: &str, id: &str, height: f64) -> Result<(), String> {
    // A bounded number of wheel notches brings any widget into view
    for _ in 0..30 {
        // A widget inside the visible band is clicked
        if let Some(n) = node(&mut s.client, viewport, id) {
            let (y0, y1) = (
                n["bounds"][1].as_f64().unwrap_or(0.0),
                n["bounds"][3].as_f64().unwrap_or(0.0),
            );
            // Only a widget fully inside the band can be hit
            if y0 > 0.0 && y1 < height {
                return click(&mut s.client, viewport, id);
            }
        }
        // Otherwise the content scrolls toward the end by one notch
        s.client.call(
            "ui.wheel",
            json!({ "x": 200.0, "y": 150.0, "dy": -120.0, "viewport": viewport }),
        )?;
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(format!("could not scroll {id} into view"))
}

/// Covers: [F-T-10][S-TOOL-09] o1/c01: opens empty with the placeholder, and no model means Remove, Save and Save as stay disabled
#[test]
fn the_remover_opens_empty_with_its_actions_disabled() {
    run(|s, _| {
        // Scenario: the job opens the window without a picture
        trigger_job(&mut s.client, "tools_image.remover.start", json!({}))?;
        wait_id(s, REMOVER, "s-bgr-placeholder")?;
        // Without a picture, a model or a result none of the actions can run
        assert!(is_disabled(s, REMOVER, "s-bgr-remove"));
        assert!(is_disabled(s, REMOVER, "s-bgr-save"));
        assert!(is_disabled(s, REMOVER, "s-bgr-save-as"));
        // The other controls exist
        let ids = test_ids_in(&s.client.inspect(REMOVER)?);
        // Each remaining control must be present in the window tree
        for id in [
            "s-bgr-browse",
            "s-bgr-refresh",
            "s-bgr-guide",
            "s-bgr-model",
            "s-bgr-device",
        ] {
            assert!(ids.iter().any(|i| i == id), "missing {id}");
        }
        Ok(())
    });
}

/// Covers: [F-T-10][S-TOOL-09] c02: Browse loads the chosen picture into the preview and shows its path
#[test]
fn browse_loads_the_chosen_picture() {
    run(|s, picture| {
        // Scenario: the native open dialog answers with the fixture picture
        trigger_job(&mut s.client, "tools_image.remover.start", json!({}))?;
        wait_id(s, REMOVER, "s-bgr-browse")?;
        answer_dialog(&mut s.client, "open", Some(&picture))?;
        click(&mut s.client, REMOVER, "s-bgr-browse")?;
        // The path and the "no preview yet" state appear; with no model installed Remove is still off
        wait_for(Duration::from_secs(10), "the chosen picture", || {
            (text_of(&mut s.client, REMOVER, "s-bgr-path") == picture.to_string_lossy()).then_some(())
        })?;
        wait_id(s, REMOVER, "s-bgr-slider-empty")?;
        assert!(is_disabled(s, REMOVER, "s-bgr-remove"));
        Ok(())
    });
}

/// Covers: [F-T-10][S-TOOL-09] c03: a picture handed over by the job loads at once
#[test]
fn a_picture_handed_over_by_the_job_loads_at_once() {
    run(|s, picture| {
        // Scenario: the job carries the file
        trigger_job(
            &mut s.client,
            "tools_image.remover.start",
            json!({ "file": picture.to_string_lossy() }),
        )?;
        wait_for(Duration::from_secs(10), "the handed picture", || {
            (text_of(&mut s.client, REMOVER, "s-bgr-path") == picture.to_string_lossy()).then_some(())
        })
    });
}

/// Covers: [F-T-13][S-TOOL-13] the Analyze window opens empty with the drop hint and Analyze off; a file handed over shows its name and, without an API key, says so
#[test]
fn analyze_opens_empty_and_with_a_file() {
    run(|s, picture| {
        // Scenario: empty first, then a file from the job
        trigger_job(&mut s.client, "tools_image.analyze.start", json!({}))?;
        wait_id(s, ANALYZE, "s-ai-hint")?;
        assert!(is_disabled(s, ANALYZE, "s-ai-analyze"));
        trigger_job(
            &mut s.client,
            "tools_image.analyze.start",
            json!({ "file": picture.to_string_lossy() }),
        )?;
        wait_for(Duration::from_secs(10), "the file name", || {
            (text_of(&mut s.client, ANALYZE, "s-ai-name") == "subject.png").then_some(())
        })?;
        // No key is stored in a fresh profile: the reason shows and Analyze stays off
        wait_id(s, ANALYZE, "s-ai-error")?;
        assert!(is_disabled(s, ANALYZE, "s-ai-analyze"));
        Ok(())
    });
}

/// Covers: [F-T-13][S-TOOL-13a] Options opens the options window with the provider section; Cancel closes it
#[test]
fn the_options_window_opens_and_cancel_closes_it() {
    run(|s, picture| {
        // Scenario: Options opens the window; its controls show; Cancel closes it again
        trigger_job(
            &mut s.client,
            "tools_image.analyze.start",
            json!({ "file": picture.to_string_lossy() }),
        )?;
        wait_id(s, ANALYZE, "s-ai-options")?;
        click(&mut s.client, ANALYZE, "s-ai-options")?;
        wait_id(s, OPTIONS, "s-aio-provider")?;
        let ids = test_ids_in(&s.client.inspect(OPTIONS)?);
        assert!(ids.iter().any(|i| i == "s-aio-key-OpenAI"));
        click_scrolling(s, OPTIONS, "s-aio-cancel", 360.0)?;
        // The window closes: its widgets leave the tree
        wait_for(Duration::from_secs(10), "the options window to close", || {
            let ids = test_ids_in(&s.client.inspect(OPTIONS).unwrap_or_default());
            (!ids.iter().any(|i| i == "s-aio-provider")).then_some(())
        })
    });
}

/// The options of an app with mock providers whose personal folder starts with `seed` as `ApplicationConfig.json`.
fn restart_options(seed: Option<String>) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        seed: seed
            .map(|text| vec![("ApplicationConfig.json".to_owned(), text)])
            .unwrap_or_default(),
        ..SessionOptions::default()
    }
}

/// Covers: [F-T-10][S-TOOL-09] [S-SET-01] the device chosen in the remover is saved with the settings and shown again after a restart
#[test]
fn the_removers_device_survives_a_restart() {
    // Scenario: first run, the default device is shown, then CPU is chosen
    let mut first = Session::start(&restart_options(None)).unwrap();
    let saved = (|| -> Result<String, String> {
        trigger_job(&mut first.client, "tools_image.remover.start", json!({}))?;
        wait_id(&mut first, REMOVER, "s-bgr-device")?;
        // A fresh install offers the original's default
        assert_eq!(text_of(&mut first.client, REMOVER, "s-bgr-device"), "Auto");
        click(&mut first.client, REMOVER, "s-bgr-device")?;
        wait_id(&mut first, REMOVER, "s-bgr-device-opt-2")?;
        click(&mut first.client, REMOVER, "s-bgr-device-opt-2")?;
        // The choice reaches the settings file (the settings feature debounces the save)
        let file = first.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(20), "the saved device", || {
            let text = std::fs::read_to_string(&file).ok()?;
            let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
            (doc["DefaultTaskSettings"]["ToolsSettings"]["BackgroundRemoverOptions"]["SelectedDevice"]
                == "CPU")
                .then_some(text)
        })
    })();
    first.close();
    let saved = saved.unwrap();
    // Scenario: second run over the saved file shows the device again
    let mut second = Session::start(&restart_options(Some(saved))).unwrap();
    let outcome = (|| -> Result<(), String> {
        trigger_job(&mut second.client, "tools_image.remover.start", json!({}))?;
        wait_id(&mut second, REMOVER, "s-bgr-device")?;
        wait_for(Duration::from_secs(10), "the saved device", || {
            (text_of(&mut second.client, REMOVER, "s-bgr-device") == "CPU").then_some(())
        })
    })();
    second.close();
    outcome.unwrap();
}

/// Opens the Analyze image options window on a fixture picture of `s` and waits for its switches.
fn open_analyze_options(s: &mut Session) -> Result<(), String> {
    // The job needs a picture to open the window on
    let picture = s.personal_folder.join("subject.png");
    write_png(&picture, 24, 16, [200, 100, 50, 255])?;
    trigger_job(
        &mut s.client,
        "tools_image.analyze.start",
        json!({ "file": picture.to_string_lossy() }),
    )?;
    wait_id(s, ANALYZE, "s-ai-options")?;
    click(&mut s.client, ANALYZE, "s-ai-options")?;
    wait_id(s, OPTIONS, "s-aio-auto-copy")
}

/// Whether the switch `id` of the options window is on.
fn switch_is_on(s: &mut Session, id: &str) -> bool {
    node(&mut s.client, OPTIONS, id).is_some_and(|n| n["toggled"] == "True")
}

/// Covers: [F-T-13][S-TOOL-13a] [S-SET-01] the Analyze window's switches are saved with the settings and shown again after a restart
#[test]
fn the_analyze_switches_survive_a_restart() {
    // Scenario: first run shows the original's defaults (region on, analyze on, copy off), then the user flips two
    let mut first = Session::start(&restart_options(None)).unwrap();
    let saved = (|| -> Result<String, String> {
        open_analyze_options(&mut first)?;
        assert!(switch_is_on(&mut first, "s-aio-auto-region"));
        assert!(switch_is_on(&mut first, "s-aio-auto-analyze"));
        assert!(!switch_is_on(&mut first, "s-aio-auto-copy"));
        click_scrolling(&mut first, OPTIONS, "s-aio-auto-copy", 360.0)?;
        click_scrolling(&mut first, OPTIONS, "s-aio-auto-region", 360.0)?;
        // The choices reach the settings file (the settings feature debounces the save)
        let file = first.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(20), "the saved switches", || {
            let text = std::fs::read_to_string(&file).ok()?;
            let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
            let saved = &doc["DefaultTaskSettings"]["ToolsSettings"]["AIOptions"];
            (saved["AutoCopyResult"] == true && saved["AutoStartRegion"] == false).then_some(text)
        })
    })();
    first.close();
    let saved = saved.unwrap();
    // Scenario: second run over the saved file shows them again
    let mut second = Session::start(&restart_options(Some(saved))).unwrap();
    let outcome = (|| -> Result<(), String> {
        open_analyze_options(&mut second)?;
        wait_for(Duration::from_secs(10), "the saved switches", || {
            (switch_is_on(&mut second, "s-aio-auto-copy") && !switch_is_on(&mut second, "s-aio-auto-region"))
                .then_some(())
        })?;
        // The switch nobody touched keeps the original's default
        assert!(switch_is_on(&mut second, "s-aio-auto-analyze"));
        Ok(())
    })();
    second.close();
    outcome.unwrap();
}
