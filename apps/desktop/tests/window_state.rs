//! The history windows remember their size and place (FR-53, v4/03 A-12).
//!
//! Spec (`$TS` = commit `6f1119d1`): `history-host.ts` `openHistoryWindow` opens a history window at its saved size, at its
//! saved place only while that place is on a display, and maximised when it was; it saves the normal bounds and the
//! maximised flag when the window closes, only while `RememberWindowState` is on. `window-model.ts` `savedWindowPlacement`,
//! `readDrawingSize`, `readDrawingPoint` and `drawingPairText` decide what is read and written; `window-model.test.ts`
//! gives the numbers of the first test below. The document spells them like the original: `HistorySettings` /
//! `ImageHistorySettings` with `RememberWindowState` and `WindowState` { `Location` "x, y", `Size` "w, h", `IsMaximized` }
//! (`libs/config/src/generated.rs`). Here the bounds are stored once they settle (as the main window's are) and at once when
//! the window is asked to close.
//! Covers: [F-HIST-10] [S-HIST-01] [S-HIST-02]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use serde_json::{Value, json};
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::main_bounds::point_on_display;
use sharex_desktop::window_state::{
    RememberedWindow, SavedWindow, saved_window, start_window, window_state_text, window_writes,
};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::i18n::I18n;
use sx_menu_model::Bounds;
use sx_platform::bundle::Platform;
use sx_platform::displays::DisplayInfo;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A settings document as the store holds it.
fn doc(value: Value) -> sx_sharex_json::Value {
    sx_sharex_json::to_value(&value).unwrap()
}

/// A document with `section` remembering (or not) the given state.
fn document(section: &str, remember: bool, state: Value) -> sx_sharex_json::Value {
    doc(json!({ section: { "RememberWindowState": remember, "WindowState": state } }))
}

/// Covers: [F-HIST-10] `$TS` `window-model.test.ts` "applies the saved size, place and maximised flag only while Remember window
/// state is on; 0, 0 is no place" (same numbers).
#[test]
fn the_saved_state_is_used_only_while_remember_window_state_is_on() {
    let state = json!({ "Location": "-1200, 40", "Size": "900, 600", "IsMaximized": true });
    assert_eq!(
        saved_window(
            &document("HistorySettings", true, state.clone()),
            "HistorySettings"
        ),
        Some(SavedWindow {
            size: Some((900.0, 600.0)),
            location: Some((-1200.0, 40.0)),
            maximized: true
        })
    );
    // The switch off: the default size and place
    assert_eq!(
        saved_window(&document("HistorySettings", false, state), "HistorySettings"),
        None
    );
    // The original's empty size and point leave the default placement
    let empty = json!({ "Location": "0, 0", "Size": "0, 0", "IsMaximized": false });
    assert_eq!(
        saved_window(&document("HistorySettings", true, empty), "HistorySettings"),
        Some(SavedWindow {
            size: None,
            location: None,
            maximized: false
        })
    );
}

/// Covers: [F-HIST-10] the two ways the state is spelled (text "w, h" and the object form, `$TS` `readDrawingSize` /
/// `readDrawingPoint`), a section that is missing or odd (a fresh install), and the other window's section.
#[test]
fn every_spelling_of_the_state_is_read_and_a_missing_or_odd_one_is_the_default() {
    // The object form with the original's capitals
    let object = json!({ "Location": { "X": 10, "Y": 20 }, "Size": { "Width": 800, "Height": 500 } });
    assert_eq!(
        saved_window(
            &document("ImageHistorySettings", true, object),
            "ImageHistorySettings"
        ),
        Some(SavedWindow {
            size: Some((800.0, 500.0)),
            location: Some((10.0, 20.0)),
            maximized: false
        })
    );
    // A fresh install: the section holds the schema defaults (remembering on, nothing stored yet)
    let fresh = doc(json!({ "HistorySettings": { "RememberWindowState": true, "WindowState": {} } }));
    assert_eq!(
        saved_window(&fresh, "HistorySettings"),
        Some(SavedWindow {
            size: None,
            location: None,
            maximized: false
        })
    );
    // No section at all, or a section that is no object: the schema's defaults (remembering on, nothing stored)
    let default = Some(SavedWindow {
        size: None,
        location: None,
        maximized: false,
    });
    assert_eq!(saved_window(&doc(json!({})), "HistorySettings"), default);
    assert_eq!(
        saved_window(&doc(json!({ "HistorySettings": 5 })), "HistorySettings"),
        default
    );
    // Invalid input: text that is not two numbers is ignored, a negative size too
    let odd = json!({ "Location": "left, top", "Size": "-5, 10", "IsMaximized": "yes" });
    assert_eq!(
        saved_window(&document("HistorySettings", true, odd), "HistorySettings"),
        Some(SavedWindow {
            size: None,
            location: None,
            maximized: false
        })
    );
    // Each window reads its own section
    let both = doc(json!({
        "HistorySettings": { "RememberWindowState": true, "WindowState": { "Size": "900, 600" } },
        "ImageHistorySettings": { "RememberWindowState": true, "WindowState": { "Size": "700, 500" } },
    }));
    assert_eq!(
        saved_window(&both, "ImageHistorySettings").unwrap().size,
        Some((700.0, 500.0))
    );
}

