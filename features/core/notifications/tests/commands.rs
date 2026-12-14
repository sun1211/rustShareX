//! The notification commands on the kernel's test harness with the fake platform.
//! Ported from: `$TS history-notification-clipboard.test.ts` (NotificationService), `hotkey-workflow-services.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::image::RgbaImage;
use sx_contracts::origin::Origin;
use sx_feature_notifications::{Notifications, NotificationsState, WorkArea};
use sx_geometry::Point;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::capture::CursorSnapshot;
use sx_platform::fake::{FakeCursorAndWallpaper, FixtureScreenCapturer, RecordingSoundPlayer};
use sx_platform::sound::Sound;

/// A started kernel and the sound recorder behind its platform.
struct Rig {
    k: TestKernel,
    sounds: RecordingSoundPlayer,
}

/// A kernel with the feature installed.
fn rig() -> Rig {
    // A recording sound player behind the platform.
    let sounds = RecordingSoundPlayer::new();
    let mut p = fake_platform();
    p.sound = Arc::new(sounds.clone());
    let k = TestKernel::with(KernelBuilder::new().add(Notifications::new(&p)))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, sounds }
}

impl Rig {
    /// Dispatches as the UI and returns the output.
    fn ui(&mut self, id: &str, params: Value) -> Value {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap().output
    }

    /// The state.
    fn state(&self) -> NotificationsState {
        self.k.view().get::<NotificationsState>().unwrap().clone()
    }
}

/// A task-completed toast with an image file and a URL.
fn show_params() -> Value {
    json!({ "context": { "title": "ShareX - Task completed", "text": "https://u", "url": "https://u",
        "filePath": "/a/b.png", "isImageFile": true } })
}

/// Covers: [FS-16-01][FS-16-02]
#[test]
fn shows_one_toast_at_a_time_with_filtered_buttons_and_settings() {
    let mut r = rig();
    let first = r.ui("notifications.show", show_params());
    assert_eq!(first["shown"], true);
    // A second toast replaces the first: the id advances and only one is current.
    let second = r.ui("notifications.show", show_params());
    assert_ne!(first["id"], second["id"]);
    let t = r.state().current.unwrap();
    assert_eq!(Some(t.id), second["id"].as_u64());
    assert_eq!(r.state().shown, 2);
    // Defaults: 3 s, 1 s fade, click actions as in the original, four buttons for an image file.
    assert_eq!((t.duration_seconds, t.fade_seconds), (3.0, 1.0));
    assert_eq!(t.left_click, "OpenUrl");
    assert_eq!(t.buttons.len(), 4);
    // A non-image file shows only Upload.
    r.ui(
        "notifications.show",
        json!({ "context": { "title": "t", "text": "x", "filePath": "/a.txt", "isImageFile": false } }),
    );
    assert_eq!(r.state().current.unwrap().buttons.len(), 1);
}

/// Covers: [F-TASK-07]
#[test]
fn settings_and_fullscreen_suppress_the_toast() {
    // Start from a toast that shows.
    let mut r = rig();
    let mut p = show_params();
    p["settings"] = json!({ "showToastNotificationAfterTaskCompleted": false });
    assert_eq!(r.ui("notifications.show", p)["shown"], false);
    // Fullscreen suppresses only when the setting is on.
    let mut p = show_params();
    p["settings"] = json!({ "disableNotificationsOnFullscreen": true });
    p["fullscreenActive"] = json!(true);
    assert_eq!(r.ui("notifications.show", p)["shown"], false);
    let mut p = show_params();
    p["settings"] = json!({ "disableNotificationsOnFullscreen": false });
    p["fullscreenActive"] = json!(true);
    assert_eq!(r.ui("notifications.show", p)["shown"], true);
    let s = r.state();
    assert_eq!((s.shown, s.suppressed), (1, 2));
}

/// Covers: [FS-07-09]
#[test]
fn tips_use_defaults_title_sharex_and_hide_file_buttons_for_text() {
    // A tip with only a text.
    let mut r = rig();
    r.ui("notifications.show_tip", json!({ "text": "Hotkeys disabled" }));
    let t = r.state().current.unwrap();
    assert_eq!(
        (t.title.as_str(), t.text.as_str()),
        ("ShareX", "Hotkeys disabled")
    );
    assert!(t.buttons.is_empty());
    r.ui(
        "notifications.show_tip",
        json!({ "text": "Copied", "title": "Tools", "filePath": "/a.png" }),
    );
    assert_eq!(r.state().current.unwrap().title, "Tools");
}

