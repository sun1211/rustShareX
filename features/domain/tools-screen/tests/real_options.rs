//! The real adapters of the screen tools report the options the app gives them (FR-41, v4/03 A-4).
//!
//! Spec (`$TS` `screen-color-picker` and `mouse-highlighter` services): both read `ToolsSettings.ScreenColorPickerOptions` and
//! `ToolsSettings.MouseHighlighterOptions` every time they start; a tool that was never given a source uses the original's
//! defaults. The tests run the real adapters over the platform bundle (`Platform::unsupported`), nothing under test is faked.
//! Covers: [F-T-04] [F-T-27]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_feature_tools_screen::polling::HighlighterBackend;
use sx_feature_tools_screen::real::{PlatformMouse, PlatformPickerEnv};
use sx_feature_tools_screen::screen_picker::{PickerEnv, ScreenPickerOptions};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem};
use sx_tools_data::mouse_highlighter::HighlighterOptions;

/// The platform bundle the adapters are built over.
fn platform() -> Platform {
    Platform::unsupported(Arc::new(MemoryFileSystem::new()), Arc::new(FakePaths::new("/p")))
}

/// Options that differ from the defaults in every member the tests look at.
fn other_picker() -> ScreenPickerOptions {
    ScreenPickerOptions {
        format: "#$HEX".to_owned(),
        format_ctrl: "$r255".to_owned(),
        info_text: "$HEX!".to_owned(),
        show_magnifier: false,
    }
}

/// Covers: [F-T-04] the picker environment reports the options its source gives, and the original's defaults without one.
#[test]
fn the_picker_environment_reports_the_options_of_its_source() {
    let platform = platform();
    // No source: the original's defaults
    let plain = PlatformPickerEnv::new(Arc::clone(&platform.clipboard), Box::new(|_| {}));
    assert_eq!(plain.options(), ScreenPickerOptions::default());
    // A source whose answer changes: the environment asks it every time, so a later change is seen
    let current = Arc::new(Mutex::new(other_picker()));
    let source = Arc::clone(&current);
    let env = PlatformPickerEnv::new(Arc::clone(&platform.clipboard), Box::new(|_| {}))
        .with_options(Arc::new(move || source.lock().unwrap().clone()));
    assert_eq!(env.options(), other_picker());
    current.lock().unwrap().format = "$r255".to_owned();
    assert_eq!(env.options().format, "$r255");
}

/// Covers: [F-T-27] the mouse reports the options its source gives, and the original's defaults without one.
#[test]
fn the_mouse_reports_the_options_of_its_source() {
    let platform = platform();
    // No source: the original's defaults
    let plain = PlatformMouse::new(Arc::clone(&platform.hooks), Arc::clone(&platform.displays));
    assert_eq!(plain.options(), HighlighterOptions::default());
    // A source whose answer differs from the defaults
    let other = HighlighterOptions {
        auto_activate: true,
        mode: "Circle".to_owned(),
        radius: 33.0,
        ..HighlighterOptions::default()
    };
    let given = other.clone();
    let mouse = PlatformMouse::new(Arc::clone(&platform.hooks), Arc::clone(&platform.displays))
        .with_options(Arc::new(move || given.clone()));
    assert_eq!(mouse.options(), other);
}
