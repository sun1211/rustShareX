//! The viewport registry (plan B-8b, architect §7.10/§9.15): the 86 window kinds (the 69 of `$TS` plus the three manual upload prompts, R7-13, plus the six pipeline dialogs, B-14, plus the three settings dialogs, B-16, plus task and hotkey settings, B-17, plus the destination settings window, C1, plus the authorization window, C3, plus the custom uploader settings window, C2), the lazy lifecycle, bounds,
//! window contents and the rule that a hidden window never draws.
//!
//! Covers: [F-APP-01] [I13]

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod support;

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use support::{harness, shell};
use sx_kernel::scheduler::FakeClock;
use sx_shell::intents::Intent;
use sx_shell::viewports::{Bounds, IDLE_RELEASE, Viewports};
use sx_shell::windows::{WindowContent, WindowCx, WindowRegistry, unknown_decls};
use sx_shell::{ViewportClass, ViewportKind};
use sx_ui_kit::a11y::is_valid_id;

/// Covers: [F-APP-01] there are 90 window kinds (87 of `$TS`, the Studio, its pill and its camera) with unique ids and unique, valid root ids.
#[test]
fn there_are_89_kinds_with_unique_ids() {
    assert_eq!(ViewportKind::ALL.len(), 90);
    // Ids and root ids are each unique
    let ids: HashSet<_> = ViewportKind::ALL.iter().map(|k| k.id()).collect();
    let roots: HashSet<_> = ViewportKind::ALL.iter().map(|k| k.root_a11y_id()).collect();
    assert_eq!(ids.len(), 90);
    // The dialog window shares the root of S-COM-01 with nothing else except the message box it hosts
    assert!(roots.len() >= 76, "{} distinct roots", roots.len());
    // Every root id obeys the stable-id grammar, and every id round-trips
    for kind in ViewportKind::ALL {
        assert!(is_valid_id(kind.root_a11y_id()), "{}", kind.root_a11y_id());
        assert_eq!(ViewportKind::from_id(kind.id()), Some(*kind));
        let (w, h) = kind.default_size();
        assert!(w > 0 && h > 0, "{} has a size", kind.id());
    }
    // The main window keeps the id the E2E suites anchor on
    assert_eq!(ViewportKind::Main.root_a11y_id(), "s-main-root");
}

/// Covers: [S-DEST-01][F-APP-01] the destination settings window is the kind `destination-settings`: root `s-dest-01`, opens 1100 × 760.
#[test]
fn the_destination_settings_window_is_a_kind_with_its_root_and_size() {
    // Spec: S-DEST-01 "Window": "ShareX - Destination settings", 1100 × 760 (the minimum 880 × 620 is Stage F)
    let kind = ViewportKind::from_id("destination-settings").expect("the kind is registered");
    assert_eq!(kind.id(), "destination-settings");
    assert_eq!(kind.root_a11y_id(), "s-dest-01");
    assert_eq!(kind.default_size(), (1100, 760));
}

/// Covers: [S-DEST-02][F-APP-01] the authorization window is the kind `oauth-listener`: root `s-dest-02`, opens 500 wide.
#[test]
fn the_authorization_window_is_a_kind_with_its_root_and_width() {
    // Spec: S-DEST-02 "Window": "ShareX - Authorization", 500 wide, height to content (the spec gives no height)
    let kind = ViewportKind::from_id("oauth-listener").expect("the kind is registered");
    assert_eq!(kind.id(), "oauth-listener");
    assert_eq!(kind.root_a11y_id(), "s-dest-02");
    assert_eq!(kind.default_size().0, 500);
}

/// Covers: [S-CU-01][F-APP-01] the custom uploader settings window is the kind `custom-uploader-settings`: root `s-cu-01`, a normal window that opens 1120 × 760.
#[test]
fn the_custom_uploader_settings_window_is_a_kind_with_its_root_class_and_size() {
    // Spec: S-CU-01 "Window": "ShareX - Custom uploader settings", 1120 × 760 (the minimum 900 × 620 is Stage F F1: no minimum size yet)
    let kind = ViewportKind::from_id("custom-uploader-settings").expect("the kind is registered");
    assert_eq!(kind.id(), "custom-uploader-settings");
    assert_eq!(kind.root_a11y_id(), "s-cu-01");
    assert_eq!(kind.class(), ViewportClass::Normal);
    assert_eq!(kind.default_size(), (1120, 760));
}

