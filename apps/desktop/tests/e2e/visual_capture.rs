//! Port of `$TS` `apps/desktop/e2e/visual-capture.test.ts` (D20): baselines of the capture windows. The region overlay
//! (S-CAP-01) is drawn over the frozen fake display, so light and dark look the same and both baselines are compared.
//! The other windows of the `$TS` file wait for their own cards; they have no test yet and are listed in
//! `E2E-REPORT.md` with their reason.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::json;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use sx_e2e_client::harness::{trigger_job, wait_for, when_idle};
use sx_e2e_client::png::decode_png;
use sx_e2e_client::screens::Theme;
use sx_e2e_client::session::{FileSession, SessionOptions, run_test};
use sx_e2e_client::visual::{Update, compare_baseline};

static APP: FileSession = OnceLock::new();

/// One window on display 2 (which starts at 0,0), in physical virtual-screen pixels.
const FAKE_WINDOWS: &str = r#"{"windows":[
  {"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":200,"height":120}}],
  "active":"101"}"#;

/// The layout of the test: the negative-origin fixture.
#[cfg(not(target_os = "linux"))]
fn layout() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts/negative-origin")
        .canonicalize()
        .expect("the fixture folder exists")
}

/// The layout of the test: display 2 of the negative-origin fixture alone. X11 has no place left of 0, so a window manager moves the
/// overlay of display 1 on top of the one in the picture.
#[cfg(target_os = "linux")]
fn layout() -> PathBuf {
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/negative-origin");
    // Written on each launch under `target/`, so the committed fixtures stay the generated ones
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/e2e/overlay-layout");
    std::fs::create_dir_all(&folder).expect("the layout folder");
    let text = std::fs::read_to_string(fixture.join("layout.json")).expect("the fixture's layout");
    let mut layout: serde_json::Value = serde_json::from_str(&text).expect("the layout is JSON");
    layout["displays"]
        .as_array_mut()
        .expect("a list of displays")
        .retain(|display| display["id"] == "2");
    std::fs::write(folder.join("layout.json"), layout.to_string()).expect("the layout file");
    std::fs::copy(fixture.join("display-2.png"), folder.join("display-2.png")).expect("the display picture");
    folder.canonicalize().expect("the layout folder exists")
}

/// The overlay in the picture: the windows are numbered by the place of their display in the layout.
const OVERLAY: &str = if cfg!(target_os = "linux") {
    "region-overlay-1"
} else {
    "region-overlay-2"
};

/// The app on the layout of the test with the fixed window list.
fn options() -> SessionOptions {
    let layout = layout();
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        env: vec![
            (
                "SHAREX_E2E_FAKE_CAPTURE".to_owned(),
                layout.to_string_lossy().into_owned(),
            ),
            ("SHAREX_E2E_FAKE_WINDOWS".to_owned(), FAKE_WINDOWS.to_owned()),
        ],
        ..SessionOptions::default()
    }
}

/// The overlay's dim, from the spec: `BackgroundDimStrength` defaults to 20, a percentage of black over the frozen screen
/// (`$TS` `settings.ts:525`, `draw.ts` `dimColor`; the original `RegionCaptureOptions.BackgroundDimStrength`).
const DIM_PERCENT: f64 = 20.0;

/// Pixels of the 400 x 300 overlay that show only the dimmed picture: outside the hovered window's frame (20, 30)-(220, 150)
/// and its coordinate label, the magnifier (about x 140-292, y 110-262) and the toolbar (y 208-288).
const DIMMED_ONLY: [(usize, usize); 5] = [(10, 10), (300, 20), (380, 100), (10, 180), (380, 190)];

/// Each channel may differ by this much from the exact product (rounding of the blend).
const DIM_TOLERANCE: i16 = 2;

