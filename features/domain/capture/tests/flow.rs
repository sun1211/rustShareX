//! The capture flow on the fixture screen: every kind, the common steps around them, the desktop icons, the live
//! overlay and the missing window detection. Ported from `$TS packages/core/test/services/capture-service.test.ts`,
//! `capture-desktop-icons.test.ts`, `capture-live-region.test.ts` and `capture-no-window-detection.test.ts`.
//! The `$TS` two-display layout (1920×1080 and 1280×1024) becomes fixture `two-mixed-dpi`: display "1" is
//! (0,0,400×300, primary) and display "2" is (400,0,600×400); `single` is one 320×200 display.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use serde_json::json;
use std::sync::atomic::Ordering;
use support::{Fail, Opts, Rig, cfg, rect, row, win};
use sx_contracts::cancel::CancelToken;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::image::RgbaImage;
use sx_feature_capture::settings::parse_custom_region;
use sx_feature_capture::{CaptureKind, CaptureOptions, Message, Metadata, Selection};

const TWO: &str = "two-mixed-dpi";

/// The metadata of a window.
fn meta(title: &str, process: &str) -> Metadata {
    Metadata {
        window_title: Some(title.to_owned()),
        process_name: Some(process.to_owned()),
    }
}

/// Covers: [F-CAP-01] [F-CAP-05]
/// Ports: R5-10 capture-service#1
#[test]
fn fullscreen_stitches_every_display_hands_the_picture_on_and_plays_the_capture_sound() {
    let rig = Rig::new(TWO, Opts::default());
    // A foreground window inside the work area.
    rig.desktop(
        vec![win("w", "Editor", rect(100.0, 50.0, 500.0, 300.0), "code")],
        Some("w"),
    );
    let shot = rig.capture(CaptureKind::Fullscreen, &cfg(&[])).shot.unwrap();
    // 1. Both displays are captured without cursor and stitched into one shot covering the union.
    assert_eq!(rig.calls(), ["displays:all"]);
    assert_eq!((shot.image.width, shot.image.height), (1000, 400));
    assert_eq!(shot.bounds, rect(0.0, 0.0, 1000.0, 400.0));
    // 2. The foreground window inside the work area becomes the metadata; the sound played once.
    assert_eq!(shot.metadata, meta("Editor", "code"));
    assert_eq!(rig.sounds(), 1);
    // The stitched picture holds the left display's pixels, then the right one's.
    assert_eq!(
        row(&shot.image, 10, 0, 400),
        row(&rig.frame("1").image, 10, 0, 400)
    );
    assert_eq!(
        row(&shot.image, 10, 400, 600),
        row(&rig.frame("2").image, 10, 0, 600)
    );
}

/// Covers: [F-CAP-05]
/// Ports: R5-10 capture-service#2
#[test]
fn the_cursor_flag_reaches_the_capturer_a_single_display_needs_no_stitching() {
    let rig = Rig::new(TWO, Opts::default());
    let opts = CaptureOptions {
        monitor_index: Some(1),
        ..CaptureOptions::default()
    };
    let shot = rig
        .capture_with(
            CaptureKind::Monitor,
            &cfg(&[("CaptureSettings.ShowCursor", json!(true))]),
            &opts,
        )
        .shot
        .unwrap();
    // The request names display "2" with the cursor; the picture is that frame as it is.
    assert_eq!(rig.calls(), ["displays:2|cursor"]);
    assert_eq!(shot.bounds, rect(400.0, 0.0, 600.0, 400.0));
    assert_eq!(shot.image, rig.frame("2").image);
}

/// Covers: [F-CAP-05]
/// Ports: R5-10 capture-service#3
#[test]
fn monitor_by_index_an_unknown_index_creates_no_task() {
    let rig = Rig::new(TWO, Opts::default());
    let opts = CaptureOptions {
        monitor_index: Some(5),
        ..CaptureOptions::default()
    };
    let outcome = rig.capture_with(CaptureKind::Monitor, &cfg(&[]), &opts);
    // Nothing captured, nothing played, and it is not a failure.
    assert_eq!((outcome.shot, outcome.error, rig.sounds()), (None, None, 0));
}

/// Covers: [F-CAP-08]
/// Ports: R5-10 capture-service#4
#[test]
fn active_monitor_follows_the_cursor_and_falls_back_to_the_primary_display_in_a_gap() {
    // 1. Cursor on the right display.
    let on_right = Rig::new(TWO, Opts::default());
    on_right.cursor_at(500.0, 100.0);
    on_right.capture(CaptureKind::ActiveMonitor, &cfg(&[]));
    assert_eq!(on_right.calls(), ["displays:2"]);
    // 2. Cursor in a gap, and no cursor at all: the primary display.
    let gap = Rig::new(TWO, Opts::default());
    gap.cursor_at(-999.0, -999.0);
    gap.capture(CaptureKind::ActiveMonitor, &cfg(&[]));
    let none = Rig::new(TWO, Opts::default());
    none.capture(CaptureKind::ActiveMonitor, &cfg(&[]));
    assert_eq!(
        (gap.calls(), none.calls()),
        (vec!["displays:1".to_owned()], vec!["displays:1".to_owned()])
    );
}

/// Covers: [F-CAP-01]
/// Ports: R5-10 capture-service#5
#[test]
fn metadata_ignores_explorer_and_windows_sticking_out_of_the_captured_area() {
    // Explorer in front, and a window larger than the screen, both give empty metadata.
    let explorer = Rig::new(TWO, Opts::default());
    explorer.desktop(
        vec![win("e", "Desktop", rect(0.0, 0.0, 100.0, 100.0), "explorer.exe")],
        Some("e"),
    );
    let outside = Rig::new(TWO, Opts::default());
    outside.desktop(
        vec![win("o", "Big", rect(-50.0, 0.0, 5000.0, 100.0), "app")],
        Some("o"),
    );
    let a = explorer.capture(CaptureKind::Fullscreen, &cfg(&[])).shot.unwrap();
    let b = outside.capture(CaptureKind::Fullscreen, &cfg(&[])).shot.unwrap();
    assert_eq!(
        (a.metadata, b.metadata),
        (Metadata::default(), Metadata::default())
    );
}