/// Covers: [S-DEST-05][S-DEST-07][F-APP-01] the response window opens 820 × 600 and the remote storage browser 1000 × 650.
#[test]
fn the_response_window_and_the_remote_storage_browser_open_at_their_designed_sizes() {
    // Spec: S-DEST-05 "Window": "ShareX - Response", 820 × 600 (the minimum 620 × 440 is Stage F F1)
    let response = ViewportKind::from_id("response").expect("the kind is registered");
    assert_eq!(response.root_a11y_id(), "s-dest-05");
    assert_eq!(response.default_size(), (820, 600));
    // Spec: S-DEST-07 "Window": "ShareX - Remote Storage Browser", 1000 × 650 (the minimum 760 × 480 is Stage F F1)
    let browser = ViewportKind::from_id("remote-storage").expect("the kind is registered");
    assert_eq!(browser.root_a11y_id(), "s-dest-07");
    assert_eq!(browser.default_size(), (1000, 650));
}

/// Covers: [F-APP-01] `?window=<kind>` picks the kind; anything else is the main window.
#[test]
fn search_string_picks_the_kind() {
    assert_eq!(ViewportKind::from_search("?window=viewer"), ViewportKind::Viewer);
    assert_eq!(ViewportKind::from_search("a=1&window=ocr"), ViewportKind::Ocr);
    // Unknown, empty and missing all mean main
    assert_eq!(ViewportKind::from_search("?window=nope"), ViewportKind::Main);
    assert_eq!(ViewportKind::from_search(""), ViewportKind::Main);
    assert_eq!(ViewportKind::from_search("?other=viewer"), ViewportKind::Main);
}

/// Covers: [F-APP-01] a window is created when first opened, kept after close, released after the idle delay.
#[test]
fn window_is_created_lazily_and_released_when_idle() {
    let mut v = Viewports::default();
    // Main exists from the start; nothing else does
    assert!(v.is_created(ViewportKind::Main));
    assert!(!v.is_created(ViewportKind::Viewer));
    // Opening creates it; opening again changes nothing
    assert!(v.show(ViewportKind::Viewer));
    assert!(!v.show(ViewportKind::Viewer));
    assert!(v.is_open(ViewportKind::Viewer) && v.is_created(ViewportKind::Viewer));
    // Closing hides it but keeps the native window
    assert!(v.close(ViewportKind::Viewer, Duration::from_secs(10)));
    assert!(!v.is_open(ViewportKind::Viewer) && v.is_created(ViewportKind::Viewer));
    // Just before the delay: kept; at the delay: released
    assert!(
        v.release_idle(Duration::from_secs(10) + IDLE_RELEASE - Duration::from_millis(1))
            .is_empty()
    );
    assert_eq!(
        v.release_idle(Duration::from_secs(10) + IDLE_RELEASE),
        [ViewportKind::Viewer]
    );
    assert!(!v.is_created(ViewportKind::Viewer));
    // Reopening after release creates it again
    assert!(v.show(ViewportKind::Viewer) && v.is_created(ViewportKind::Viewer));
}

/// Covers: [U7-05] [RQ-08] a toast window goes when its toast closes: it is released at the closing time, not after the idle
/// delay of the other windows (nothing keeps a hidden toast window), and the window that stays is still kept for the delay.
#[test]
fn a_toast_window_is_released_when_it_closes() {
    let mut v = Viewports::default();
    let closed_at = Duration::from_secs(10);
    // A toast and an ordinary window, opened and closed at the same time
    v.show(ViewportKind::Toast);
    v.show(ViewportKind::Viewer);
    v.close(ViewportKind::Toast, closed_at);
    v.close(ViewportKind::Viewer, closed_at);
    assert_eq!(ViewportKind::Toast.class(), ViewportClass::Toast);
    // The toast is due at once, so the frame that releases it is asked for now
    assert_eq!(v.next_release(closed_at), Some(Duration::ZERO));
    // The frame after the close releases the toast and only the toast
    assert_eq!(v.release_idle(closed_at), [ViewportKind::Toast]);
    assert!(!v.is_created(ViewportKind::Toast) && v.is_created(ViewportKind::Viewer));
    // What waits now is the ordinary window, for the whole delay
    assert_eq!(v.next_release(closed_at), Some(IDLE_RELEASE));
}

/// Covers: [F-APP-01] an open window is never released, and neither is a parked overlay.
#[test]
fn open_windows_and_overlays_are_never_released() {
    let mut v = Viewports::default();
    v.show(ViewportKind::Viewer);
    // An overlay is created hidden at start-up, then shown and hidden again
    v.park(ViewportKind::ScreenColorPicker);
    v.show(ViewportKind::ScreenColorPicker);
    v.close(ViewportKind::ScreenColorPicker, Duration::ZERO);
    assert_eq!(ViewportKind::ScreenColorPicker.class(), ViewportClass::Overlay);
    // An hour later only closed non-overlays could go, and there are none
    assert!(v.release_idle(Duration::from_secs(3600)).is_empty());
    assert!(v.is_created(ViewportKind::ScreenColorPicker) && v.is_created(ViewportKind::Viewer));
    assert!(v.is_created(ViewportKind::Main));
}

