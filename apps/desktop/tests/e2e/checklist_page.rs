//! Port of `$TS` `apps/desktop/e2e/checklist-page.test.ts` (S-NEW-02, S-SET-01, F-NEW-02): the Checklist settings page (macOS).
//! The cases of the port cover the rows of the page in the real app (UI-F-8-01); the `$TS` cases that wait for pieces the page does
//! not expose to the control channel yet stay unported.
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

/// The app whose PATH holds only the fake FFmpeg.
static FOUND: FileSession = OnceLock::new();
/// The app whose PATH holds no program.
static MISSING: FileSession = OnceLock::new();

/// The rows of the old Checklist page, top to bottom (`$TS checklist.tsx` `ROW_TEXT`).
const OLD_ROWS: [&str; 7] = [
    "screen-recording",
    "accessibility",
    "input-monitoring",
    "microphone",
    "camera",
    "ffmpeg",
    "hotkeys",
];

/// An app whose PATH is `folder`.
fn options_with_path(folder: PathBuf) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![(
            "PATH".to_owned(),
            folder
                .canonicalize()
                .expect("the PATH folder exists")
                .to_string_lossy()
                .into_owned(),
        )],
        ..SessionOptions::default()
    }
}

/// The folder of the fake FFmpeg built by `cargo xtask fixtures build-fake-ffmpeg`.
fn fake_ffmpeg_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fake-ffmpeg")
}

/// An empty folder, so the app finds no program on its PATH.
fn empty_folder() -> PathBuf {
    let empty = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/e2e/empty-path");
    std::fs::create_dir_all(&empty).expect("the empty PATH folder");
    empty
}

/// The slugs of the rows the tree draws inside the window, from top to bottom: the status text of a row has bounds (the row itself has
/// none when it takes no click), and a row scrolled out of view has none either.
fn visible_rows(tree: &Value) -> Vec<String> {
    let mut rows: Vec<(f64, String)> = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            let slug = n["id"].as_str()?.strip_prefix("s-checklist-status-")?;
            Some((n["bounds"][1].as_f64()?, slug.to_owned()))
        })
        .collect();
    // The top edge orders the rows
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|r| r.1).collect()
}

/// Opens the Checklist page and returns the slugs of its rows from top to bottom and the status text of the FFmpeg row.
fn checklist_rows(s: &mut Session) -> Result<(Vec<String>, String), String> {
    open_window(s, &APPLICATION)?;
    goto_page(s, &APPLICATION, "checklist")?;
    // The rows come with the page's first read: wait until the last one is in the tree
    let top = wait_for(Duration::from_secs(20), "the Checklist rows", || {
        s.client
            .inspect("settings")
            .ok()
            .filter(|t| node(t, "s-checklist-status-hotkeys").is_some())
    })?;
    // 1. The rows in view at the top of the page
    let mut rows = visible_rows(&top);
    // 2. The window is shorter than the list (a row out of view has no bounds, so `reveal` cannot find it): wheel the page to its
    // end and add the rows that came into view below the first ones. The FFmpeg row comes with the page's first read (owner
    // decision D15 of plan v6 card S1: the start-up read no longer runs `ffmpeg -version`), so the wheel is repeated until the
    // row is in the tree.
    let bottom = wait_for(Duration::from_secs(15), "the FFmpeg row", || {
        s.client
            .call(
                "ui.wheel",
                json!({ "x": 600.0, "y": 400.0, "dy": -2000.0, "viewport": "settings" }),
            )
            .ok()?;
        s.client.settle(Duration::from_secs(5)).ok()?;
        s.client
            .inspect("settings")
            .ok()
            .filter(|t| node(t, "s-checklist-status-ffmpeg").is_some())
    })?;
    // Each row in view after the scroll
    for slug in visible_rows(&bottom) {
        // A row seen in both views keeps its place
        if !rows.contains(&slug) {
            rows.push(slug);
        }
    }
    let status = node(&bottom, "s-checklist-status-ffmpeg")
        .and_then(|n| n["label"].as_str().map(str::to_owned))
        .unwrap_or_default();
    Ok((rows, status))
}

/// Covers: [UI-F-8-01][S-NEW-02][S-SET-01] the Checklist page lists the seven rows of the old page in its order, FFmpeg sixth and
/// Granted when the program is found
#[test]
fn ui_f_8_01_the_checklist_page_lists_seven_rows_with_ffmpeg_sixth() {
    run_test(
        &FOUND,
        &options_with_path(fake_ffmpeg_folder()),
        "checklist_page",
        "found",
        |s| {
            // The rows in order, and the FFmpeg row's status text
            let (rows, ffmpeg) = checklist_rows(s)?;
            assert_eq!(rows, OLD_ROWS);
            assert_eq!(ffmpeg, "Granted");
            Ok(())
        },
    )
    .unwrap();
}

/// Covers: [UI-F-8-01][S-NEW-02] with no FFmpeg on the PATH the row is still there, Not granted
#[test]
fn ui_f_8_01_the_ffmpeg_row_is_not_granted_when_no_program_is_found() {
    run_test(
        &MISSING,
        &options_with_path(empty_folder()),
        "checklist_page",
        "missing",
        |s| {
            // The row is listed even when no program is found
            let (rows, ffmpeg) = checklist_rows(s)?;
            assert_eq!(rows, OLD_ROWS);
            assert_eq!(ffmpeg, "Not granted");
            Ok(())
        },
    )
    .unwrap();
}
