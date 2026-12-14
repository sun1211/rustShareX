//! Port of `$TS` `ocr-packs` e2e (S-NEW-09, F-T-01, FS-15-01): the OCR window's "Manage languages…" opens the manager,
//! which lists every pack, downloads through the network client (sent to the mock host), shows the refusal reason and
//! removes a pack from disk. The first OCR in a language the platform engine does not read downloads its pack on its own.
//! On macOS Apple Vision reads English and the other listed languages with no pack (ADR 0014, `833be03d`), so the first-run
//! case uses Hebrew, which Vision does not list; the manager cases reach the manager through the OCR window.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;
use sx_e2e_client::editor::{click, node, text_of};
use sx_e2e_client::harness::{trigger_job, wait_for};
use sx_e2e_client::mock_http::MockReply;
use sx_e2e_client::screens::test_ids_in;
use sx_e2e_client::session::{Session, SessionOptions};
use sx_tools_data::ocr::OCR_LANGUAGE_PACKS;

/// The window names of the shell.
const OCR: &str = "ocr";
const PACKS: &str = "ocr-packs";

/// Where the mock host receives a pack request (provider hosts are rewritten to `/__host/<host><path>`).
fn pack_path(code: &str) -> String {
    format!("/__host/github.com/tesseract-ocr/tessdata_fast/raw/main/{code}.traineddata")
}

/// A reply with a body that is not a pack.
fn broken(body: &str, delay: Option<Duration>) -> MockReply {
    MockReply {
        body: body.as_bytes().to_vec(),
        delay,
        ..MockReply::default()
    }
}

/// Runs `body` on an app whose provider hosts go to the mock host, with German seeded as installed and a picture ready.
fn run(body: impl FnOnce(&mut Session, PathBuf) -> Result<(), String>) {
    // Provider hosts (the pack downloads) are answered by the mock host the session starts
    let options = SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        mock_providers: true,
        ..SessionOptions::default()
    };
    let mut s = Session::start(&options).unwrap();
    // The body runs in a closure so the app is closed even when it fails, then the failure is reported
    let outcome = (|| -> Result<(), String> {
        // German counts as installed: the manager checks the file size against the catalogue
        let tessdata = s.personal_folder.join("Tessdata");
        std::fs::create_dir_all(&tessdata).map_err(|e| e.to_string())?;
        let german = OCR_LANGUAGE_PACKS.iter().find(|p| p.tesseract == "deu").unwrap();
        std::fs::write(tessdata.join("deu.traineddata"), vec![0u8; german.size as usize])
            .map_err(|e| e.to_string())?;
        let picture = s.personal_folder.join("ocr.png");
        sx_e2e_client::editor::write_png(&picture, 80, 40, [200, 200, 200, 255])?;
        let _ = picture;
        body(&mut s, tessdata)
    })();
    s.close();
    outcome.unwrap();
}

/// Scrolls the pack list until the widget `id` lies inside the window, then clicks it (rows past the first screen are clipped).
fn click_row(s: &mut Session, id: &str) -> Result<(), String> {
    // A bounded number of wheel notches brings any row into view
    for _ in 0..30 {
        let found = node(&mut s.client, PACKS, id);
        // A row inside the visible band is clicked
        if let Some(n) = &found {
            let (y0, y1) = (
                n["bounds"][1].as_f64().unwrap_or(0.0),
                n["bounds"][3].as_f64().unwrap_or(0.0),
            );
            // Fully between the header (70) and the bottom edge of the list (400): the click lands on the row
            if y0 > 70.0 && y1 < 400.0 {
                return click(&mut s.client, PACKS, id);
            }
        }
        // Otherwise the list scrolls toward the end by one notch
        s.client.call(
            "ui.wheel",
            json!({ "x": 320.0, "y": 250.0, "dy": -120.0, "viewport": PACKS }),
        )?;
        std::thread::sleep(Duration::from_millis(400));
    }
    Err(format!("could not scroll {id} into view"))
}

/// Starts the OCR job on the fixture picture, in `language` (a pack catalogue tag such as `he`) when given.
fn start_ocr(s: &mut Session, language: Option<&str>) -> Result<(), String> {
    // `run` wrote this picture; the job starts OCR on it
    let picture = s.personal_folder.join("ocr.png");
    let mut params = json!({ "file": picture.to_string_lossy() });
    // A language of the task settings overrides the saved OCR options for this run
    if let Some(language) = language {
        params["taskSettings"] = json!({ "captureSettings": { "ocrOptions": { "language": language } } });
    }
    trigger_job(&mut s.client, "ocr.start", params).map(|_| ())
}

/// Starts the OCR in `language` and waits for the automatic first run to end with its reason.
fn first_run_error(s: &mut Session, language: &str) -> Result<String, String> {
    start_ocr(s, Some(language))?;
    wait_for(Duration::from_secs(20), "the OCR error", || {
        let text = text_of(&mut s.client, OCR, "s-ocr-error");
        (!text.is_empty()).then_some(text)
    })
}