/// A display of `width` x `height` points at `x`, `y` (physical pixels over a 1x scale).
fn display(x: f64, y: f64, width: f64, height: f64) -> DisplayInfo {
    use sx_geometry::Rect;
    DisplayInfo {
        id: "1".into(),
        name: "d".into(),
        bounds: Rect::new(x, y, width, height),
        work_area: Rect::new(x, y, width, height),
        scale_factor: 1.0,
        is_primary: true,
    }
}

/// Covers: [F-HIST-10] `$TS` `openHistoryWindow`: the saved size always, the saved place only while it is on a display.
#[test]
fn a_place_on_no_display_is_dropped_and_the_size_stays() {
    let saved = SavedWindow {
        size: Some((900.0, 600.0)),
        location: Some((5000.0, 40.0)),
        maximized: true,
    };
    let displays = [display(0.0, 0.0, 1920.0, 1080.0)];
    let on_display = |x: f64, y: f64| point_on_display(&displays, x, y);
    // The place is off every display: the system places the window, the size and maximised stay
    assert_eq!(
        start_window(&saved, &on_display),
        SavedWindow {
            size: Some((900.0, 600.0)),
            location: None,
            maximized: true
        }
    );
    // On a display it is kept; the boundary is the first pixel off the display
    let on = SavedWindow {
        location: Some((1919.0, 0.0)),
        ..saved.clone()
    };
    assert_eq!(start_window(&on, &on_display).location, Some((1919.0, 0.0)));
    let off = SavedWindow {
        location: Some((1920.0, 0.0)),
        ..saved
    };
    assert_eq!(start_window(&off, &on_display).location, None);
}

/// Covers: [F-HIST-10] `$TS` `drawingPairText`: whole numbers as ".NET text"; half rounds up like `Math.round`.
#[test]
fn the_state_is_written_as_text_of_whole_pixels() {
    assert_eq!(window_state_text(900.0, 600.0), "900, 600");
    assert_eq!(window_state_text(-1200.4, 40.5), "-1200, 41");
    // `Math.round(-0.5)` is -0: a half goes towards plus infinity
    assert_eq!(window_state_text(-0.5, 0.5), "0, 1");
    let bounds = Bounds {
        x: 10.0,
        y: 20.0,
        width: 900.0,
        height: 600.0,
    };
    assert_eq!(
        window_writes("ImageHistorySettings", &bounds),
        vec![
            (
                "ImageHistorySettings.WindowState.Location".to_owned(),
                json!("10, 20")
            ),
            (
                "ImageHistorySettings.WindowState.Size".to_owned(),
                json!("900, 600")
            ),
        ]
    );
}

/// The app: the real catalog over an in-memory platform with the settings loaded.
fn app() -> Composed {
    let mut platform = Platform::unsupported(
        Arc::new(MemoryFileSystem::new()),
        Arc::new(FakePaths::new("/p-root")),
    );
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    composed
}

/// Sets a member of the application document.
fn set(composed: &mut Composed, path: &str, value: Value) {
    composed
        .dispatcher
        .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
            "section": "application", "path": path, "value": value,
        })))
        .unwrap_or_else(|e| panic!("set {path}: {e:?}"));
}

/// A window content that draws nothing and asks nothing: only the wrapper is under test.
struct Plain;