/// Covers: [F-CAP-07] [F-CAP-08]
/// Ports: R5-10 capture-service#6
#[test]
fn active_window_captures_the_foreground_window_with_its_title_and_process() {
    let rig = Rig::new(TWO, Opts::default());
    rig.desktop(
        vec![win("w1", "Notes", rect(10.0, 10.0, 300.0, 200.0), "notes")],
        Some("w1"),
    );
    let shot = rig.capture(CaptureKind::ActiveWindow, &cfg(&[])).shot.unwrap();
    assert_eq!(rig.calls(), ["window:w1"]);
    assert_eq!(shot.metadata, meta("Notes", "notes"));
    // The picture is the window's rectangle.
    assert_eq!((shot.image.width, shot.image.height), (300, 200));
}

/// Covers: [F-CAP-07]
/// Ports: R5-10 capture-service#7
#[test]
fn no_foreground_window_means_no_task() {
    let rig = Rig::new(TWO, Opts::default());
    assert_eq!(rig.capture(CaptureKind::ActiveWindow, &cfg(&[])).shot, None);
}

/// Covers: [F-CAP-07]
/// Ports: R5-10 capture-service#8
#[test]
fn a_window_picked_from_the_menu_is_captured_as_given() {
    // The window exists on the desktop and is handed over as picked.
    let rig = Rig::new(TWO, Opts::default());
    let picked = win("w9", "Picked", rect(0.0, 0.0, 10.0, 10.0), "app");
    rig.desktop(vec![picked.clone()], None);
    let opts = CaptureOptions {
        window: Some(picked),
        ..CaptureOptions::default()
    };
    rig.capture_with(CaptureKind::Window, &cfg(&[]), &opts);
    assert_eq!(rig.calls(), ["window:w9"]);
}

/// Covers: [F-CAP-11] [F-CAP-07]
/// Ports: R5-10 capture-service#9
#[test]
fn custom_window_finds_the_title_not_found_shows_the_original_message_and_creates_no_task() {
    // 1. The title matches one window.
    let rig = Rig::new(TWO, Opts::default());
    let list = vec![
        win("a", "Other", rect(0.0, 0.0, 1.0, 1.0), "app"),
        win("b", "My Title", rect(0.0, 0.0, 1.0, 1.0), "app"),
    ];
    rig.desktop(list, None);
    rig.capture(
        CaptureKind::CustomWindow,
        &cfg(&[("CaptureSettings.CaptureCustomWindow", json!("My Title"))]),
    );
    assert_eq!(rig.calls(), ["window:b"]);
    // 2. An unknown title shows the message and creates no task.
    let missing = Rig::new(TWO, Opts::default());
    missing.desktop(vec![win("a", "Other", rect(0.0, 0.0, 1.0, 1.0), "app")], None);
    let outcome = missing.capture(
        CaptureKind::CustomWindow,
        &cfg(&[("CaptureSettings.CaptureCustomWindow", json!("Nope"))]),
    );
    assert_eq!(
        (outcome.shot, missing.messages()),
        (None, vec![Message::WindowNotFound])
    );
    // 3. No title configured is the same as not found.
    let empty = Rig::new(TWO, Opts::default());
    assert_eq!(empty.capture(CaptureKind::CustomWindow, &cfg(&[])).shot, None);
    assert_eq!(empty.messages(), [Message::WindowNotFound]);
}

/// Covers: [F-CAP-07]
/// Ports: R5-10 capture-service#10
#[test]
fn transparent_capture_is_requested_only_when_set_supported_and_not_the_client_area() {
    // Each case: (transparent, client area, platform supports it) and what the capturer was asked for.
    let cases = [
        (true, false, true, true),
        (true, true, true, false),
        (false, false, true, false),
        (true, false, false, false),
    ];
    // One capture per combination of the three switches.
    for (transparent, client, supported, expected) in cases {
        let rig = Rig::new(TWO, Opts::default());
        rig.desktop(vec![win("w", "T", rect(0.0, 0.0, 10.0, 10.0), "app")], Some("w"));
        rig.spy.transparent.store(supported, Ordering::Release);
        rig.capture(
            CaptureKind::ActiveWindow,
            &cfg(&[
                ("CaptureSettings.CaptureTransparent", json!(transparent)),
                ("CaptureSettings.CaptureClientArea", json!(client)),
            ]),
        );
        let request = rig.spy.inner.window_requests().pop().unwrap();
        assert_eq!(
            (request.transparent, request.client_area_only),
            (expected, client),
            "transparent={transparent} client={client} supported={supported}"
        );
    }
}

