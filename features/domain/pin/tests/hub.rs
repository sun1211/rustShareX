//! The pin hub: the logic of `$TS pin-service.ts` (pin, update, move, copy, close, options, the three sources), ported
//! case for case over the real file system and codecs, with the platform fakes only at the OS edge.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use std::sync::Arc;
use sx_capture_math::pin::{PinRect, PinState};
use sx_feature_pin::{PinHub, PinMessage, PinPicture};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{MemoryFileSystem, RecordingClipboard};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;

/// A solid picture of the given size.
fn picture(width: u32, height: u32) -> PinPicture {
    PinPicture::new(width, height, Arc::new(vec![200; (width * height * 4) as usize])).unwrap()
}

/// A real PNG file of the given size.
fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::new(width, height, vec![90; (width * height * 4) as usize]).unwrap();
    sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap()
}

const AREA: PinRect = PinRect {
    x: 0,
    y: 0,
    width: 1000,
    height: 800,
};

/// Covers: [F-PIN-02][F-PIN-03] pins a picture at the default placement with the window sized from the options
#[test]
fn pins_at_the_default_placement_with_the_window_sized_from_the_options() {
    // 200 x 100 picture, defaults: window 224 x 124 at the bottom-right of a 1000 x 800 area
    let hub = PinHub::new();
    let id = hub.pin_picture(picture(200, 100), None);
    hub.place(id, AREA, 1.0);
    assert_eq!(
        hub.bounds(id),
        Some(PinRect {
            x: 1000 - 224 - 10,
            y: 800 - 124 - 10,
            width: 224,
            height: 124
        })
    );
    let entry = hub.entry(id).unwrap();
    assert_eq!(
        entry.state,
        sx_capture_math::pin::initial_pin_state(&hub.options())
    );
}

/// Covers: [F-PIN-02][F-PIN-03] pins over a requested location and refuses an empty or undecodable picture
#[test]
fn pins_over_a_requested_location_and_refuses_empty_or_undecodable_pictures() {
    let hub = PinHub::new();
    // Requested (300, 400): border 2 + shadow 10 earlier
    let id = hub.pin_picture(
        picture(200, 100),
        Some(sx_capture_math::pin::PinPoint { x: 300, y: 400 }),
    );
    hub.place(id, AREA, 1.0);
    let b = hub.bounds(id).unwrap();
    assert_eq!((b.x, b.y), (288, 388));
    // Zero-sized and mismatched buffers are no picture
    assert!(PinPicture::new(0, 5, Arc::new(Vec::new())).is_none());
    assert!(PinPicture::new(2, 2, Arc::new(vec![0; 3])).is_none());
    // Bytes the decoder cannot read give the original's message and pin nothing
    assert_eq!(hub.pin_encoded(&[1, 2, 3], None), Err(PinMessage::UnableToLoad));
    assert_eq!(hub.count(), 1);
}

/// Covers: [F-PIN-02][FS-14-05] update resizes around the centre; moves, copy, close and close all
#[test]
fn update_keeps_the_centre_and_moves_copy_close_work() {
    let hub = PinHub::new();
    let id = hub.pin_picture(
        picture(200, 100),
        Some(sx_capture_math::pin::PinPoint { x: 100, y: 100 }),
    );
    hub.place(id, AREA, 1.0);
    let before = hub.bounds(id).unwrap();
    hub.update(
        id,
        PinState {
            scale: 200,
            opacity: 100,
            minimized: false,
        },
    );
    let after = hub.bounds(id).unwrap();
    assert_eq!((after.width, after.height), (424, 224));
    // The centre stays where it was
    assert_eq!(
        (after.x + after.width / 2, after.y + after.height / 2),
        (before.x + before.width / 2, before.y + before.height / 2)
    );
    hub.move_by(id, 3, -2);
    hub.move_to(id, 10.4, 20.6);
    let moved = hub.bounds(id).unwrap();
    assert_eq!((moved.x, moved.y), (10, 21));
    // The copy is a real PNG of the picture
    let bytes = hub.copy_png(id).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    let other = hub.pin_picture(picture(10, 10), None);
    hub.close(id);
    assert!(hub.entry(id).is_none());
    assert_eq!(hub.count(), 1);
    hub.close_all();
    assert_eq!((hub.count(), hub.entry(other).is_none()), (0, true));
}