/// Covers: [S-NEW-02]
#[test]
fn a_tip_click_reports_the_tip_action_and_runs_once() {
    let mut r = rig();
    r.ui(
        "notifications.show_tip",
        json!({ "text": "Permission needed",
            "onClick": { "id": "permissions.open_settings", "params": { "permission": "screen-recording" } } }),
    );
    let t = r.state().current.unwrap();
    // The left click is the tip's own; right and middle stay the settings.
    assert_eq!(t.left_click, "ShareX.TipClick");
    assert!(t.is_tip_click());
    let id = t.id;
    // Another action leaves the click alone and the toast open.
    let other = r.ui(
        "notifications.click",
        json!({ "id": id, "action": "CloseNotification" }),
    );
    assert_eq!(other["executed"], true);
    // That closed it (close is the feature's own action); a fresh tip tests the tip click.
    r.ui(
        "notifications.show_tip",
        json!({ "text": "Permission needed", "onClick": { "id": "permissions.open_settings", "params": {} } }),
    );
    let id = r.state().current.unwrap().id;
    let d =
        r.k.dispatch_as(
            Origin::Ui,
            "notifications.click",
            json!({ "id": id, "action": "ShareX.TipClick" }),
        )
        .unwrap();
    // The toast is closed and the attached command was queued once.
    assert!(r.state().current.is_none());
    let queued: Vec<_> = d.follow_ups.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(queued, ["permissions.open_settings"]);
    // A second click on the same (gone) toast does nothing.
    let again = r.ui(
        "notifications.click",
        json!({ "id": id, "action": "ShareX.TipClick" }),
    );
    assert_eq!(again["executed"], false);
}

/// Covers: [S-NEW-02]
#[test]
fn a_tip_without_a_click_keeps_the_left_click_setting() {
    let mut r = rig();
    r.ui("notifications.show_tip", json!({ "text": "Copied" }));
    let t = r.state().current.unwrap();
    assert_eq!(t.left_click, "OpenUrl");
    assert!(!t.is_tip_click());
    // A tip click on it finds no command and does nothing.
    let out = r.ui(
        "notifications.click",
        json!({ "id": t.id, "action": "ShareX.TipClick" }),
    );
    assert_eq!(out["executed"], false);
}

/// Covers: [FS-16-01][F-TASK-14][F-TASK-15][F-TASK-16][F-TASK-17][F-TASK-18][F-TASK-19][F-TASK-20][F-TASK-21]
/// [F-TASK-22][F-TASK-23][F-TASK-24]
#[test]
fn each_action_queues_its_own_command_with_the_toast_file_and_url() {
    let cases = [
        ("AnnotateImage", "toast.annotate_image"),
        ("CopyImageToClipboard", "toast.copy_image"),
        ("CopyFile", "toast.copy_file"),
        ("CopyFilePath", "toast.copy_file_path"),
        ("CopyUrl", "toast.copy_url"),
        ("OpenFile", "toast.open_file"),
        ("OpenFolder", "toast.open_folder"),
        ("OpenUrl", "toast.open_url"),
        ("Upload", "toast.upload"),
        ("PinToScreen", "toast.pin"),
        ("DeleteFile", "toast.delete_file"),
    ];
    // A fresh kernel per action.
    for (action, command) in cases {
        let mut r = rig();
        let id = r.ui("notifications.show", show_params())["id"].as_u64().unwrap();
        let d =
            r.k.dispatch_as(
                Origin::Ui,
                "notifications.click",
                json!({ "id": id, "action": action }),
            )
            .unwrap();
        // Exactly one follow-up, the owner's command (unregistered here, so it fails as unknown).
        assert_eq!(d.follow_ups.len(), 1, "{action}");
        assert_eq!(d.follow_ups[0].id, command);
        // The toast stays open for the file actions.
        assert!(r.state().current.is_some(), "{action}");
    }
}

/// Covers: [FS-16-01]
#[test]
fn unavailable_and_unknown_actions_do_nothing_and_close_closes() {
    let mut r = rig();
    // A text-only toast: annotate has no image.
    let id = r.ui(
        "notifications.show",
        json!({ "context": { "title": "t", "text": "x", "isImageFile": false } }),
    )["id"]
        .as_u64()
        .unwrap();
    // Each of these must be refused without side effects.
    for action in ["AnnotateImage", "CopyUrl", "Bogus", ""] {
        let out = r.ui("notifications.click", json!({ "id": id, "action": action }));
        assert_eq!(out["executed"], false, "{action}");
    }
    assert!(r.state().current.is_some());
    // A stale id does nothing even for Close.
    let out = r.ui(
        "notifications.click",
        json!({ "id": id + 99, "action": "CloseNotification" }),
    );
    assert_eq!(out["executed"], false);
    // Close closes.
    r.ui(
        "notifications.click",
        json!({ "id": id, "action": "CloseNotification" }),
    );
    assert!(r.state().current.is_none());
}