/// Covers: [F-CAP-07]
/// Ports: R5-10 capture-service#11
#[test]
fn a_minimized_window_is_restored_and_given_250_ms_a_background_window_is_activated_with_100_ms() {
    // 1. A minimised window is restored (250 ms), even when it counts as foreground.
    let minimized = Rig::new(
        TWO,
        Opts {
            activator: Some(true),
            ..Opts::default()
        },
    );
    let mut m = win("m", "Min", rect(0.0, 0.0, 1.0, 1.0), "app");
    m.is_minimized = true;
    minimized.desktop(vec![m.clone()], None);
    minimized.capture_with(
        CaptureKind::Window,
        &cfg(&[]),
        &CaptureOptions {
            window: Some(m),
            ..CaptureOptions::default()
        },
    );
    // 2. A background window is activated (100 ms).
    let background = Rig::new(
        TWO,
        Opts {
            activator: Some(false),
            ..Opts::default()
        },
    );
    let b = win("b", "Back", rect(0.0, 0.0, 1.0, 1.0), "app");
    background.desktop(vec![b.clone()], None);
    background.capture_with(
        CaptureKind::Window,
        &cfg(&[]),
        &CaptureOptions {
            window: Some(b),
            ..CaptureOptions::default()
        },
    );
    assert_eq!(minimized.activator.activated.lock().unwrap().clone(), ["m"]);
    assert_eq!(background.activator.activated.lock().unwrap().clone(), ["b"]);
    assert_eq!((minimized.sleeps(), background.sleeps()), (vec![250], vec![100]));
    // 3. A foreground window is left alone: no activation, no wait.
    let front = Rig::new(
        TWO,
        Opts {
            activator: Some(true),
            ..Opts::default()
        },
    );
    let f = win("f", "Front", rect(0.0, 0.0, 1.0, 1.0), "app");
    front.desktop(vec![f.clone()], None);
    front.capture_with(
        CaptureKind::Window,
        &cfg(&[]),
        &CaptureOptions {
            window: Some(f),
            ..CaptureOptions::default()
        },
    );
    assert_eq!(
        (front.activator.activated.lock().unwrap().len(), front.sleeps()),
        (0, vec![])
    );
}

/// Covers: [F-CAP-09] [F-CAP-10]
/// Ports: R5-10 capture-service#12
#[test]
fn region_freezes_the_screen_without_cursor_crops_the_selection_and_records_the_window_under_it() {
    let rig = Rig::new(TWO, Opts::default());
    rig.desktop(
        vec![win("w", "Browser", rect(50.0, 50.0, 800.0, 600.0), "chrome")],
        None,
    );
    rig.pick(rect(100.0, 100.0, 400.0, 300.0));
    let shot = rig.capture(CaptureKind::Region, &cfg(&[])).shot.unwrap();
    // The overlay is asked for a rectangle with annotation, after `prepare`; the freeze has no cursor.
    assert_eq!(rig.calls(), ["displays:all"]);
    assert_eq!(*rig.selector.requests.lock().unwrap(), [(true, false, true)]);
    assert_eq!(*rig.selector.prepared.lock().unwrap(), 1);
    // The crop is the selection, with the window under its centre as metadata, and it becomes the last region.
    assert_eq!(
        (shot.image.width, shot.image.height, shot.bounds),
        (400, 300, rect(100.0, 100.0, 400.0, 300.0))
    );
    assert_eq!(
        row(&shot.image, 0, 0, 300),
        row(&rig.frame("1").image, 100, 100, 300)
    );
    assert_eq!(shot.metadata, meta("Browser", "chrome"));
    assert_eq!(rig.flow.last_region(), Some(rect(100.0, 100.0, 400.0, 300.0)));
}

/// Covers: [F-RGN-02] [F-CAP-10]
/// Ports: R5-10 capture-service#13
#[test]
fn show_cursor_freezes_the_region_overlay_frames_with_the_cursor_so_the_overlay_and_the_crop_show_it() {
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(100.0, 100.0, 400.0, 300.0));
    rig.capture(
        CaptureKind::Region,
        &cfg(&[("CaptureSettings.ShowCursor", json!(true))]),
    );
    assert_eq!(rig.calls(), ["displays:all|cursor"]);
}

/// Covers: [F-CAP-10]
/// Ports: R5-10 capture-service#14
#[test]
fn region_shot_returns_the_picked_pixels_without_starting_a_task_hides_the_main_window_around_the_pick_and_restores_it()
 {
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(100.0, 100.0, 400.0, 300.0));
    let (image, bounds) = rig.flow.region_shot(&cfg(&[]), &CancelToken::default()).unwrap();
    // The pick is the selection; the window hid, the screen settled for 250 ms, the window came back, no sound.
    assert_eq!(
        (image.width, image.height, bounds),
        (400, 300, rect(100.0, 100.0, 400.0, 300.0))
    );
    assert_eq!(
        (rig.events(), rig.sleeps(), rig.sounds()),
        (
            vec!["hide".to_owned(), "capture".into(), "restore".into()],
            vec![250],
            0
        )
    );
    // Cancelling the overlay gives no picture and still restores the window.
    let cancelled = Rig::new(TWO, Opts::default());
    assert!(
        cancelled
            .flow
            .region_shot(&cfg(&[]), &CancelToken::default())
            .is_none()
    );
    assert_eq!(cancelled.events(), ["hide", "capture", "restore"]);
    // A failing grab (permission) also ends without a pin and restores the window.
    let denied = Rig::new(TWO, Opts::default());
    *denied.spy.fail.lock().unwrap() = Fail::Permission;
    assert!(
        denied
            .flow
            .region_shot(&cfg(&[]), &CancelToken::default())
            .is_none()
    );
    assert_eq!(denied.events(), ["hide", "capture", "restore"]);
}

/// Covers: [F-CAP-10]
/// Ports: R5-10 capture-service#15
#[test]
fn a_selection_that_names_a_window_uses_that_windows_metadata() {
    // Two windows: one in front and the one the selection names.
    let rig = Rig::new(TWO, Opts::default());
    rig.desktop(
        vec![
            win("y", "Front", rect(0.0, 0.0, 500.0, 500.0), "app"),
            win("x", "Chosen", rect(0.0, 0.0, 100.0, 100.0), "p"),
        ],
        None,
    );
    *rig.selector.selection.lock().unwrap() = Some(Selection {
        rect: rect(0.0, 0.0, 100.0, 100.0),
        window_id: Some("x".into()),
        annotated: None,
    });
    let shot = rig.capture(CaptureKind::Region, &cfg(&[])).shot.unwrap();
    assert_eq!(shot.metadata, meta("Chosen", "p"));
}