/// Covers: [F-APP-01] remembered bounds export by window id and import back; stale ids are ignored.
#[test]
fn bounds_export_and_import() {
    let mut v = Viewports::default();
    let b = Bounds {
        x: 10,
        y: 20,
        width: 300,
        height: 200,
    };
    v.remember_bounds(ViewportKind::Viewer, b);
    assert_eq!(v.export_bounds(), [("viewer", b)]);
    // A fresh registry restores it; the unknown id is dropped
    let mut fresh = Viewports::default();
    fresh.import_bounds([("viewer", b), ("removed-window", b)]);
    assert_eq!(fresh.bounds(ViewportKind::Viewer), Some(b));
    assert_eq!(fresh.export_bounds().len(), 1);
}

/// Content that counts its draws and can close itself.
struct Counting {
    draws: Arc<AtomicUsize>,
    close_self: bool,
}

impl WindowContent for Counting {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // One more draw
        self.draws.fetch_add(1, Ordering::SeqCst);
        ui.label("viewer content");
        // A window closes itself with an intent, like a Close button would
        if self.close_self {
            cx.intents.push(Intent::CloseViewport(ViewportKind::Viewer));
        }
    }
}

/// Covers: [F-APP-01] registering a second content for a kind is an error.
#[test]
fn duplicate_registration_is_rejected() {
    let mut registry = WindowRegistry::default();
    let draws = Arc::new(AtomicUsize::new(0));
    let content = |close_self| {
        Box::new(Counting {
            draws: draws.clone(),
            close_self,
        })
    };
    registry
        .register(ViewportKind::Viewer, content(false))
        .expect("first");
    let err = registry
        .register(ViewportKind::Viewer, content(false))
        .unwrap_err();
    assert_eq!(err.kind, ViewportKind::Viewer);
    // Another kind is fine
    registry
        .register(ViewportKind::Ocr, content(false))
        .expect("other kind");
}

/// Covers: [F-APP-01] a window draws only while it is open: never before opening, never after closing.
#[test]
fn hidden_window_never_draws() {
    let mut h = harness(&FakeClock::new());
    let draws = Arc::new(AtomicUsize::new(0));
    h.run();
    shell(&mut h)
        .windows_mut()
        .register(
            ViewportKind::Viewer,
            Box::new(Counting {
                draws: draws.clone(),
                close_self: false,
            }),
        )
        .expect("register");
    // Registered but not open: no draw
    h.run();
    assert_eq!(draws.load(Ordering::SeqCst), 0);
    // Open: it draws, and its content is in the tree
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    assert!(draws.load(Ordering::SeqCst) > 0);
    // Closed: the count stops
    shell(&mut h).push_intent(Intent::CloseViewport(ViewportKind::Viewer));
    h.run();
    let after_close = draws.load(Ordering::SeqCst);
    h.run();
    h.run();
    assert_eq!(draws.load(Ordering::SeqCst), after_close);
    assert!(!shell(&mut h).viewports().is_open(ViewportKind::Viewer));
}

/// Covers: [F-APP-01] content can close its own window through an intent.
#[test]
fn content_closes_itself_with_an_intent() {
    // The content asks to close through an intent
    let mut h = harness(&FakeClock::new());
    let draws = Arc::new(AtomicUsize::new(0));
    h.run();
    shell(&mut h)
        .windows_mut()
        .register(
            ViewportKind::Viewer,
            Box::new(Counting {
                draws,
                close_self: true,
            }),
        )
        .expect("register");
    shell(&mut h).push_intent(Intent::OpenViewport(ViewportKind::Viewer));
    h.run();
    h.run();
    assert!(!shell(&mut h).viewports().is_open(ViewportKind::Viewer));
}

/// Covers: [F-APP-01] a feature's window declaration for an unknown kind is reported.
#[test]
fn unknown_window_declarations_are_reported() {
    let mut h = harness(&FakeClock::new());
    h.run();
    let registry = shell(&mut h).dispatcher().registry();
    assert_eq!(unknown_decls(registry), ["nope"]);
}

/// Covers: [F-APP-01] [S-SHELL-01] registered Main content is drawn in the root window instead of the placeholder.
#[test]
fn registered_main_content_replaces_the_placeholder() {
    let mut h = harness(&FakeClock::new());
    h.run();
    // Without content the placeholder shows its root id
    assert!(support::has_id(&h, ViewportKind::Main.root_a11y_id()));
    let draws = Arc::new(AtomicUsize::new(0));
    shell(&mut h)
        .windows_mut()
        .register(
            ViewportKind::Main,
            Box::new(Counting {
                draws: draws.clone(),
                close_self: false,
            }),
        )
        .expect("register");
    h.run();
    // The content draws every frame and the placeholder's root is gone
    assert!(draws.load(Ordering::SeqCst) > 0);
    assert!(!support::has_id(&h, ViewportKind::Main.root_a11y_id()));
}