/// Covers: [FS-16-02]
#[test]
fn auto_hide_fires_after_duration_plus_fade_and_hover_pauses() {
    let mut r = rig();
    let id = r.ui("notifications.show", show_params())["id"].as_u64().unwrap();
    // 3 s + 1 s fade: still there before, gone after.
    r.k.advance(Duration::from_millis(3900)).unwrap();
    assert!(r.state().current.is_some());
    r.k.advance(Duration::from_millis(200)).unwrap();
    assert!(r.state().current.is_none());
    // Hovering cancels the timer; leaving restarts it.
    let id2 = r.ui("notifications.show", show_params())["id"].as_u64().unwrap();
    assert_ne!(id, id2);
    r.ui("notifications.hover", json!({ "id": id2, "hovered": true }));
    r.k.advance(Duration::from_secs(60)).unwrap();
    assert!(r.state().current.is_some());
    r.ui("notifications.hover", json!({ "id": id2, "hovered": false }));
    r.k.advance(Duration::from_secs(5)).unwrap();
    assert!(r.state().current.is_none());
}

/// Covers: [FS-16-02]
#[test]
fn a_stale_timer_is_ignored_and_the_ui_cannot_fire_it() {
    let mut r = rig();
    // The auto-hide switch only governs closing before a capture: the duration still ends the toast.
    let mut p = show_params();
    p["settings"] = json!({ "toastWindowAutoHide": false });
    r.ui("notifications.show", p);
    r.k.advance(Duration::from_secs(600)).unwrap();
    assert!(r.state().current.is_none());
    r.ui("notifications.show", show_params());
    // An expire for an id that is not current is ignored (even from the timer origin).
    let id = r.state().current.unwrap().id;
    let stale =
        r.k.dispatch_as(Origin::Timer, "notifications.expire", json!({ "id": id + 5 }))
            .unwrap();
    assert!(r.state().current.is_some(), "{stale:?}");
    // The UI may not fire the timer command.
    assert!(
        r.k.dispatch_as(Origin::Ui, "notifications.expire", json!({ "id": id }))
            .is_err()
    );
}

/// Covers: [F-APP-21]
#[test]
fn closing_before_a_capture_only_when_auto_hide_is_on() {
    let mut r = rig();
    r.ui("notifications.show", show_params());
    r.ui("notifications.close_active", json!({ "autoHide": false }));
    assert!(r.state().current.is_some());
    r.ui("notifications.close_active", json!({ "autoHide": true }));
    assert!(r.state().current.is_none());
    // Nothing on screen is fine.
    r.ui("notifications.close_active", json!({ "autoHide": true }));
}

/// Covers: [FS-07-08]
#[test]
fn sounds_play_through_the_platform() {
    let mut r = rig();
    let play = |r: &mut Rig, sound: &str, settings: Value| {
        r.ui(
            "notifications.play_sound",
            json!({ "sound": sound, "settings": settings }),
        );
        r.k.settle().unwrap();
    };
    play(&mut r, "Capture", json!({}));
    play(&mut r, "TaskCompleted", json!({}));
    play(&mut r, "ActionCompleted", json!({}));
    play(&mut r, "Error", json!({}));
    // Switched off: silent. The error sound follows the upload switch.
    play(&mut r, "Capture", json!({ "playSoundAfterCapture": false }));
    play(&mut r, "Error", json!({ "playSoundAfterUpload": false }));
    // A custom file plays as a file.
    play(
        &mut r,
        "Capture",
        json!({ "useCustomCaptureSound": true, "customCaptureSoundPath": "/s/c.wav" }),
    );
    let played = r.sounds.played();
    assert_eq!(played.len(), 5);
    assert_eq!(played[0], Sound::Builtin("capture".into()));
    assert_eq!(played[3], Sound::Builtin("error".into()));
    assert_eq!(played[4], Sound::File("/s/c.wav".into()));
}