/// Covers: [F7-02]
/// The overlay's windows are asked for when the grab starts, not when it ends: the grab takes 200 ms here and the request
/// to open the windows is logged before the grab began, so their creation overlaps it.
#[test]
fn the_overlay_window_is_requested_before_the_grab_ends() {
    let rig = Rig::new(TWO, Opts::default());
    *rig.spy.grab_time.lock().unwrap() = std::time::Duration::from_millis(200);
    rig.pick(rect(100.0, 100.0, 400.0, 300.0));
    let shot = rig.capture(CaptureKind::Region, &cfg(&[])).shot;
    let order = rig.order();
    // An entry that is missing fails the test: it never counts as "late"
    let at = |what: &str| {
        order
            .iter()
            .position(|e| e == what)
            .unwrap_or_else(|| panic!("{what} is not in {order:?}"))
    };
    // One window per grabbed display (the two displays of the layout), asked for before the grab began and so before it ended
    assert!(at("overlay-open:1,2") < at("capture"), "{order:?}");
    assert!(at("capture") < at("grabbed"), "{order:?}");
    // A grab that worked leaves the windows to the selection: nothing closes them here
    assert!(!order.iter().any(|e| e == "overlay-close"), "{order:?}");
    assert!(shot.is_some());
}

/// Covers: [F7-02]
/// The overlay's windows follow the displays that are grabbed: the one display under the cursor of an ActiveMonitorMode
/// capture gets one window, named as the selector names the frames of the grab (from 1).
#[test]
fn the_overlay_opens_one_window_for_the_one_display_of_active_monitor_mode() {
    let rig = Rig::new(TWO, Opts::default());
    // The cursor is on the right display, so only that one is grabbed
    rig.cursor_at(500.0, 5.0);
    rig.pick(rect(450.0, 5.0, 50.0, 50.0));
    let settings = cfg(&[(
        "CaptureSettings.RegionCaptureOptions",
        json!({ "ActiveMonitorMode": true }),
    )]);
    rig.capture(CaptureKind::Region, &settings);
    let order = rig.order();
    // One window, named 1 as the frames of the grab are, and not the two of the whole screen
    assert!(order.iter().any(|e| e == "overlay-open:1"), "{order:?}");
    assert!(!order.iter().any(|e| e == "overlay-open:1,2"), "{order:?}");
}

/// Covers: [F7-02]
/// A grab that fails (here the screen recording permission) closes the windows that were asked for, and the capture ends
/// as it did before: the permission message, no capture, no overlay question.
#[test]
fn a_failed_grab_closes_the_overlay() {
    let rig = Rig::new(TWO, Opts::default());
    *rig.spy.fail.lock().unwrap() = Fail::Permission;
    let outcome = rig.capture(CaptureKind::Region, &cfg(&[]));
    let order = rig.order();
    // An entry that is missing fails the test: it never counts as "late"
    let at = |what: &str| {
        order
            .iter()
            .position(|e| e == what)
            .unwrap_or_else(|| panic!("{what} is not in {order:?}"))
    };
    // Opened, then the grab failed, then closed
    assert!(
        at("overlay-open:1,2") < at("grabbed") && at("grabbed") < at("overlay-close"),
        "{order:?}"
    );
    // The error path is the one of before: the permission error, the message, and the overlay never asked to select
    assert_eq!(
        (
            outcome.shot,
            outcome.error,
            rig.messages(),
            rig.selector.requests.lock().unwrap().len()
        ),
        (
            None,
            Some("error.capture.permission"),
            vec![Message::PermissionNeeded("screen recording".into())],
            0
        )
    );
}

/// Covers: [F-CAP-10] [F-CAP-05]
/// Ports: R5-10 capture-service#16
#[test]
fn cancelling_the_overlay_ends_the_capture_no_task_no_sound_last_region_unchanged() {
    let rig = Rig::new(TWO, Opts::default());
    let outcome = rig.capture(CaptureKind::Region, &cfg(&[]));
    assert_eq!(
        (outcome.shot, outcome.error, rig.sounds(), rig.flow.last_region()),
        (None, None, 0, None)
    );
}

/// Covers: [F-CAP-10]
/// Ports: R5-10 capture-service#17
#[test]
fn an_annotated_selection_is_used_as_is_and_removes_annotate_image_from_the_run() {
    let rig = Rig::new(TWO, Opts::default());
    let annotated = RgbaImage {
        width: 10,
        height: 10,
        data: vec![9u8; 400].into(),
    };
    *rig.selector.selection.lock().unwrap() = Some(Selection {
        rect: rect(0.0, 0.0, 10.0, 10.0),
        window_id: None,
        annotated: Some(annotated.clone()),
    });
    let shot = rig
        .capture(
            CaptureKind::Region,
            &cfg(&[("AfterCaptureJob", json!("SaveImageToFile, AnnotateImage"))]),
        )
        .shot
        .unwrap();
    // The overlay's picture is the shot; the editor is not offered again.
    assert_eq!(shot.image, annotated);
    assert_eq!(
        (shot.allow_annotation, shot.after_capture),
        (false, AfterCaptureTasks::SAVE_IMAGE_TO_FILE)
    );
}

/// Covers: [F-CAP-10]
/// Ports: R5-10 capture-service#18
#[test]
fn region_capture_disable_annotation_turns_annotations_off_in_the_overlay_request() {
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(0.0, 0.0, 10.0, 10.0));
    rig.capture(
        CaptureKind::Region,
        &cfg(&[("AdvancedSettings.RegionCaptureDisableAnnotation", json!(true))]),
    );
    assert!(!rig.selector.requests.lock().unwrap()[0].0);
}