/// Opens the manager from the OCR window's "Manage languages…" once its list arrived.
fn open_manager(s: &mut Session) -> Result<(), String> {
    start_ocr(s, None)?;
    // The window is drawn with its button; the run on the blank picture ends without an error on macOS, so nothing else is awaited
    wait_for(Duration::from_secs(20), "the Manage languages button", || {
        node(&mut s.client, OCR, "s-ocr-manage-languages").map(|_| ())
    })?;
    click(&mut s.client, OCR, "s-ocr-manage-languages")?;
    wait_for(Duration::from_secs(15), "the pack list", || {
        test_ids_in(&s.client.inspect(PACKS).unwrap_or_default())
            .iter()
            .any(|i| i == "s-ocrp-row-eng")
            .then_some(())
    })
}

/// Covers: [F-T-01][FS-15-01][S-TOOL-10][S-NEW-09] the first OCR in a language the engine does not read downloads its pack; a pack that fails the checksum is refused and nothing is kept
/// Hebrew stands for the original's "first OCR without the English pack": on macOS Vision reads English with no pack (ADR 0014),
/// and `he` is one of the languages it does not list (`833be03d`).
#[test]
fn the_first_ocr_in_a_language_the_engine_does_not_read_downloads_its_pack_and_a_corrupt_pack_is_refused() {
    run(|s, tessdata| {
        // Scenario: the mock host answers the pack request with bytes that are not the pack
        s.server.reply(
            &format!("GET {}", pack_path("heb")),
            broken("not a traineddata file", None),
        );
        let reason = first_run_error(s, "he")?;
        let seen: Vec<String> = s.server.received().into_iter().map(|r| r.url).collect();
        assert_eq!(
            reason, "The downloaded Hebrew language pack is corrupted and was discarded.",
            "the mock host received {seen:?}"
        );
        assert!(s.server.received().iter().any(|r| r.url == pack_path("heb")));
        // Nothing of the refused pack stays on disk
        assert!(!tessdata.join("heb.traineddata").exists());
        assert!(!tessdata.join("heb.traineddata.part").exists());
        Ok(())
    });
}

/// Covers: [F-T-01][FS-15-01][S-TOOL-10][S-NEW-09] Manage languages… lists every pack with its code, size and state, Download or Remove, and the licence
#[test]
fn manage_languages_lists_every_pack_with_its_code_size_and_state_and_the_licence() {
    run(|s, _| {
        open_manager(s)?;
        let mut rows: Vec<String> = test_ids_in(&s.client.inspect(PACKS)?)
            .into_iter()
            .filter(|i| i.starts_with("s-ocrp-row-"))
            .collect();
        let mut expected: Vec<String> = OCR_LANGUAGE_PACKS
            .iter()
            .map(|p| format!("s-ocrp-row-{}", p.tesseract))
            .collect();
        // The tree lists ids in no fixed order
        rows.sort();
        expected.sort();
        assert_eq!(rows, expected);
        // German is on disk, English is not
        let text = |s: &mut Session, id: &str| text_of(&mut s.client, PACKS, id);
        assert_eq!(text(s, "s-ocrp-status-deu"), "Installed");
        assert!(node(&mut s.client, PACKS, "s-ocrp-remove-deu").is_some());
        assert_eq!(text(s, "s-ocrp-status-eng"), "Not installed");
        assert!(node(&mut s.client, PACKS, "s-ocrp-download-eng").is_some());
        assert_eq!(text(s, "s-ocrp-size-eng"), "3.9 MB");
        assert_eq!(text(s, "s-ocrp-size-fas"), "421 KB");
        assert_eq!(text(s, "s-ocrp-code-chi_sim"), "chi_sim");
        assert!(text(s, "s-ocrp-licence").contains("Apache License 2.0"));
        Ok(())
    });
}