impl WindowContent for Plain {
    fn show(&mut self, _ui: &mut egui::Ui, _cx: &mut WindowCx<'_>) {}

    fn wants_open(&self, _view: &sx_kernel::ReadView) -> Option<bool> {
        // The store asks for the window each time the test says so
        Some(true)
    }
}

/// A window of the history kind over a screen of 1920 x 1080 points.
fn remembered(section: &'static str) -> RememberedWindow {
    let displays = [display(0.0, 0.0, 1920.0, 1080.0)];
    RememberedWindow::new(
        Box::new(Plain),
        section,
        Arc::new(move |x, y| point_on_display(&displays, x, y)),
    )
}

/// Covers: [F-HIST-10] the OS window of a history window is created at what the document holds: size, place on a display,
/// maximised; with the switch off, or on a fresh install, it is created as the shell makes it.
#[test]
fn the_os_window_is_created_at_the_saved_state() {
    let mut composed = app();
    let window = remembered("HistorySettings");
    let created = |composed: &Composed, window: &RememberedWindow| {
        let view = composed.dispatcher.view();
        // The store asks for the window, then the shell creates its OS window
        window.wants_open(&view);
        window.configure_with(egui::ViewportBuilder::default(), &view)
    };
    // A fresh install: nothing stored, so nothing is asked for
    let fresh = created(&composed, &window);
    assert_eq!(
        (fresh.inner_size, fresh.position, fresh.maximized),
        (None, None, None)
    );
    // The state of the last session
    set(
        &mut composed,
        "HistorySettings.WindowState.Size",
        json!("900, 600"),
    );
    set(
        &mut composed,
        "HistorySettings.WindowState.Location",
        json!("-20, 40"),
    );
    set(
        &mut composed,
        "HistorySettings.WindowState.IsMaximized",
        json!(true),
    );
    let saved = created(&composed, &window);
    assert_eq!(saved.inner_size, Some(egui::vec2(900.0, 600.0)));
    // The place -20, 40 is left of the one display: dropped, the size stays
    assert_eq!(saved.position, None);
    assert_eq!(saved.maximized, Some(true));
    // A place on the display is kept
    set(
        &mut composed,
        "HistorySettings.WindowState.Location",
        json!("30, 40"),
    );
    assert_eq!(created(&composed, &window).position, Some(egui::pos2(30.0, 40.0)));
    // While the window stays open its builder does not follow the document: eframe would move the window to the place it
    // has just stored
    let view = composed.dispatcher.view();
    set(
        &mut composed,
        "HistorySettings.WindowState.Size",
        json!("700, 500"),
    );
    let view_after = composed.dispatcher.view();
    drop(view);
    let kept = window.configure_with(egui::ViewportBuilder::default(), &view_after);
    assert_eq!(kept.inner_size, Some(egui::vec2(900.0, 600.0)));
    // The next opening reads the new size
    assert_eq!(
        created(&composed, &window).inner_size,
        Some(egui::vec2(700.0, 500.0))
    );
    // The other window has its own section, which is still empty
    let other = created(&composed, &remembered("ImageHistorySettings"));
    assert_eq!(
        (other.inner_size, other.position, other.maximized),
        (None, None, None)
    );
    // The switch off: the stored state is not used
    set(&mut composed, "HistorySettings.RememberWindowState", json!(false));
    let off = created(&composed, &window);
    assert_eq!((off.inner_size, off.position, off.maximized), (None, None, None));
}

/// The window under test in a kittest harness, the app behind it and what it asked for.
struct Rig {
    composed: Composed,
    window: RememberedWindow,
    theme: Theme,
    i18n: I18n,
    intents: Intents,
    asked: Vec<Intent>,
}

impl Rig {
    fn new(composed: Composed, window: RememberedWindow) -> Self {
        Self {
            composed,
            window,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n: I18n::new(),
            intents: Intents::default(),
            asked: Vec::new(),
        }
    }

    /// One frame of the window over the app's current state.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // The window over a fresh view of the state; what it asks for is kept for the test
        let view = self.composed.dispatcher.view();
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
        let asked = self.intents.drain();
        self.asked.extend(asked);
    }
}

fn harness(rig: Rig) -> Harness<'static, Rig> {
    Harness::builder()
        .with_size(egui::vec2(900.0, 600.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig)
}

/// What the OS says about the window now: where it is, how big its content is, and whether it is maximised.
fn os_says(h: &mut Harness<'_, Rig>, at: (f32, f32), size: (f32, f32), maximized: bool) {
    let info = h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default();
    info.outer_rect = Some(egui::Rect::from_min_size(
        egui::pos2(at.0, at.1),
        egui::vec2(size.0, size.1 + 28.0),
    ));
    info.inner_rect = Some(egui::Rect::from_min_size(
        egui::pos2(at.0, at.1 + 28.0),
        egui::vec2(size.0, size.1),
    ));
    info.maximized = Some(maximized);
}

/// The `settings.set` edits the window asked for, as (path, value).
fn edits(h: &Harness<'_, Rig>) -> Vec<(String, Value)> {
    h.state()
        .asked
        .iter()
        .filter_map(|intent| {
            // Only edits of the settings matter here
            if let Intent::Run(request) = intent
                && request.id == "settings.set"
            {
                Some((
                    request.params["path"].as_str().unwrap().to_owned(),
                    request.params["value"].clone(),
                ))
            } else {
                None
            }
        })
        .collect()
}

/// Lets the window hold still for longer than the quiet period.
fn hold_still(h: &mut Harness<'_, Rig>) {
    h.step();
    std::thread::sleep(Duration::from_millis(600));
    h.step();
}