/// Covers: [F-CAP-10]
/// Ports: R5-10 capture-service#19
#[test]
fn active_monitor_mode_freezes_only_the_display_under_the_cursor() {
    // The cursor is on the right display, so only that frame is grabbed.
    let rig = Rig::new(TWO, Opts::default());
    rig.cursor_at(500.0, 5.0);
    rig.pick(rect(450.0, 5.0, 50.0, 50.0));
    rig.capture(
        CaptureKind::Region,
        &cfg(&[(
            "CaptureSettings.RegionCaptureOptions",
            json!({ "ActiveMonitorMode": true }),
        )]),
    );
    assert_eq!(rig.calls(), ["displays:2"]);
}

/// Covers: [F-CAP-13]
/// Ports: R5-10 capture-service#20
#[test]
fn last_region_the_first_call_opens_the_overlay_the_second_captures_the_same_rectangle_without_it() {
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(20.0, 30.0, 200.0, 100.0));
    let first = rig.capture(CaptureKind::LastRegion, &cfg(&[])).shot.unwrap();
    let second = rig.capture(CaptureKind::LastRegion, &cfg(&[])).shot.unwrap();
    // One overlay request; the second grab is of the display under the rectangle only.
    assert_eq!(rig.selector.requests.lock().unwrap().len(), 1);
    assert_eq!(rig.calls(), ["displays:all", "displays:1"]);
    assert_eq!(
        (first.bounds, second.bounds),
        (rect(20.0, 30.0, 200.0, 100.0), rect(20.0, 30.0, 200.0, 100.0))
    );
    // The repeat has no window metadata.
    assert_eq!(second.metadata, Metadata::default());
}

/// Covers: [F-CAP-12]
/// Ports: R5-10 capture-service#21
#[test]
fn custom_region_crops_the_configured_rectangle_clamped_to_the_screen_none_configured_or_off_screen_gives_no_task()
 {
    // 1. The rectangle is clamped to the virtual screen (0,0,1000×400).
    let rig = Rig::new(TWO, Opts::default());
    let region = json!({ "X": 900, "Y": 300, "Width": 300, "Height": 300 });
    let shot = rig
        .capture(
            CaptureKind::CustomRegion,
            &cfg(&[("CaptureSettings.CaptureCustomRegion", region)]),
        )
        .shot
        .unwrap();
    assert_eq!(shot.bounds, rect(900.0, 300.0, 100.0, 100.0));
    assert_eq!((shot.image.width, shot.image.height), (100, 100));
    // 2. A missing or off-screen region creates no task.
    let none = Rig::new(TWO, Opts::default());
    let far = json!({ "X": 9000, "Y": 9000, "Width": 10, "Height": 10 });
    assert!(none.capture(CaptureKind::CustomRegion, &cfg(&[])).shot.is_none());
    assert!(
        none.capture(
            CaptureKind::CustomRegion,
            &cfg(&[("CaptureSettings.CaptureCustomRegion", far)])
        )
        .shot
        .is_none()
    );
    // 3. The stored shapes: .NET names, lower-case names, an empty rectangle and junk.
    assert_eq!(
        parse_custom_region(&json!({ "x": 1, "y": 2, "width": 3, "height": 4 })),
        Some(rect(1.0, 2.0, 3.0, 4.0))
    );
    assert_eq!(
        parse_custom_region(&json!({ "X": 1, "Y": 2, "Width": 0, "Height": 4 })),
        None
    );
    assert_eq!(
        (
            parse_custom_region(&json!("x")),
            parse_custom_region(&json!(null))
        ),
        (None, None)
    );
}

/// Covers: [F-CAP-02] [F-CAP-04]
/// Ports: R5-10 capture-service#22
#[test]
fn closes_the_toast_waits_the_delay_hides_the_main_window_for_250_ms_and_restores_it_afterwards() {
    // The settings ask for a 2.5 s delay and the toast closing; the capture comes from the main window.
    let rig = Rig::new(TWO, Opts::default());
    let s = cfg(&[
        ("CaptureSettings.ScreenshotDelay", json!(2.5)),
        ("GeneralSettings.ToastWindowAutoHide", json!(true)),
    ]);
    rig.capture_with(
        CaptureKind::Fullscreen,
        &s,
        &CaptureOptions {
            auto_hide_form: true,
            ..CaptureOptions::default()
        },
    );
    assert_eq!(rig.events(), ["close-toast", "hide", "capture", "restore"]);
    assert_eq!(rig.sleeps(), [2500, 250]);
}

/// Covers: [F-CAP-04]
/// Ports: R5-10 capture-service#23
#[test]
fn the_tray_path_leaves_the_window_alone_capturing_the_main_window_itself_never_hides_it() {
    // 1. Tray capture without auto-hide hides nothing.
    let toast_off = cfg(&[("GeneralSettings.ToastWindowAutoHide", json!(false))]);
    let tray = Rig::new(TWO, Opts::default());
    tray.capture(CaptureKind::Fullscreen, &toast_off);
    // 2. The main window as the target is never hidden.
    let own = Rig::new(TWO, Opts::default());
    let me = win("me", "ShareX", rect(0.0, 0.0, 1.0, 1.0), "sharex");
    own.desktop(vec![me.clone()], None);
    own.shell.own.store(true, Ordering::Release);
    own.capture_with(
        CaptureKind::Window,
        &toast_off,
        &CaptureOptions {
            auto_hide_form: true,
            window: Some(me),
            ..CaptureOptions::default()
        },
    );
    assert_eq!(
        (tray.events(), own.events()),
        (vec!["capture".to_owned()], Vec::<String>::new())
    );
    assert_eq!(own.calls(), ["window:me"]);
}