/// Covers: [F-T-01][FS-15-01][S-TOOL-10][S-NEW-09] Download shows its progress with the button disabled, then the refusal reason on the row
#[test]
fn download_shows_progress_with_the_button_disabled_then_the_refusal_reason() {
    run(|s, _| {
        // Scenario: a slow answer keeps the download running long enough to see it
        s.server.reply(
            &format!("GET {}", pack_path("fra")),
            broken("broken", Some(Duration::from_millis(1500))),
        );
        open_manager(s)?;
        click_row(s, "s-ocrp-download-fra")?;
        wait_for(Duration::from_secs(5), "downloading", || {
            text_of(&mut s.client, PACKS, "s-ocrp-status-fra")
                .starts_with("Downloading…")
                .then_some(())
        })?;
        // While the download runs its button is disabled, so it cannot be started twice
        let button = node(&mut s.client, PACKS, "s-ocrp-download-fra").ok_or("no download button")?;
        assert_eq!(button["enabled"], false, "{button}");
        // The corrupted answer is refused and the reason appears on the row
        let reason = wait_for(Duration::from_secs(10), "the refusal", || {
            let text = text_of(&mut s.client, PACKS, "s-ocrp-error-fra");
            (!text.is_empty()).then_some(text)
        })?;
        assert_eq!(
            reason,
            "The downloaded French language pack is corrupted and was discarded."
        );
        assert!(text_of(&mut s.client, PACKS, "s-ocrp-status-fra").contains("Not installed"));
        // After the refusal the button is enabled again so the user can retry
        let button = node(&mut s.client, PACKS, "s-ocrp-download-fra").ok_or("no download button")?;
        assert_eq!(button["enabled"], true, "{button}");
        Ok(())
    });
}

/// Covers: [F-T-01][FS-15-01][S-TOOL-10][S-NEW-09] an HTTP error from the server is shown with its status
#[test]
fn an_http_error_from_the_server_is_shown_with_its_status() {
    run(|s, _| {
        // Scenario: the host is down for maintenance
        s.server.reply(
            &format!("GET {}", pack_path("ita")),
            MockReply {
                status: 503,
                ..MockReply::default()
            },
        );
        open_manager(s)?;
        click_row(s, "s-ocrp-download-ita")?;
        let reason = wait_for(Duration::from_secs(10), "the refusal", || {
            let text = text_of(&mut s.client, PACKS, "s-ocrp-error-ita");
            (!text.is_empty()).then_some(text)
        })?;
        assert_eq!(
            reason,
            "The Italian language pack could not be downloaded (HTTP 503)."
        );
        Ok(())
    });
}

/// Covers: [F-T-01][FS-15-01][S-TOOL-10][S-NEW-09] Remove deletes the pack from the Tessdata folder and brings Download back
#[test]
fn remove_deletes_the_pack_from_the_tessdata_folder_and_brings_download_back() {
    run(|s, tessdata| {
        // German (seeded by `run`) is the pack to remove
        open_manager(s)?;
        click_row(s, "s-ocrp-remove-deu")?;
        // The row flips back to Download and the file is gone from the Tessdata folder
        wait_for(Duration::from_secs(10), "download is back", || {
            node(&mut s.client, PACKS, "s-ocrp-download-deu").map(|_| ())
        })?;
        assert_eq!(
            text_of(&mut s.client, PACKS, "s-ocrp-status-deu"),
            "Not installed"
        );
        assert!(!tessdata.join("deu.traineddata").exists());
        Ok(())
    });
}

/// The options of an app whose personal folder starts with `seed` as `ApplicationConfig.json` (a fresh one when `None`).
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

/// Starts the OCR on a fixture picture of `s` and waits for the window's single-line switch; its state as text.
fn single_line_switch(s: &mut Session) -> Result<String, String> {
    // The job needs a picture to recognise
    let picture = s.personal_folder.join("ocr.png");
    sx_e2e_client::editor::write_png(&picture, 80, 40, [200, 200, 200, 255])?;
    start_ocr(s, None)?;
    // The window draws the switch with its state ("True" / "False")
    wait_for(Duration::from_secs(20), "the single-line switch", || {
        node(&mut s.client, OCR, "s-ocr-single").map(|n| n["toggled"].as_str().unwrap_or_default().to_owned())
    })
}

/// Covers: [F-T-01][S-TOOL-10][S-SET-01] a choice made in the OCR window is saved with the settings and shown again after a restart
#[test]
fn the_ocr_windows_switch_survives_a_restart() {
    // Scenario: first run, single line is off, then the user turns it on
    let mut first = Session::start(&restart_options(None)).unwrap();
    let saved = (|| -> Result<String, String> {
        // A fresh install offers the original's default
        assert_eq!(single_line_switch(&mut first)?, "False");
        click(&mut first.client, OCR, "s-ocr-single")?;
        // The choice reaches the settings file (the settings feature debounces the save)
        let file = first.personal_folder.join("ApplicationConfig.json");
        wait_for(Duration::from_secs(20), "the saved switch", || {
            let text = std::fs::read_to_string(&file).ok()?;
            let doc: serde_json::Value = serde_json::from_str(&text).ok()?;
            (doc["DefaultTaskSettings"]["CaptureSettings"]["OCROptions"]["SingleLine"] == true)
                .then_some(text)
        })
    })();
    first.close();
    let saved = saved.unwrap();
    // Scenario: second run over the saved file shows the switch on
    let mut second = Session::start(&restart_options(Some(saved))).unwrap();
    let shown = single_line_switch(&mut second);
    second.close();
    assert_eq!(shown.unwrap(), "True");
}
