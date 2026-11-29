//! The OCR host over a scripted edge. Ported from: `$TS apps/desktop/test/ocr-host.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{FakeIo, Script, release};
use std::sync::{Arc, Condvar, Mutex};
use sx_feature_tools_data::ocr::io::PackOutcome;
use sx_feature_tools_data::{OcrHost, OcrHub};
use sx_tools_data::ocr::{OcrOverrides, OcrRunResult};

fn host(script: Script) -> (OcrHost, Arc<FakeIo>) {
    let io = FakeIo::new(script);
    (OcrHost::new(OcrHub::new(), io.clone()), io)
}

fn png_of(h: &OcrHost) -> Option<Vec<u8>> {
    h.hub().session().and_then(|s| s.png).map(|p| (*p).clone())
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] silent mode recognizes at once and shows a failure as a message; the
/// window mode opens on the picture
#[test]
fn silent_mode_runs_at_once_and_window_mode_opens() {
    // Scenario: the same job runs silently or opens the window by the saved option
    let (silent, io) = host(Script {
        silent: true,
        ..Script::default()
    });
    silent.start(vec![1, 2], Some("/p/a.png"));
    assert_eq!(io.calls(), ["silent 2 /p/a.png"]);
    assert!(silent.hub().session().is_none());
    let (failed, io) = host(Script {
        silent: true,
        result: OcrRunResult::Failed {
            message: "offline".to_owned(),
        },
        ..Script::default()
    });
    failed.start(vec![1], None);
    assert_eq!(io.calls(), ["silent 1 -", "say offline"]);
    let (window, io) = host(Script::default());
    window.start(vec![1, 2, 3], None);
    assert!(io.calls().is_empty());
    assert_eq!(png_of(&window), Some(vec![1, 2, 3]));
}

/// Covers: [F-T-01][FS-15-01][FS-15-02][FS-15-03][FS-15-04][FS-15-05][FS-15-06][FS-15-07][FS-15-08][FS-15-09][FS-15-10][S-TOOL-10] a file is converted to PNG first; an unreadable file and a cancelled
/// region do nothing useful
#[test]
fn file_and_region_jobs() {
    // Scenario: a file job reads the file, a region job asks the region port
    let (file, _) = host(Script::default());
    assert!(file.start_from_file("/p/shot.jpg"));
    assert_eq!(png_of(&file), Some(vec![7]));
    let (bad, io) = host(Script {
        png: None,
        ..Script::default()
    });
    assert!(!bad.start_from_file("/p/x.bin"));
    assert_eq!(io.calls(), ["say The file is not a picture that can be read."]);
    let (region, _) = host(Script {
        region: Some(vec![5]),
        ..Script::default()
    });
    assert!(region.start_from_region());
    assert_eq!(png_of(&region), Some(vec![5]));
    let (none, io) = host(Script::default());
    assert!(!none.start_from_region());
    assert!(io.calls().is_empty() && none.hub().session().is_none());
}

/// Covers: [F-T-01][S-TOOL-10] recognize needs a picture, passes the overrides and reports progress
#[test]
fn recognize_needs_a_picture_and_passes_overrides() {
    let (t, io) = host(Script::default());
    assert_eq!(
        t.recognize(&OcrOverrides::default()),
        OcrRunResult::Failed {
            message: "There is no image to recognize.".to_owned()
        }
    );
    t.start(vec![1], None);
    let out = t.recognize(&OcrOverrides {
        language: Some("fr".to_owned()),
        scale_factor: Some(3.0),
        single_line: None,
    });
    assert_eq!(out, OcrRunResult::Text("txt".to_owned()));
    assert!(
        io.calls()
            .contains(&"recognize 1 Some(\"fr\") Some(3.0) None".to_owned())
    );
    // The progress of the run is cleared when it ends
    assert_eq!(t.hub().progress(), None);
}