/// Covers: [F-CAP-04]
/// Ports: R5-10 capture-service#24
#[test]
fn the_window_comes_back_even_when_the_capture_fails_and_a_permission_error_informs_the_user() {
    let rig = Rig::new(TWO, Opts::default());
    *rig.spy.fail.lock().unwrap() = Fail::Permission;
    let outcome = rig.capture_with(
        CaptureKind::Fullscreen,
        &cfg(&[("GeneralSettings.ToastWindowAutoHide", json!(false))]),
        &CaptureOptions {
            auto_hide_form: true,
            ..CaptureOptions::default()
        },
    );
    // The message says what is missing and points at the Checklist.
    assert_eq!(rig.events(), ["hide", "capture", "restore"]);
    assert_eq!(
        rig.messages(),
        [Message::PermissionNeeded("screen recording".into())]
    );
    assert_eq!(
        (outcome.shot, outcome.error),
        (None, Some("error.capture.permission"))
    );
    // Another failure has its own message (it had none before the owner review of 2026-12-28, #14).
    let other = Rig::new(TWO, Opts::default());
    *other.spy.fail.lock().unwrap() = Fail::Other;
    let outcome = other.capture(CaptureKind::Fullscreen, &cfg(&[]));
    assert_eq!(
        (outcome.shot, outcome.error, other.messages()),
        (None, Some("error.capture"), vec![Message::CaptureFailed])
    );
}

/// Covers: [F-CAP-05]
/// Ports: R5-10 capture-service#25
#[test]
fn the_sound_is_optional() {
    let rig = Rig::new(TWO, Opts::default());
    rig.capture(
        CaptureKind::Fullscreen,
        &cfg(&[("GeneralSettings.PlaySoundAfterCapture", json!(false))]),
    );
    assert_eq!(rig.sounds(), 0);
}

/// Covers: [FS-05-05]
/// Ports: R5-10 capture-service#26
#[test]
fn image_effect_only_region_capture_drops_add_image_effects_for_non_region_kinds_and_keeps_it_for_regions() {
    // The same flags on three runs: a non-region kind, a region, and no restriction.
    // The restriction only affects kinds that are not regions.
    let flags = ("AfterCaptureJob", json!("SaveImageToFile, AddImageEffects"));
    let only = ("ImageSettings.ImageEffectOnlyRegionCapture", json!(true));
    let both = AfterCaptureTasks::ADD_IMAGE_EFFECTS | AfterCaptureTasks::SAVE_IMAGE_TO_FILE;
    let full = Rig::new(TWO, Opts::default());
    let a = full
        .capture(CaptureKind::Fullscreen, &cfg(&[only.clone(), flags.clone()]))
        .shot
        .unwrap();
    let region = Rig::new(TWO, Opts::default());
    region.pick(rect(0.0, 0.0, 50.0, 50.0));
    let b = region
        .capture(CaptureKind::Region, &cfg(&[only, flags.clone()]))
        .shot
        .unwrap();
    let without = Rig::new(TWO, Opts::default());
    let c = without
        .capture(CaptureKind::Fullscreen, &cfg(&[flags]))
        .shot
        .unwrap();
    assert_eq!(
        (a.after_capture, b.after_capture, c.after_capture),
        (AfterCaptureTasks::SAVE_IMAGE_TO_FILE, both, both)
    );
}

/// Covers: [F-CAP-06]
/// Ports: R5-10 capture-service#28
#[test]
fn a_region_on_one_display_crops_that_frame_without_stitching() {
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(450.0, 5.0, 50.0, 40.0));
    let shot = rig.capture(CaptureKind::Region, &cfg(&[])).shot.unwrap();
    // Pixels of the right display only: 50 × 40 from its column 50, row 5.
    let right = rig.frame("2").image;
    assert_eq!(
        (shot.image.width, shot.image.height, shot.bounds),
        (50, 40, rect(450.0, 5.0, 50.0, 40.0))
    );
    // Every row of the crop equals the same row of the right display.
    for r in 0..40 {
        assert_eq!(row(&shot.image, r, 0, 50), row(&right, 5 + r, 50, 50), "row {r}");
    }
}

/// Covers: [F-CAP-06]
/// Ports: R5-10 capture-service#29
#[test]
fn a_region_across_two_displays_joins_just_those_frames_locally_left_pixels_then_right() {
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(380.0, 0.0, 40.0, 2.0));
    let shot = rig.capture(CaptureKind::Region, &cfg(&[])).shot.unwrap();
    // Row 0: 20 pixels from the left display's last columns, then 20 from the right display's first ones.
    let (left, right) = (rig.frame("1").image, rig.frame("2").image);
    let mut expected = row(&left, 0, 380, 20);
    expected.extend(row(&right, 0, 0, 20));
    assert_eq!(row(&shot.image, 0, 0, 40), expected);
}

/// Covers: [F-CAP-06] [F-CAP-12] [F-CAP-13]
/// Ports: R5-10 capture-service#30
#[test]
fn custom_and_last_regions_grab_only_the_displays_under_the_rectangle() {
    // 1. A custom region on the right display; 2. the last region (picked once on the left display) grabs only that.
    let rig = Rig::new(TWO, Opts::default());
    rig.pick(rect(10.0, 10.0, 20.0, 20.0));
    let region = json!({ "X": 450, "Y": 10, "Width": 30, "Height": 30 });
    rig.capture(
        CaptureKind::CustomRegion,
        &cfg(&[("CaptureSettings.CaptureCustomRegion", region)]),
    );
    rig.capture(CaptureKind::LastRegion, &cfg(&[]));
    rig.capture(CaptureKind::LastRegion, &cfg(&[]));
    assert_eq!(rig.calls(), ["displays:2", "displays:all", "displays:1"]);
}