/// Covers: [F-PIN-03][F-PIN-05] without keep-centre the top-left stays; saved options apply to that pin and later pins
#[test]
fn saved_options_apply_to_the_pin_and_to_later_pins() {
    // Saved options reach the live pin and the next one
    let hub = PinHub::new();
    let id = hub.pin_picture(
        picture(200, 100),
        Some(sx_capture_math::pin::PinPoint { x: 100, y: 100 }),
    );
    hub.place(id, AREA, 1.0);
    let saved = sx_capture_math::pin::PinSettings {
        keep_center_location: false,
        initial_scale: 150,
        top_most: false,
        ..hub.options()
    };
    let stored = hub.save_options(saved, Some(id));
    let start = hub.bounds(id).unwrap();
    hub.update(
        id,
        PinState {
            scale: 200,
            opacity: 100,
            minimized: false,
        },
    );
    let now = hub.bounds(id).unwrap();
    assert_eq!((now.x, now.y), (start.x, start.y));
    // The stored object holds the new values for the settings file; a later pin starts at 150 %
    assert_eq!(stored["InitialScale"], 150);
    assert_eq!(stored["KeepCenterLocation"], false);
    let next = hub.pin_picture(picture(200, 100), None);
    assert_eq!(hub.entry(next).unwrap().state.scale, 150);
    assert!(!hub.entry(next).unwrap().settings.top_most);
}

/// Covers: [F-PIN-01][F-PIN-02] clipboard: no picture gives the original's message; a picture pins and closes the startup window
#[test]
fn clipboard_without_a_picture_gives_the_message_and_with_one_pins() {
    let hub = PinHub::new();
    let clipboard = RecordingClipboard::new();
    hub.open_startup();
    assert_eq!(hub.pin_clipboard(&clipboard), Err(PinMessage::NoClipboardImage));
    // The failure stays visible in the startup window
    assert_eq!(hub.startup().error, Some(PinMessage::NoClipboardImage));
    clipboard.write_image(&png(20, 10)).unwrap();
    assert!(hub.pin_clipboard(&clipboard).is_ok());
    assert!(!hub.startup().open);
    assert_eq!(hub.count(), 1);
}

/// Covers: [F-PIN-01][F-PIN-02] file: an unreadable file and a good file (the cancelled dialog is a message)
#[test]
fn file_pins_a_good_file_and_reports_a_missing_one() {
    let fs = MemoryFileSystem::new();
    fs.write_atomic(Path::new("/ok.png"), &png(30, 20), false)
        .unwrap();
    let hub = PinHub::new();
    assert_eq!(
        hub.pin_file(&fs, Path::new("/missing.png")),
        Err(PinMessage::UnableToLoad)
    );
    assert!(hub.pin_file(&fs, Path::new("/ok.png")).is_ok());
    assert_eq!(hub.count(), 1);
    // A cancelled dialog is the original's message in the startup window
    hub.open_startup();
    hub.set_startup_error(PinMessage::NoImageSelected);
    assert_eq!(hub.startup().error, Some(PinMessage::NoImageSelected));
}

/// Covers: [F-PIN-01][FS-14-05] screen: the startup window waits during the pick, a pick pins over the region
#[test]
fn screen_pick_pins_over_the_region_and_a_cancel_brings_the_window_back() {
    let hub = PinHub::new();
    hub.open_startup();
    // The pick starts: the startup window steps aside
    hub.begin_region_pick();
    assert!(hub.startup().hidden);
    // Cancelled: the window comes back with the message
    hub.region_pick_cancelled();
    let startup = hub.startup();
    assert_eq!(
        (startup.hidden, startup.error),
        (false, Some(PinMessage::NoRegion))
    );
    // Picked at physical (500, 600) with a factor of 2: the picture lands at (250, 300) DIP
    hub.begin_region_pick();
    let id = hub
        .pin_region(500.0, 600.0, picture(200, 100))
        .unwrap_or_default();
    hub.place(id, AREA, 2.0);
    let b = hub.bounds(id).unwrap();
    assert_eq!((b.x, b.y), (250 - 12, 300 - 12));
    assert!(!hub.startup().open);
}

/// Covers: [F-PIN-02] the region wait is consumed once: a second picked region is not ours
#[test]
fn a_region_is_taken_only_while_a_pick_is_waiting() {
    // A region is accepted only after a pick was requested
    let hub = PinHub::new();
    assert!(hub.pin_region(0.0, 0.0, picture(4, 4)).is_none());
    hub.begin_region_pick();
    assert!(hub.pin_region(0.0, 0.0, picture(4, 4)).is_some());
    assert!(hub.pin_region(0.0, 0.0, picture(4, 4)).is_none());
}

/// Covers: [F-PIN-05] options stored by the settings file are resolved with the clamps
#[test]
fn stored_options_are_resolved_and_clamped() {
    // Stored values are resolved and clamped into their ranges
    let hub = PinHub::new();
    hub.set_options(&serde_json::json!({ "InitialScale": 9000, "Border": false, "Placement": "TopLeft" }));
    let o = hub.options();
    assert_eq!((o.initial_scale, o.border), (500, false));
    assert_eq!(o.placement, sx_capture_math::pin::Placement::TopLeft);
}