/// Covers: [F-T-01][S-TOOL-10] selecting a region or an image replaces the picture; cancelled or unreadable ones keep it
#[test]
fn selecting_replaces_the_picture_only_on_success() {
    // Scenario: a failed selection keeps the current picture
    // A successful one replaces it
    let (t, _) = host(Script {
        region: Some(vec![5, 5]),
        picked: Some("/p/new.png".to_owned()),
        ..Script::default()
    });
    t.start(vec![1], None);
    assert_eq!(t.select_region(), Some(vec![5, 5]));
    assert_eq!(png_of(&t), Some(vec![5, 5]));
    assert_eq!(t.select_image(), Some(vec![7]));
    assert_eq!(t.hub().session().unwrap().source.as_deref(), Some("/p/new.png"));
    let (cancelled, _) = host(Script::default());
    cancelled.start(vec![1], None);
    assert_eq!(cancelled.select_region(), None);
    assert_eq!(cancelled.select_image(), None);
    assert_eq!(png_of(&cancelled), Some(vec![1]));
    let (unreadable, _) = host(Script {
        picked: Some("/p/x".to_owned()),
        png: None,
        ..Script::default()
    });
    unreadable.start(vec![1], None);
    assert_eq!(unreadable.select_image(), None);
    assert_eq!(png_of(&unreadable), Some(vec![1]));
}

/// Covers: [F-T-01][S-TOOL-10] service links open their URL; unusable ones open nothing
#[test]
fn service_links_open_their_url() {
    let (t, io) = host(Script::default());
    assert!(t.open_service_link(0, "hi"));
    assert!(!t.open_service_link(5, "hi"));
    assert_eq!(io.calls(), ["url https://x.y/?q=hi"]);
}

/// Covers: [F-T-01][S-TOOL-10] closing with text writes <name>.txt next to a file picture and forgets the picture
#[test]
fn finish_saves_text_beside_a_file_picture() {
    // Scenario: finishing saves the text beside a file picture
    // A picture without a file saves nothing
    let (t, io) = host(Script::default());
    t.start_from_file("/p/shot.png");
    t.finish("found");
    assert_eq!(
        io.files.lock().unwrap().get("/p/shot.txt").map(String::as_str),
        Some("found")
    );
    assert!(t.hub().session().is_none());
    let (empty, io) = host(Script::default());
    empty.start_from_file("/p/shot.png");
    empty.finish("");
    assert!(io.files.lock().unwrap().is_empty());
    let (region, io) = host(Script {
        region: Some(vec![1]),
        ..Script::default()
    });
    region.start_from_region();
    region.finish("text");
    assert!(io.files.lock().unwrap().is_empty());
}

/// Covers: [F-T-01][S-NEW-09] packs: two clicks join one download with progress by code; a failure is reported and a
/// new click downloads again; unknown codes do nothing
#[test]
fn pack_downloads_join_and_report() {
    let gate = Arc::new((Mutex::new(None), Condvar::new()));
    let (t, io) = host(Script {
        installed: vec![],
        gate: Some(gate.clone()),
        ..Script::default()
    });
    assert!(t.packs().iter().any(|p| p.code == "eng" && !p.installed));
    let first = {
        let t = t.clone();
        std::thread::spawn(move || t.download_pack("eng"))
    };
    // The first click is running (it holds the gate) before the second joins it
    while !*io.gate_started.lock().unwrap() {
        std::thread::yield_now();
    }
    assert!(t.hub().is_downloading("eng"));
    assert_eq!(t.hub().pack_progress("eng"), Some((5, 10)));
    let second = {
        let t = t.clone();
        std::thread::spawn(move || t.download_pack("eng"))
    };
    // Give the second click time to join, then let the download end
    std::thread::sleep(std::time::Duration::from_millis(100));
    release(&gate, true);
    assert_eq!(first.join().unwrap(), PackOutcome::Done);
    assert_eq!(second.join().unwrap(), PackOutcome::Done);
    assert_eq!(io.calls().iter().filter(|c| *c == "ensure eng").count(), 1);
    // After the end a new click downloads again, and fails here
    *io.script.lock().unwrap().gate.as_ref().unwrap().0.lock().unwrap() = Some(false);
    assert_eq!(
        t.download_pack("eng"),
        PackOutcome::Failed("corrupted".to_owned())
    );
    t.remove_pack("eng");
    t.remove_pack("xxx");
    assert_eq!(
        io.calls()
            .iter()
            .filter(|c| c.starts_with("remove"))
            .collect::<Vec<_>>(),
        ["remove eng"]
    );
    assert_eq!(
        t.download_pack("xxx"),
        PackOutcome::Failed("There is no language pack \"xxx\".".to_owned())
    );
}