/// Covers: [F-CAP-01]
#[test]
fn every_kind_runs_through_the_same_flow_and_hands_over_its_kind() {
    // Each kind that needs nothing else produces a shot of its own kind.
    let rig = Rig::new(TWO, Opts::default());
    rig.desktop(vec![win("w", "A", rect(0.0, 0.0, 10.0, 10.0), "app")], Some("w"));
    rig.pick(rect(0.0, 0.0, 50.0, 50.0));
    // The kinds that need nothing else than the fixtures.
    for kind in [
        CaptureKind::Fullscreen,
        CaptureKind::ActiveWindow,
        CaptureKind::Region,
        CaptureKind::LastRegion,
    ] {
        let shot = rig.capture(kind, &cfg(&[])).shot.unwrap();
        assert_eq!(shot.kind, kind);
    }
}

/// Covers: [F-CAP-03]
/// Ports: R5-10 capture-desktop-icons#1
#[test]
fn hides_the_icons_waits_250_ms_once_captures_then_shows_them_again_before_the_main_window() {
    // The option is on, icons are visible, the capture comes from the main window (auto-hide).
    let rig = Rig::new(
        "single",
        Opts {
            icons: Some(true),
            ..Opts::default()
        },
    );
    let s = cfg(&[
        ("CaptureSettings.CaptureAutoHideDesktopIcons", json!(true)),
        ("GeneralSettings.ToastWindowAutoHide", json!(false)),
    ]);
    let outcome = rig.capture_with(
        CaptureKind::Fullscreen,
        &s,
        &CaptureOptions {
            auto_hide_form: true,
            ..CaptureOptions::default()
        },
    );
    // Icons hide first, the main window second; both come back after the capture, icons first (original order).
    assert_eq!(
        rig.events(),
        ["icons-hidden", "hide", "capture", "icons-shown", "restore"]
    );
    // One settle wait for everything that was hidden.
    assert_eq!(rig.sleeps(), [250]);
    assert!(outcome.shot.is_some() && rig.icons.visible.load(Ordering::Acquire));
}

/// Covers: [F-CAP-03]
/// Ports: R5-10 capture-desktop-icons#2
#[test]
fn leaves_the_icons_alone_when_the_option_is_off_when_they_are_already_hidden_or_when_a_fullscreen_app_is_in_front()
 {
    let on = cfg(&[
        ("CaptureSettings.CaptureAutoHideDesktopIcons", json!(true)),
        ("GeneralSettings.ToastWindowAutoHide", json!(false)),
    ]);
    // 1. Option off: no icon calls and no settle wait.
    let off = Rig::new(
        "single",
        Opts {
            icons: Some(true),
            ..Opts::default()
        },
    );
    off.capture(
        CaptureKind::Fullscreen,
        &cfg(&[("GeneralSettings.ToastWindowAutoHide", json!(false))]),
    );
    assert_eq!((off.events(), off.sleeps()), (vec!["capture".to_owned()], vec![]));
    // 2. The user already hid the icons: they stay hidden after the capture.
    let hidden = Rig::new(
        "single",
        Opts {
            icons: Some(false),
            ..Opts::default()
        },
    );
    hidden.capture(CaptureKind::Fullscreen, &on);
    assert_eq!(
        (hidden.events(), hidden.icons.visible.load(Ordering::Acquire)),
        (vec!["capture".to_owned()], false)
    );
    // 3. A fullscreen app in front: the desktop is not visible, nothing is toggled.
    let fullscreen = Rig::new(
        "single",
        Opts {
            icons: Some(true),
            ..Opts::default()
        },
    );
    fullscreen.windows.inner.set_fullscreen(true);
    fullscreen.capture(CaptureKind::Fullscreen, &on);
    assert_eq!(fullscreen.events(), ["capture"]);
}

/// Covers: [F-CAP-03]
/// Ports: R5-10 capture-desktop-icons#3
#[test]
fn shows_the_icons_again_when_the_capture_fails_and_does_nothing_on_an_os_without_icon_control() {
    let on = cfg(&[
        ("CaptureSettings.CaptureAutoHideDesktopIcons", json!(true)),
        ("GeneralSettings.ToastWindowAutoHide", json!(false)),
    ]);
    // 1. The capture fails: no task, but the icons are restored.
    let failing = Rig::new(
        "single",
        Opts {
            icons: Some(true),
            ..Opts::default()
        },
    );
    *failing.spy.fail.lock().unwrap() = Fail::Other;
    let outcome = failing.capture(CaptureKind::Fullscreen, &on);
    assert_eq!(
        (failing.events(), outcome.shot),
        (
            vec!["icons-hidden".to_owned(), "capture".into(), "icons-shown".into()],
            None
        )
    );
    // 2. No icon control (macOS, Linux): the option is inert.
    let none = Rig::new("single", Opts::default());
    none.capture(CaptureKind::Fullscreen, &on);
    assert_eq!(
        (none.events(), none.sleeps()),
        (vec!["capture".to_owned()], vec![])
    );
}

/// Covers: [F-RGN-01]
/// Ports: R5-10 capture-live-region#1
#[test]
fn asks_for_a_live_overlay_without_annotation_then_grabs_the_screen_again_once_the_overlay_is_gone() {
    let rig = Rig::new("single", Opts::default());
    rig.selector.live.store(true, Ordering::Release);
    rig.pick(rect(10.0, 20.0, 100.0, 50.0));
    let outcome = rig.capture(CaptureKind::Region, &cfg(&[]));
    // 1. The request is live and has no annotation tools (there is no frozen picture to draw on).
    assert_eq!(*rig.selector.requests.lock().unwrap(), [(false, true, true)]);
    // 2. One grab before the overlay and one after it, of the display the selection touches, with the short wait.
    assert_eq!(rig.calls(), ["displays:all", "displays:1"]);
    assert_eq!(rig.sleeps(), [100]);
    assert!(outcome.shot.is_some());
}

