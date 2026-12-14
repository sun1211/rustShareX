//! The drop window is placed in the work area of the primary display, in UI points (FR-52, v4/03 A-7).
//!
//! Spec (`$TS` = commit `6f1119d1`): `drop-window.ts` `openDropWindow` calls `dropWindowBounds(screen.getPrimaryDisplay()
//! .workArea, settings)`. `DisplayInfo.work_area` is in physical pixels and the window is placed in points, so the area
//! is divided by the display's scale (`crates/platform/src/displays.rs`). The `two-mixed-dpi` fixture (display 1: 0,0
//! 400x300 at 1x, primary; display 2: 400,0 600x400 at 2x) and the `primary-2x` layout written below are the screens.
//! Covers: [F-UI-16] [S-SHELL-11]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sharex_desktop::capture_bridge::MenuTargets;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_feature_tasks::drop_window::DropRect;
use sx_platform::displays::Displays;
use sx_platform::fake::{FixtureScreenCapturer, ScriptedWindowInspector};

/// A fixture folder of the repository.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/display-layouts")
        .join(name)
}

/// The targets over `displays`.
fn targets(displays: Arc<dyn Displays>) -> MenuTargets {
    MenuTargets::new(Arc::new(ScriptedWindowInspector::new()), displays)
}

/// A layout whose primary display is the second one, at 2x, with a 50 pixel menu bar: the first display is 1x.
fn primary_2x_folder() -> PathBuf {
    let source = fixture("two-mixed-dpi");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("drop-work-area-layout");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    // The pictures are shared as they are
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        // Only the pictures are copied, the layout is rewritten below
        if path.extension().is_some_and(|e| e == "png") {
            std::fs::copy(&path, folder.join(path.file_name().unwrap())).unwrap();
        }
    }
    // Swap which display is primary and take 50 physical pixels off the top of the 2x one
    let mut layout: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(source.join("layout.json")).unwrap()).unwrap();
    layout["displays"][0]["isPrimary"] = json!(false);
    layout["displays"][1]["isPrimary"] = json!(true);
    layout["displays"][1]["workArea"] = json!({ "x": 400, "y": 50, "width": 600, "height": 350 });
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    folder
}

/// Spec: the primary display's work area, as it is on a 1x display.
#[test]
fn the_work_area_is_the_primary_displays() {
    let screen = Arc::new(FixtureScreenCapturer::from_folder(&fixture("two-mixed-dpi")).unwrap());
    let area = targets(screen).work_area_source()().unwrap();
    assert_eq!(
        area,
        DropRect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0
        }
    );
}

/// Spec: on a 2x primary display the physical work area is halved into points; the other display is not used.
#[test]
fn a_2x_primary_display_is_measured_in_points() {
    let screen = Arc::new(FixtureScreenCapturer::from_folder(&primary_2x_folder()).unwrap());
    let area = targets(screen).work_area_source()().unwrap();
    // Physical 400,50 600x350 at 2x
    assert_eq!(
        area,
        DropRect {
            x: 200.0,
            y: 25.0,
            width: 300.0,
            height: 175.0
        }
    );
}

/// Failure path: monitors the OS will not list give no work area, so the window stays where the shell opened it.
#[test]
fn unlistable_monitors_give_no_work_area() {
    let none = Arc::new(sx_platform::native::unsupported::Unsupported);
    assert_eq!(targets(none).work_area_source()(), None);
}