/// Covers: [F-HIST-10] a window that was moved and resized stores its place and size once they hold still; the place where it
/// opened is not a move, and a window that has not changed stores nothing.
#[test]
fn a_moved_and_resized_window_stores_its_place_and_size_once_it_settles() {
    let mut h = harness(Rig::new(app(), remembered("HistorySettings")));
    // Where it opened: the baseline, not a change
    os_says(&mut h, (100.0, 80.0), (900.0, 600.0), false);
    hold_still(&mut h);
    assert_eq!(edits(&h), vec![]);
    // The user drags and resizes it: nothing is stored while it still moves
    os_says(&mut h, (200.0, 90.0), (950.0, 650.0), false);
    h.step();
    assert_eq!(edits(&h), vec![]);
    // It holds still: place and size are stored, in the original's text
    hold_still(&mut h);
    // The shell applies the edits at the start of its next frame, so the window asks for one (an idle app has none coming)
    assert!(
        h.ctx.has_requested_repaint(),
        "no frame was asked for to apply the edits"
    );
    assert_eq!(
        edits(&h),
        vec![
            (
                "HistorySettings.WindowState.Location".to_owned(),
                json!("200, 90")
            ),
            ("HistorySettings.WindowState.Size".to_owned(), json!("950, 650")),
        ]
    );
}

/// Covers: [F-HIST-10] `$TS` stores when the window closes: a window asked to close stores its bounds at once, without the
/// quiet period.
#[test]
fn a_window_asked_to_close_stores_its_bounds_at_once() {
    let mut h = harness(Rig::new(app(), remembered("ImageHistorySettings")));
    os_says(&mut h, (100.0, 80.0), (900.0, 600.0), false);
    hold_still(&mut h);
    // Moved and closed within the quiet period
    os_says(&mut h, (300.0, 120.0), (900.0, 600.0), false);
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    assert_eq!(
        edits(&h),
        vec![
            (
                "ImageHistorySettings.WindowState.Location".to_owned(),
                json!("300, 120")
            ),
            (
                "ImageHistorySettings.WindowState.Size".to_owned(),
                json!("900, 600")
            ),
        ]
    );
}

/// Covers: [F-HIST-10] the maximised flag follows the window; a maximised window's rectangle is not where the user put it, so
/// no bounds are stored while it is maximised.
#[test]
fn maximising_stores_the_flag_and_no_bounds() {
    let mut h = harness(Rig::new(app(), remembered("HistorySettings")));
    os_says(&mut h, (100.0, 80.0), (900.0, 600.0), false);
    hold_still(&mut h);
    // Maximised: the screen's rectangle is no one's choice
    os_says(&mut h, (0.0, 0.0), (1920.0, 1000.0), true);
    hold_still(&mut h);
    assert_eq!(
        edits(&h),
        vec![("HistorySettings.WindowState.IsMaximized".to_owned(), json!(true))]
    );
    // Restored: the flag goes back
    os_says(&mut h, (100.0, 80.0), (900.0, 600.0), false);
    h.step();
    assert_eq!(
        edits(&h).last(),
        Some(&("HistorySettings.WindowState.IsMaximized".to_owned(), json!(false)))
    );
}

/// Covers: [F-HIST-10] with Remember window state off nothing is ever stored (`$TS`: the close handler returns first).
#[test]
fn nothing_is_stored_while_remember_window_state_is_off() {
    let mut composed = app();
    // The switch off, then a window that moves and is maximised
    set(&mut composed, "HistorySettings.RememberWindowState", json!(false));
    let mut h = harness(Rig::new(composed, remembered("HistorySettings")));
    os_says(&mut h, (100.0, 80.0), (900.0, 600.0), false);
    hold_still(&mut h);
    os_says(&mut h, (400.0, 200.0), (700.0, 500.0), true);
    hold_still(&mut h);
    assert_eq!(edits(&h), vec![]);
}

/// Covers: [F-HIST-10] the content outlives its OS window: a window opened again that starts maximised (the first frame does
/// not report it yet) must not count as "un-maximised" and store a false flag.
#[test]
fn a_window_opened_again_is_a_new_baseline() {
    let mut h = harness(Rig::new(app(), remembered("HistorySettings")));
    os_says(&mut h, (0.0, 0.0), (1920.0, 1000.0), true);
    hold_still(&mut h);
    // The same content in a new OS window whose first frame does not say it is maximised yet
    let Rig { composed, window, .. } =
        std::mem::replace(h.state_mut(), Rig::new(app(), remembered("HistorySettings")));
    let mut again = harness(Rig::new(composed, window));
    os_says(&mut again, (100.0, 80.0), (900.0, 600.0), false);
    again.step();
    assert_eq!(edits(&again), vec![]);
}