/// The screenshot's dimmed-only pixels equal the fixture's pixels under the spec's dim, so a baseline that was taken with
/// another dim or colour pipeline cannot pass (the baseline files only prove "same as before").
fn dim_matches_the_spec(shot: &[u8]) -> Result<(), String> {
    let fixture = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/display-layouts/negative-origin/display-2.png"),
    )
    .map_err(|e| e.to_string())?;
    let (fixture, shot) = (decode_png(&fixture)?, decode_png(shot)?);
    // The overlay covers display 2 at scale 1, so a point of the overlay is the same point of the picture
    if (fixture.width(), fixture.height()) != (shot.width(), shot.height()) {
        return Err(format!(
            "the overlay is {}x{}, the fixture {}x{}",
            shot.width(),
            shot.height(),
            fixture.width(),
            fixture.height()
        ));
    }
    let width = fixture.width() as usize;
    let mut wrong = Vec::new();
    // One check per chosen point and colour channel
    for (x, y) in DIMMED_ONLY {
        for channel in 0..3 {
            let at = (y * width + x) * 4 + channel;
            let source = f64::from(fixture.data()[at]);
            // Black at DIM_PERCENT over the picture keeps (100 - DIM_PERCENT) percent of each channel
            let expected = (source * (100.0 - DIM_PERCENT) / 100.0).round() as i16;
            let seen = i16::from(shot.data()[at]);
            // A channel outside the rounding tolerance is reported with both values
            if (seen - expected).abs() > DIM_TOLERANCE {
                wrong.push(format!(
                    "({x}, {y}) channel {channel}: {seen}, the spec's {DIM_PERCENT} % dim gives {expected}"
                ));
            }
        }
    }
    // Every point matched, or all the mismatches are reported together
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "s-cap-01 dim differs from the spec: {}",
            wrong.join("; ")
        ))
    }
}

/// Covers: [D20][S-CAP-01] region capture overlay with the pointer at a fixed point over the fake window
/// The picture is checked against the spec's 20 % dim first (`dim_matches_the_spec`), then against the two baselines.
#[test]
fn s_cap_01_region_capture_overlay() {
    run_test(&APP, &options(), "visual_capture", "region overlay", |s| {
        when_idle(&mut s.client)?;
        let settings = json!({ "UseDefaultAfterCaptureJob": false, "AfterCaptureJob": "SaveImageToFile" });
        trigger_job(&mut s.client, "capture.region", json!({ "settings": settings }))?;
        wait_for(Duration::from_secs(15), "the overlay", || {
            s.client
                .inspect(OVERLAY)
                .ok()
                .filter(|t| t["nodes"].as_array().is_some_and(|n| !n.is_empty()))
        })?;
        // Keys and the first clicks are ignored for 500 ms after the overlay appears
        std::thread::sleep(Duration::from_millis(700));
        // The pointer ends on (121, 91), over the window
        for (x, y) in [(120.0, 90.0), (121.0, 91.0)] {
            s.client
                .call("ui.hover", json!({ "x": x, "y": y, "viewport": OVERLAY }))?;
        }
        std::thread::sleep(Duration::from_millis(500));
        let png = s.client.screenshot(OVERLAY)?;
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/visual");
        let update = Update::from_env(std::env::var("UPDATE_BASELINES").ok().as_deref());
        // The overlay has no theme: both baselines hold the same picture
        let mut failures = Vec::new();
        // The spec's dim first: it is the part of the picture the spec fixes
        if let Err(message) = dim_matches_the_spec(&png) {
            failures.push(message);
        }
        // Both baselines are compared so one failure does not hide the other
        for theme in [Theme::Light, Theme::Dark] {
            // A difference is collected
            if let Some(message) =
                compare_baseline(&root, std::env::consts::OS, "s-cap-01", theme, &png, update)?
            {
                failures.push(message);
            }
        }
        // Close the overlay so the next test starts clean
        let _ = s
            .client
            .call("ui.key", json!({ "key": "Escape", "viewport": OVERLAY }));
        // Fail with every difference at once
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    })
    .unwrap();
}