/// Covers: [F-RGN-01]
/// Ports: R5-10 capture-live-region#2
#[test]
fn keeps_the_frozen_flow_when_the_selector_is_not_live() {
    let rig = Rig::new("single", Opts::default());
    rig.pick(rect(10.0, 20.0, 100.0, 50.0));
    let outcome = rig.capture(CaptureKind::Region, &cfg(&[]));
    // One grab only, taken before the overlay; the request is the usual one.
    assert_eq!(
        (rig.calls().len(), rig.selector.requests.lock().unwrap()[0].1),
        (1, false)
    );
    assert!(outcome.shot.is_some());
}

/// Covers: [F-RGN-01]
/// Ports: R5-10 capture-live-region#3
#[test]
fn looks_up_the_window_under_the_selection_before_the_settle_wait_and_the_second_grab() {
    let rig = Rig::new("single", Opts::default());
    rig.selector.live.store(true, Ordering::Release);
    rig.desktop(
        vec![win("w1", "Notes", rect(0.0, 0.0, 400.0, 300.0), "notepad")],
        None,
    );
    rig.pick(rect(10.0, 20.0, 100.0, 50.0));
    let shot = rig.capture(CaptureKind::Region, &cfg(&[])).shot.unwrap();
    // 1. The list is asked for before the 100 ms settle wait (it used to be asked after the crop).
    let order = rig.order();
    let at = |what: &str| order.iter().position(|e| e == what).unwrap();
    assert!(at("list") < at("sleep:100"), "{order:?}");
    // 2. The window still becomes the capture's metadata.
    assert_eq!(shot.metadata, meta("Notes", "notepad"));
}

/// Covers: [F-RGN-01]
/// Ports: R5-10 capture-live-region#4
#[test]
fn a_failing_window_list_still_ends_the_capture_no_panic_no_task() {
    let rig = Rig::new("single", Opts::default());
    rig.selector.live.store(true, Ordering::Release);
    rig.windows.broken_list_only.store(true, Ordering::Release);
    *rig.selector.selection.lock().unwrap() = Some(Selection {
        rect: rect(10.0, 20.0, 100.0, 50.0),
        window_id: Some("w1".into()),
        annotated: None,
    });
    // The error ends the capture as a failure and no image task is created.
    let outcome = rig.capture(CaptureKind::Region, &cfg(&[]));
    assert_eq!((outcome.shot, outcome.error), (None, Some("error.capture")));
}

/// Covers: [F-CAP-01]
/// Ports: R5-10 capture-no-window-detection#1
#[test]
fn still_creates_the_task_when_the_window_inspector_fails() {
    // Every window query fails, like a platform without window detection.
    let rig = Rig::new("single", Opts::default());
    rig.windows.broken.store(true, Ordering::Release);
    let shot = rig.capture(CaptureKind::Fullscreen, &cfg(&[])).shot.unwrap();
    // The capture ran and carries no window metadata.
    assert_eq!(shot.metadata, Metadata::default());
    // A region capture without window listing keeps the screenshot as drawn too.
    rig.pick(rect(10.0, 20.0, 100.0, 50.0));
    assert!(rig.capture(CaptureKind::Region, &cfg(&[])).shot.is_some());
}

/// Covers: [F-CAP-04] owner review 2026-12-28 #14: a capture that fails says so, whatever the reason
#[test]
fn a_capture_that_fails_without_a_permission_problem_tells_the_user() {
    // The screen answers with a plain error, not with a refusal
    let rig = Rig::new("single", Opts::default());
    *rig.spy.fail.lock().unwrap() = Fail::Other;
    let outcome = rig.capture(CaptureKind::Fullscreen, &cfg(&[]));
    assert_eq!((outcome.shot, outcome.error), (None, Some("error.capture")));
    assert_eq!(rig.messages(), [Message::CaptureFailed]);
}

/// Covers: [F-CAP-04][F-CAP-07] owner review 2026-12-28 #14: a capture with nothing to capture says why; one that the user cancels is
/// silent, the user knows it
#[test]
fn a_capture_with_nothing_to_capture_says_why_and_a_cancelled_one_does_not() {
    let far = json!({ "X": 90_000, "Y": 90_000, "Width": 10, "Height": 10 });
    let stale = CaptureOptions {
        monitor_index: Some(9),
        ..CaptureOptions::default()
    };
    // (what was asked for, its settings, what the user is told)
    for (kind, settings, told) in [
        (CaptureKind::CustomRegion, cfg(&[]), Message::RegionNotSet),
        (
            CaptureKind::CustomRegion,
            cfg(&[("CaptureSettings.CaptureCustomRegion", far)]),
            Message::RegionNotSet,
        ),
        (CaptureKind::Monitor, cfg(&[]), Message::TargetGone),
        (CaptureKind::Window, cfg(&[]), Message::TargetGone),
    ] {
        let rig = Rig::new("single", Opts::default());
        assert!(rig.capture_with(kind, &settings, &stale).shot.is_none());
        assert_eq!(rig.messages(), [told], "{kind:?}");
    }
    // The selector of the rig answers "cancelled" until a test gives it a selection
    let rig = Rig::new("single", Opts::default());
    assert!(rig.capture(CaptureKind::Region, &cfg(&[])).shot.is_none());
    assert!(rig.messages().is_empty(), "{:?}", rig.messages());
}