/// Covers: [FS-03-07]
/// Ports: R4-13 hotkey-workflow-services#14
#[test]
fn toggling_hotkeys_plays_the_action_sound_and_shows_the_tip_only_when_toasts_are_on() {
    let mut r = rig();
    // Default: toasts on in the original defaults, so sound and tip both happen.
    r.k.dispatch_as(
        Origin::Ui,
        "notifications.hotkeys_toggled",
        json!({ "disabled": true }),
    )
    .unwrap();
    r.k.settle().unwrap();
    assert_eq!(r.sounds.played(), [Sound::Builtin("actionCompleted".into())]);
    assert_eq!(r.state().current.unwrap().text, "Hotkeys disabled.");
    // The workflow's own settings win: toasts off, sound only.
    r.ui("notifications.close", json!({}));
    r.ui(
        "notifications.hotkeys_toggled",
        json!({ "disabled": false, "settings": { "showToastNotificationAfterTaskCompleted": false } }),
    );
    r.k.settle().unwrap();
    assert_eq!(r.sounds.played().len(), 2);
    assert!(r.state().current.is_none());
}

/// Covers: [FS-03-04]
#[test]
fn failed_hotkeys_show_a_warning_listing_only_the_failed_ones() {
    let mut r = rig();
    let m = r.ui(
        "notifications.failed_hotkeys",
        json!({ "labels": ["[A] One", "[B] Two"], "snippingToolHint": true }),
    );
    assert_eq!(m["title"], "ShareX - Hotkey registration failed");
    assert!(
        m["text"]
            .as_str()
            .unwrap()
            .contains("Unable to register hotkeys:\n\n[A] One\n[B] Two")
    );
    // No failures, no warning: the command refuses.
    let none = r.k.dispatch_as(
        Origin::Ui,
        "notifications.failed_hotkeys",
        json!({ "labels": [] }),
    );
    assert!(none.is_err());
}

/// A kernel whose screen is the `two-mixed-dpi` layout (display 1: 0,0 400x300 at 1x, primary; display 2: 400,0 600x400
/// at 2x) and whose cursor is at `cursor` in physical pixels (`None`: the OS cannot tell where it is).
fn rig_with_cursor(cursor: Option<(f64, f64)>) -> Rig {
    let sounds = RecordingSoundPlayer::new();
    let mut p = fake_platform();
    p.sound = Arc::new(sounds.clone());
    // The two displays of the fixture
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/display-layouts/two-mixed-dpi");
    p.displays = Arc::new(FixtureScreenCapturer::from_folder(&folder).unwrap());
    // The cursor, one transparent pixel with its hotspot at the origin
    let fake = Arc::new(FakeCursorAndWallpaper::new());
    fake.set_cursor(cursor.map(|(x, y)| CursorSnapshot {
        image: RgbaImage {
            width: 1,
            height: 1,
            data: Arc::from(vec![0u8; 4]),
        },
        hotspot: Point::new(0.0, 0.0),
        position: Point::new(x, y),
        scale_factor: 1.0,
    }));
    p.cursor = fake;
    let k = TestKernel::with(KernelBuilder::new().add(Notifications::new(&p)))
        .platform(p)
        .start()
        .unwrap();
    Rig { k, sounds }
}

/// The work area the toast of `notifications.show` carries when the cursor is at `cursor`.
fn work_area_at(cursor: Option<(f64, f64)>) -> Option<WorkArea> {
    let mut r = rig_with_cursor(cursor);
    r.ui("notifications.show", show_params());
    r.state().current.unwrap().work_area
}

/// A work area in points.
fn area(x: f32, y: f32, width: f32, height: f32) -> Option<WorkArea> {
    Some(WorkArea { x, y, width, height })
}

/// Covers: [FS-16-01] `$TS` `notifications.ts` (`workArea: screen.getDisplayNearestPoint(cursor).workArea`): the toast is
/// placed on the display nearest the cursor, in UI points (physical pixels over the display's scale).
#[test]
fn the_toast_carries_the_work_area_of_the_display_under_the_cursor() {
    // Display 2 (2x): physical 400,0 600x400 is 200,0 300x200 points
    assert_eq!(work_area_at(Some((500.0, 100.0))), area(200.0, 0.0, 300.0, 200.0));
    // Display 1 (1x) as it is
    assert_eq!(work_area_at(Some((10.0, 10.0))), area(0.0, 0.0, 400.0, 300.0));
    // Boundary: the last pixel of display 2 is on it; the first one past it is still nearest to it, not to display 1
    assert_eq!(work_area_at(Some((999.0, 399.0))), area(200.0, 0.0, 300.0, 200.0));
    assert_eq!(
        work_area_at(Some((1000.0, 100.0))),
        area(200.0, 0.0, 300.0, 200.0)
    );
    // Failure path: a cursor in no display belongs to the nearest one
    assert_eq!(work_area_at(Some((-50.0, 100.0))), area(0.0, 0.0, 400.0, 300.0));
    // No cursor reading: the primary display
    assert_eq!(work_area_at(None), area(0.0, 0.0, 400.0, 300.0));
}
