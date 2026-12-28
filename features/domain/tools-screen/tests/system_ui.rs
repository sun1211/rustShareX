//! One kittest per state of the system tool windows (S-TOOL-22 borderless, S-TOOL-23 inspect, S-TOOL-26 clipboard
//! viewer, S-TOOL-27 monitor test, S-TOOL-28 network monitor). Ported from `$TS window-tools-windows.test.tsx`,
//! `clipboard-monitor-windows.test.tsx`, `monitor-test-window.test.tsx`, `network-monitor-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::color::service::MemoryColorSettings;
use sx_feature_tools_screen::host::ScreenToolsHost;
use sx_feature_tools_screen::screen_picker::{
    FrozenShot, PickerEnv, ScreenColorPickerService, ScreenFreezer, ScreenPickerOptions,
};
use sx_feature_tools_screen::system::clipboard::ClipboardViewerService;
use sx_feature_tools_screen::system::hub::SystemTool;
use sx_feature_tools_screen::system::network::{NetworkMonitorService, Probe, ProbeResult};
use sx_feature_tools_screen::system::windows::{MemoryOptions, OptionsStore, WindowToolsService};
use sx_feature_tools_screen::system::{SystemTools, WindowPicker};
use sx_feature_tools_screen::ui::borderless_model::{BorderlessAction, BorderlessState};
use sx_feature_tools_screen::ui::clipboard_model::{ClipboardAction, ClipboardState};
use sx_feature_tools_screen::ui::inspect_model::{InspectAction, InspectState};
use sx_feature_tools_screen::ui::monitor_test_model::{
    Keys, MonitorTestAction, MonitorTestModel, key_actions,
};
use sx_feature_tools_screen::ui::network_model::NetworkState;
use sx_feature_tools_screen::ui::system_window::{
    Preview, run_borderless_frame, run_clipboard_frame, run_inspect_frame, run_monitor_test_frame,
    run_network_frame,
};
use sx_feature_tools_screen::ui::widgets::{Call, Look};
use sx_geometry::Rect;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::{RecordingClipboard, ScriptedWindowInspector};
use sx_platform::windows::WindowInfo;
use sx_tools_data::monitor_test::MonitorTestMode;
use sx_ui_kit::theme::{Accent, Mode, Theme};

struct Freezer;

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        Vec::new()
    }
}

struct PEnv;

impl PickerEnv for PEnv {
    fn options(&self) -> ScreenPickerOptions {
        ScreenPickerOptions::default()
    }
    fn copy_text(&self, _text: &str) {}
    fn notify(&self, _text: &str) {}
}

/// A probe that answers from a script; the last answer repeats.
struct Scripted(Mutex<Vec<ProbeResult>>);

impl Probe for Scripted {
    fn check(&self, _target: &str, _timeout_ms: u64) -> ProbeResult {
        let mut answers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // The last answer repeats
        if answers.len() > 1 {
            answers.remove(0)
        } else {
            answers[0]
        }
    }
}

/// A picker that answers one window.
struct FixedPicker;

impl WindowPicker for FixedPicker {
    fn pick(&self, _controls: bool) -> Option<String> {
        Some("1".to_owned())
    }
}

fn win(id: &str, title: &str, process: &str, parent: Option<&str>) -> WindowInfo {
    WindowInfo {
        id: id.to_owned(),
        title: title.to_owned(),
        process_name: process.to_owned(),
        bounds: Rect::new(10.0, 20.0, 300.0, 200.0),
        is_minimized: false,
        is_maximized: false,
        parent_id: parent.map(str::to_owned),
    }
}

struct World {
    host: ScreenToolsHost,
    system: SystemTools,
    clipboard: Arc<RecordingClipboard>,
    options: Arc<MemoryOptions>,
}

fn ok(ms: f64) -> ProbeResult {
    ProbeResult {
        ok: true,
        latency_ms: Some(ms),
    }
}

fn down() -> ProbeResult {
    ProbeResult {
        ok: false,
        latency_ms: None,
    }
}

/// A desktop of Notepad (with an Edit control) and a titleless ghost, an empty clipboard and a scripted probe.
fn world(answers: Vec<ProbeResult>, picker: bool) -> World {
    world_on(ScriptedWindowInspector::new(), answers, picker)
}

/// [`world`] over a desktop the test has already set up (its platform may refuse the window settings, like macOS).
fn world_on(desktop: ScriptedWindowInspector, answers: Vec<ProbeResult>, picker: bool) -> World {
    desktop.set_windows(
        vec![
            win("1", "Notepad", "notepad", None),
            win("2", "", "ghost", None),
            win("4", "Edit", "notepad", Some("1")),
        ],
        Some("1"),
    );
    let options = Arc::new(MemoryOptions::default());
    let windows = WindowToolsService::new(
        Arc::new(desktop.clone()),
        Arc::new(desktop),
        Arc::clone(&options) as Arc<dyn OptionsStore>,
    );
    let clipboard = Arc::new(RecordingClipboard::new());
    let viewer = ClipboardViewerService::new(Arc::clone(&clipboard) as Arc<dyn Clipboard>);
    // The clock starts at 2026-01-02 03:04 UTC and moves one second per read, so event times are predictable
    let ticks = Arc::new(Mutex::new(1_767_323_040_000_i64));
    let network = NetworkMonitorService::new(
        Arc::new(Scripted(Mutex::new(answers))),
        Arc::new(move || {
            let mut t = ticks.lock().unwrap_or_else(PoisonError::into_inner);
            *t += 1000;
            *t
        }),
        0,
    );
    let mut system = SystemTools::new(windows, viewer, network);
    // The pick is optional
    if picker {
        system = system.with_picker(Arc::new(FixedPicker));
    }
    let screen = ScreenColorPickerService::new(Arc::new(Freezer), Arc::new(PEnv));
    let host = ScreenToolsHost::new(
        Arc::new(MemoryColorSettings::default()),
        Arc::new(RecordingClipboard::default()),
        screen,
    )
    .with_system(system.clone());
    World {
        host,
        system,
        clipboard,
        options,
    }
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-screen", TOOLS_SCREEN_EN).unwrap();
    i18n
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn count<S>(h: &Harness<'static, S>, id: &str) -> usize {
    h.query_all_by(|n| n.author_id() == Some(id)).count()
}

fn label<S>(h: &Harness<'static, S>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .to_owned()
}

fn value<S>(h: &Harness<'static, S>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .value()
        .unwrap_or_default()
        .to_owned()
}

fn disabled<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn click<S>(h: &mut Harness<'static, S>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    // Give the click a few frames to reach the state
    for _ in 0..4 {
        h.step();
    }
}

fn settle<S>(h: &mut Harness<'static, S>) {
    for _ in 0..4 {
        h.step();
    }
}

fn theme() -> Theme {
    Theme::new(Mode::Dark, Accent::default_accent())
}

fn ids(calls: &[Call]) -> Vec<&'static str> {
    calls.iter().map(|c| c.id).collect()
}

// ---------------------------------------------------------------- borderless

struct BRig {
    state: BorderlessState,
    calls: Vec<Call>,
}

fn borderless(w: &World) -> Harness<'static, BRig> {
    // Open the tool, then draw it through the same frame function the shell window calls
    w.system.hub.set_open(SystemTool::Borderless, true);
    let mut h = Harness::builder().with_size(vec2(520.0, 520.0)).build_ui_state(
        |ui, r: &mut BRig| {
            let theme = theme();
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let i18n = i18n();
            let calls = run_borderless_frame(
                ui,
                &mut r.state,
                &Look {
                    theme: &theme,
                    i18n: &i18n,
                },
            );
            r.calls.extend(calls);
        },
        BRig {
            state: BorderlessState::new(w.host.clone()),
            calls: Vec::new(),
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] the window offers the list, the title, the three options and a disabled Toggle
#[test]
fn the_borderless_window_starts_empty_with_toggle_disabled() {
    // Scenario: a fresh window with no remembered title
    let h = borderless(&world(vec![ok(1.0)], false));
    // Every control of the spec is on screen
    for id in [
        "s-tool-22",
        "bw-list",
        "bw-title",
        "bw-remember",
        "bw-close",
        "bw-taskbar",
        "bw-toggle",
        "bw-hint",
    ] {
        assert!(has(&h, id), "{id}");
    }
    assert!(disabled(&h, "bw-toggle"));
    assert!(!has(&h, "bw-error"));
    assert_eq!(label(&h, "bw-toggle"), "Toggle borderless");
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] choosing a window fills the title and enables Toggle, which sends the title
#[test]
fn choosing_a_window_fills_the_title_and_toggle_sends_it() {
    // Scenario: the list holds Notepad (the titleless ghost is listed by its process); pick Notepad, click Toggle
    let mut h = borderless(&world(vec![ok(1.0)], false));
    let view = h.state().state.view();
    assert_eq!(view.entries.len(), 2);
    assert_eq!(view.entries[1], "Notepad (notepad)");
    h.state_mut().state.apply(BorderlessAction::Select(1));
    settle(&mut h);
    assert_eq!(value(&h, "bw-title"), "Notepad");
    assert!(!disabled(&h, "bw-toggle"));
    click(&mut h, "bw-toggle");
    let call = &h.state().calls[0];
    assert_eq!(call.id, "tools_screen.borderless.toggle");
    assert_eq!(call.params["title"], "Notepad");
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] every option change is saved through the options command
#[test]
fn an_option_change_is_saved() {
    // Scenario: Remember window title is on after one click; the other two follow
    let mut h = borderless(&world(vec![ok(1.0)], false));
    click(&mut h, "bw-remember");
    click(&mut h, "bw-close");
    click(&mut h, "bw-taskbar");
    assert_eq!(ids(&h.state().calls), ["tools_screen.borderless.options"; 3]);
    let last = &h.state().calls[2].params;
    assert_eq!(
        (
            last["remember_window_title"].as_bool(),
            last["auto_close_window"].as_bool(),
            last["exclude_taskbar_area"].as_bool()
        ),
        (Some(true), Some(true), Some(true))
    );
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] a refused toggle shows its reason and editing the title clears it
#[test]
fn a_refusal_is_shown_until_the_title_changes() {
    // Scenario: the hub holds an error; typing into the title removes it
    let w = world(vec![ok(1.0)], false);
    let mut h = borderless(&w);
    w.system.hub.set_error(Some(
        "Unable to find a window with the specified title.".to_owned(),
    ));
    settle(&mut h);
    assert_eq!(
        label(&h, "bw-error"),
        "Unable to find a window with the specified title."
    );
    h.state_mut().state.apply(BorderlessAction::Title("x".to_owned()));
    settle(&mut h);
    assert!(!has(&h, "bw-error"));
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-22] the remembered title and options fill the window when a session starts
#[test]
fn a_stored_title_is_shown_when_remembering() {
    // Scenario: remember is on with the title "Calc"
    let w = world(vec![ok(1.0)], false);
    w.options
        .set(sx_feature_tools_screen::system::windows::BorderlessOptions {
            remember_window_title: true,
            window_title: "Calc".to_owned(),
            ..Default::default()
        });
    let h = borderless(&w);
    assert_eq!(value(&h, "bw-title"), "Calc");
}

/// The borderless window as the old one opens: 580 x 520 (the harness keeps 8 px at every side).
fn borderless_at_old_size(w: &World) -> Harness<'static, BRig> {
    // The window opens at the standard size
    let mut h = borderless(w);
    h.set_size(vec2(596.0, 536.0));
    settle(&mut h);
    h
}

/// Where the node `id` is.
fn rect_of<S>(h: &Harness<'static, S>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Asserts that `rect` is `x`, `y`, `w` by `h` in the old window (+ the harness's 8 px) within 2 px.
fn assert_old_rect(rect: egui::Rect, (x, y, w, h): (f32, f32, f32, f32), what: &str) {
    let want = egui::Rect::from_min_size(egui::pos2(8.0 + x, 8.0 + y), vec2(w, h));
    // Each edge may be off by the rounding of the old picture only
    assert!(
        (rect.min - want.min).abs().max_elem() <= 2.0 && (rect.size() - want.size()).abs().max_elem() <= 2.0,
        "{what}: {rect:?}, the old window has {want:?}"
    );
}

/// The wide rectangles in the card colour, top to bottom: the cards of the window.
fn card_rects<S>(h: &Harness<'static, S>) -> Vec<egui::Rect> {
    let card = theme().palette().bg_card;
    let mut cards: Vec<egui::Rect> = h
        .output()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only rectangles can be cards
            if let egui::Shape::Rect(r) = &s.shape {
                // A card is the wide one in the card colour
                return (r.fill == card && r.rect.width() > 200.0).then_some(r.rect);
            }
            None
        })
        .collect();
    cards.sort_by(|a, b| a.top().partial_cmp(&b.top()).expect("numbers"));
    cards
}

/// The ink of the words `wanted`, as painted.
fn ink_of<S>(h: &Harness<'static, S>, wanted: &str) -> Option<egui::Color32> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The ink is the galley's own, or the shape's when the galley leaves it to the painter
            let ink = match t.galley.job.sections[0].format.color {
                egui::Color32::PLACEHOLDER => t.fallback_color,
                own => own,
            };
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some(ink);
        }
        None
    })
}

/// Where the words `wanted` were painted: the galley's own rectangle (a centred text has its anchor in the middle).
fn text_rect<S>(h: &Harness<'static, S>, wanted: &str) -> Option<egui::Rect> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The one with the wanted words
            return (t.galley.text() == wanted).then(|| t.galley.rect.translate(t.pos.to_vec2()));
        }
        None
    })
}

/// Covers: [UI-S-10-01] the borderless window is the old dialog: a 44 px tile with the title, the cards Window (list and title rows
/// side by side) and Options (three check boxes 30 px apart), the hint, and a footer band with Toggle borderless at its right (s-tool-22)
#[test]
fn borderless_shows_the_old_layout() {
    // Scenario: the window as it opens
    let h = borderless_at_old_size(&world(vec![ok(1.0)], false));
    // The tile and the two cards, 14 px apart, each as wide as the body's 20 px padding leaves
    assert_old_rect(rect_of(&h, "bw-icon"), (20.0, 18.0, 44.0, 44.0), "tile");
    let cards = card_rects(&h);
    assert!(cards.len() >= 2, "{cards:?}");
    assert_old_rect(cards[0], (20.0, 80.0, 540.0, 148.0), "Window card");
    assert_old_rect(cards[1], (20.0, 242.0, 540.0, 146.0), "Options card");
    // The list and the title box are on the right of their labels, 12 px apart, ending at the card's padding (x 543); the node of a
    // text box is inset by 9 px at each side of the box it stands for
    let (list, title) = (rect_of(&h, "bw-list"), rect_of(&h, "bw-title"));
    assert!((list.right() - (8.0 + 543.0)).abs() <= 2.0, "{list:?}");
    assert!((title.right() + 9.0 - (8.0 + 543.0)).abs() <= 3.0, "{title:?}");
    assert!(title.center().y - list.center().y > 40.0 && title.center().y - list.center().y < 52.0);
    // Three check boxes 30 px apart (18 px rows and the card's 12 px gap)
    let ys: Vec<f32> = ["bw-remember", "bw-close", "bw-taskbar"]
        .iter()
        .map(|id| rect_of(&h, id).center().y)
        .collect();
    assert!(
        (ys[1] - ys[0] - 30.0).abs() <= 1.5 && (ys[2] - ys[1] - 30.0).abs() <= 1.5,
        "{ys:?}"
    );
    // The hint is under the cards, 14 px below the second one
    let hint = rect_of(&h, "bw-hint");
    assert!((hint.top() - (8.0 + 402.0)).abs() <= 3.0, "{hint:?}");
    // The footer button ends at the footer's 20 px padding and is 34 high, the band's line is 461 px down
    assert_old_rect(
        rect_of(&h, "bw-toggle"),
        (395.0, 474.0, 165.0, 34.0),
        "Toggle borderless",
    );
}

/// Covers: [UI-S-10-02] the three options are check boxes (`Checkbox`), not switches (`LabeledSwitchRow` is only for the contact sheet
/// and the package overwrite), and Toggle borderless is the accent button once it works
#[test]
fn borderless_options_are_checkboxes_and_toggle_is_the_accent_button() {
    // Scenario: a window is chosen so that Toggle works
    let mut h = borderless_at_old_size(&world(vec![ok(1.0)], false));
    // Each of the three options
    for id in ["bw-remember", "bw-close", "bw-taskbar"] {
        let node = h.get_by(|n| n.author_id() == Some(id));
        assert_eq!(
            node.accesskit_node().role(),
            egui::accesskit::Role::CheckBox,
            "{id}"
        );
    }
    h.state_mut().state.apply(BorderlessAction::Select(1));
    settle(&mut h);
    let ink = theme().accent.foreground;
    assert_eq!(ink_of(&h, "Toggle borderless"), Some(ink));
}

/// Covers: [UI-S-10-44] a refused toggle is a line with the failure glyph inside the Window card, under the title box, and not
/// a line under the whole window
#[test]
fn a_refusal_is_a_line_inside_the_window_card() {
    // Scenario: the hub holds an error
    let w = world(vec![ok(1.0)], false);
    let mut h = borderless_at_old_size(&w);
    w.system
        .hub
        .set_error(Some("Unable to find a window.".to_owned()));
    settle(&mut h);
    let (error, title) = (rect_of(&h, "bw-error"), rect_of(&h, "bw-title"));
    let window_card = card_rects(&h)[0];
    // Under the title box and inside the card that holds it
    assert!(error.top() >= title.bottom() - 1.0, "{error:?} {title:?}");
    assert!(window_card.contains_rect(error), "{error:?} in {window_card:?}");
}

// ------------------------------------------------------------------- inspect

struct IRig {
    state: InspectState,
    calls: Vec<Call>,
}

fn inspect(w: &World) -> Harness<'static, IRig> {
    // Open the tool, then draw it through the same frame function the shell window calls
    w.system.hub.set_open(SystemTool::Inspect, true);
    let mut h = Harness::builder().with_size(vec2(640.0, 620.0)).build_ui_state(
        |ui, r: &mut IRig| {
            let theme = theme();
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let i18n = i18n();
            let calls = run_inspect_frame(
                ui,
                &mut r.state,
                &Look {
                    theme: &theme,
                    i18n: &i18n,
                },
            );
            r.calls.extend(calls);
        },
        IRig {
            state: InspectState::new(w.host.clone()),
            calls: Vec::new(),
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

/// Covers: [F-T-25][FS-15-11][S-TOOL-23] without a target the window says so and pick needs a picker
#[test]
fn the_inspect_window_starts_empty() {
    // Scenario: no target and no picker
    let h = inspect(&world(vec![ok(1.0)], false));
    assert_eq!(label(&h, "iw-title"), "No target selected");
    assert_eq!(
        label(&h, "iw-subtitle"),
        "Pick a window or control to inspect its properties"
    );
    assert!(has(&h, "iw-empty") && has(&h, "s-tool-23") && has(&h, "iw-list"));
    assert!(disabled(&h, "iw-pick-window") && disabled(&h, "iw-pick-control") && disabled(&h, "iw-copy"));
    assert!(!has(&h, "iw-topmost"));
}

/// Covers: [F-T-25][FS-15-11][S-TOOL-23] a window target shows its rows, settings and copies them
#[test]
fn a_window_target_shows_rows_and_settings() {
    // Scenario: Notepad is the target; Copy all sends the rows as text; the pick button works with a picker
    let w = world(vec![ok(1.0)], true);
    let mut h = inspect(&w);
    w.system.hub.set_target(Some("1".to_owned()));
    settle(&mut h);
    assert_eq!(label(&h, "iw-title"), "Notepad");
    assert_eq!(label(&h, "iw-subtitle"), "notepad");
    assert_eq!(label(&h, "iw-type"), "Window");
    assert!(has(&h, "iw-topmost") && has(&h, "iw-opacity") && has(&h, "iw-row-window-title"));
    assert!(!has(&h, "iw-empty"));
    // Copy all sends the property rows as one text
    click(&mut h, "iw-copy");
    let copy = h
        .state()
        .calls
        .iter()
        .find(|c| c.id == "tools_screen.inspect.copy")
        .expect("a copy");
    assert!(
        copy.params["text"]
            .as_str()
            .unwrap()
            .contains("Window title: Notepad")
    );
    click(&mut h, "iw-pick-window");
    assert!(ids(&h.state().calls).contains(&"tools_screen.inspect.pick"));
}

/// Covers: [F-T-25][FS-15-11][S-TOOL-23] where the OS refuses another app's window level and opacity (macOS), the switch and the
/// slider are disabled and say why; where it allows them, both are enabled and no note shows
/// Ported: `$TS` `window-tools-windows.tsx` (`disabled={isTopMostImpossible}`, the `iw-topmost-impossible` note, the opacity hint)
/// and `window-tools-service.test.ts` ("topMostImpossible", "opacitySupported").
#[test]
fn the_window_settings_are_disabled_where_the_platform_refuses_them() {
    // 1. A platform that allows both: enabled, no note
    let w = world(vec![ok(1.0)], true);
    let mut h = inspect(&w);
    w.system.hub.set_target(Some("1".to_owned()));
    settle(&mut h);
    assert!(!disabled(&h, "iw-topmost") && !disabled(&h, "iw-opacity"));
    assert!(!has(&h, "iw-topmost-impossible") && !has(&h, "iw-opacity-unsupported"));
    // 2. A platform that refuses both, like macOS: both disabled, with the reasons
    let desktop = ScriptedWindowInspector::new();
    desktop.refuse_window_settings();
    let w = world_on(desktop, vec![ok(1.0)], true);
    let mut h = inspect(&w);
    w.system.hub.set_target(Some("1".to_owned()));
    settle(&mut h);
    assert!(disabled(&h, "iw-topmost") && disabled(&h, "iw-opacity"));
    assert_eq!(
        label(&h, "iw-topmost-impossible"),
        "Not possible on macOS: there is no public API to keep another application's window always on top."
    );
    assert_eq!(
        label(&h, "iw-opacity-unsupported"),
        "Changing the opacity of a window is not supported on this platform"
    );
    // 3. Edge case: a click on the disabled switch sends nothing
    click(&mut h, "iw-topmost");
    assert!(!ids(&h.state().calls).contains(&"tools_screen.inspect.top_most"));
}

/// Covers: [F-T-25][FS-15-11][S-TOOL-23] a control has no window settings and a cleared target returns to empty
#[test]
fn a_control_target_hides_the_window_settings() {
    // Scenario: the Edit control, then nothing
    let w = world(vec![ok(1.0)], false);
    let mut h = inspect(&w);
    w.system.hub.set_target(Some("4".to_owned()));
    settle(&mut h);
    assert_eq!(label(&h, "iw-type"), "Control");
    assert!(!has(&h, "iw-topmost") && !has(&h, "iw-opacity"));
    w.system.hub.set_target(None);
    settle(&mut h);
    assert!(has(&h, "iw-empty"));
    // A refusal of the platform is shown on its own line
    w.system.hub.set_error(Some("refused".to_owned()));
    settle(&mut h);
    assert_eq!(label(&h, "iw-error"), "refused");
}

/// Covers: [F-T-25][FS-15-11][S-TOOL-23] the actions map to their commands
#[test]
fn the_inspect_actions_become_commands() {
    // Scenario: select, top most and opacity each produce one command
    let w = world(vec![ok(1.0)], true);
    let mut h = inspect(&w);
    let state = &mut h.state_mut().state;
    let select = state.apply(InspectAction::Select(1)).unwrap();
    assert_eq!(
        (select.id, select.params["id"].as_str()),
        ("tools_screen.inspect.target", Some("1"))
    );
    let top = state.apply(InspectAction::TopMost(true)).unwrap();
    assert_eq!(
        (top.id, top.params["on"].as_bool()),
        ("tools_screen.inspect.top_most", Some(true))
    );
    let opacity = state.apply(InspectAction::Opacity(55.4)).unwrap();
    assert_eq!(
        (opacity.id, opacity.params["percent"].as_i64()),
        ("tools_screen.inspect.opacity", Some(55))
    );
}

/// The inspect window as the old one opens: 940 x 650 (the harness keeps 8 px at every side).
fn inspect_at_old_size(w: &World) -> Harness<'static, IRig> {
    // The window opens at the standard size
    let mut h = inspect(w);
    h.set_size(vec2(956.0, 666.0));
    settle(&mut h);
    h
}

/// Covers: [UI-S-10-01] the inspect window is a toolbar over one column: Pick window, Pick control, a rule and the list on the bar;
/// the header card with its 44 px tile; the card Window information with Copy all and Refresh over the empty state (s-tool-23)
#[test]
fn inspect_shows_the_old_layout() {
    // Scenario: no target, a picker wired
    let h = inspect_at_old_size(&world(vec![ok(1.0)], true));
    // The bar: two small buttons 4 px apart, the rule, then the list 260 px wide
    assert_old_rect(
        rect_of(&h, "iw-pick-window"),
        (10.0, 9.0, 116.0, 28.0),
        "Pick window",
    );
    assert_old_rect(
        rect_of(&h, "iw-pick-control"),
        (130.0, 9.0, 112.0, 28.0),
        "Pick control",
    );
    assert_old_rect(rect_of(&h, "iw-list"), (259.0, 6.0, 260.0, 34.0), "list");
    // The two cards, 12 px apart, as wide as the 16 px of padding leave
    let cards = card_rects(&h);
    assert!(cards.len() >= 2, "{cards:?}");
    assert_old_rect(cards[0], (16.0, 63.0, 908.0, 70.0), "header card");
    assert_old_rect(cards[1], (16.0, 145.0, 908.0, 226.0), "information card");
    assert_old_rect(rect_of(&h, "iw-icon"), (29.0, 76.0, 44.0, 44.0), "tile");
    // Copy all and Refresh are 28 px high and 6 px apart
    let (copy, refresh) = (rect_of(&h, "iw-copy"), rect_of(&h, "iw-refresh"));
    assert_old_rect(copy, (33.0, 196.0, 90.0, 28.0), "Copy all");
    assert!((refresh.left() - copy.right() - 6.0).abs() <= 2.0 && (refresh.top() - copy.top()).abs() <= 1.0);
    // The empty state is centred in the card: its words are 303 px wide, from x 319 to 621 in the old picture, on the line 313 px down
    let words =
        text_rect(&h, "Pick a target to inspect its window properties").expect("the invitation is painted");
    assert!((words.center().x - (8.0 + 470.0)).abs() <= 4.0, "{words:?}");
    assert!((words.center().y - (8.0 + 313.5)).abs() <= 4.0, "{words:?}");
}

/// Covers: [UI-S-10-47] the header's title is over its subtitle (two lines in one column, 44 px high with the tile), not beside it
#[test]
fn the_header_title_is_over_its_subtitle() {
    // Scenario: no target
    let h = inspect_at_old_size(&world(vec![ok(1.0)], true));
    let at = |wanted: &str| text_rect(&h, wanted).expect("painted").min;
    let (title, subtitle) = (
        at("No target selected"),
        at("Pick a window or control to inspect its properties"),
    );
    // The same left edge (old picture: both start at x 86), the subtitle 16-18 px under the title
    assert!((title.x - subtitle.x).abs() <= 1.0, "{title:?} {subtitle:?}");
    assert!(
        subtitle.y - title.y > 12.0 && subtitle.y - title.y < 22.0,
        "{title:?} {subtitle:?}"
    );
    assert!((title.x - (8.0 + 86.0)).abs() <= 2.0, "{title:?}");
    // The two lines are centred on the 44 px tile: the column is 34 px high, 5 px under the tile's top
    let (first, second) = (
        text_rect(&h, "No target selected").expect("painted"),
        text_rect(&h, "Pick a window or control to inspect its properties").expect("painted"),
    );
    let column = (first.top() + second.bottom()) / 2.0;
    let tile = rect_of(&h, "iw-icon").center().y;
    assert!(
        (column - tile).abs() <= 2.0,
        "column centre {column}, tile centre {tile}"
    );
}

/// Covers: [UI-S-10-02] Pick window is the accent button once a picker is wired, Pick control stays plain
#[test]
fn pick_window_is_the_accent_button() {
    // Scenario: a picker is wired
    let h = inspect_at_old_size(&world(vec![ok(1.0)], true));
    let ink = theme().accent.foreground;
    assert_eq!(ink_of(&h, "Pick window"), Some(ink));
    assert_ne!(ink_of(&h, "Pick control"), Some(ink));
}

/// Covers: [UI-S-10-45] a property of the target is a label beside a read-only box, not one line of text: the box holds the value
/// and cannot be changed
#[test]
fn a_property_row_is_a_label_beside_a_value_box() {
    // Scenario: Notepad is the target
    let w = world(vec![ok(1.0)], true);
    let mut h = inspect_at_old_size(&w);
    w.system.hub.set_target(Some("1".to_owned()));
    settle(&mut h);
    let row = h.get_by(|n| n.author_id() == Some("iw-row-window-title"));
    let shown = row.accesskit_node().value().unwrap_or_default();
    // The box holds the value alone, and the name stands apart in front of it
    assert_eq!(shown, "Notepad");
    assert!(ink_of(&h, "Window title:").is_some());
    let name = text_rect(&h, "Window title:").expect("the name is painted").min;
    assert!(name.x < row.rect().left(), "{name:?} {:?}", row.rect());
}

// ----------------------------------------------------------------- clipboard

struct CRig {
    state: ClipboardState,
    preview: Preview,
    calls: Vec<Call>,
}

fn clipboard(w: &World) -> Harness<'static, CRig> {
    // Open the tool, then draw it through the same frame function the shell window calls
    w.system.hub.set_open(SystemTool::Clipboard, true);
    let mut h = Harness::builder().with_size(vec2(760.0, 520.0)).build_ui_state(
        |ui, r: &mut CRig| {
            let theme = theme();
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let i18n = i18n();
            let calls = run_clipboard_frame(
                ui,
                &mut r.state,
                &mut r.preview,
                &Look {
                    theme: &theme,
                    i18n: &i18n,
                },
            );
            r.calls.extend(calls);
        },
        CRig {
            state: ClipboardState::new(w.host.clone()),
            preview: Preview::default(),
            calls: Vec::new(),
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    // 8-bit RGBA, all white: the content does not matter, only that the preview can decode it
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![255u8; (width * height * 4) as usize])
        .unwrap();
    drop(writer);
    out
}

/// The clipboard viewer as the old one opens: 900 x 580 with "clipboard viewer text" on the clipboard (the harness keeps 8 px at every
/// side).
fn clipboard_at_old_size() -> Harness<'static, CRig> {
    // The text is the first format and is shown at once
    let w = world(vec![ok(1.0)], false);
    w.clipboard.write_text("clipboard viewer text").unwrap();
    let mut h = clipboard(&w);
    h.set_size(vec2(916.0, 596.0));
    settle(&mut h);
    h
}

/// Covers: [UI-S-10-01] the clipboard viewer is two panes as the old window: at the left the heading Formats with its count pill and the
/// list of formats down to the bottom, at the right the title with its detail, Refresh and Clear, over the text box (s-tool-26)
#[test]
fn clipboard_shows_the_old_layout() {
    // Scenario: text on the clipboard
    let h = clipboard_at_old_size();
    // The list is a frame 287 px wide from y 50 to the pane's padding, its first row inside the border and selected
    assert_old_rect(
        rect_of(&h, "cv-formats"),
        (16.0, 50.0, 287.0, 514.0),
        "format list",
    );
    assert_old_rect(
        rect_of(&h, "cv-format-text"),
        (17.0, 51.0, 285.0, 34.0),
        "text row",
    );
    // The count pill ends at the list's right edge, 22 px high on the heading's line
    let count = rect_of(&h, "cv-count");
    assert!(
        (count.right() - (8.0 + 303.0)).abs() <= 2.0 && (count.height() - 22.0).abs() <= 1.0,
        "{count:?}"
    );
    // Refresh and Clear are 28 px high, 8 px apart, the last ending at the pane's padding (x 884)
    let (refresh, clear) = (rect_of(&h, "cv-refresh"), rect_of(&h, "cv-clear"));
    assert!((clear.right() - (8.0 + 884.0)).abs() <= 2.0, "{clear:?}");
    assert!(
        (clear.left() - refresh.right() - 8.0).abs() <= 2.0,
        "{refresh:?} {clear:?}"
    );
    assert!((refresh.height() - 28.0).abs() <= 1.0 && (clear.height() - 28.0).abs() <= 1.0);
    assert!((refresh.top() - (8.0 + 19.0)).abs() <= 2.0, "{refresh:?}");
    // The text box is a frame 38 px high (two rows, no minimum) 8 px under the header; its node is the edit inside the frame's border
    // (1 px) and padding (2 px above and below, 10 px at the sides)
    let text = rect_of(&h, "cv-text");
    assert!((text.height() - 32.0).abs() <= 1.0, "{text:?}");
    assert!((text.top() - (8.0 + 58.0 + 3.0)).abs() <= 2.0, "{text:?}");
    assert!((text.left() - (8.0 + 336.0 + 11.0)).abs() <= 2.0, "{text:?}");
}

/// Covers: [UI-S-10-02] Clear is the danger button (`variant="danger"`): its words are in the error colour, Refresh stays plain
#[test]
fn clear_is_the_danger_button() {
    // Scenario: text on the clipboard
    let h = clipboard_at_old_size();
    let error = theme().palette().error;
    assert_eq!(ink_of(&h, "Clear"), Some(error));
    assert_ne!(ink_of(&h, "Refresh"), Some(error));
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] an empty clipboard shows no formats and says so
#[test]
fn an_empty_clipboard_is_announced() {
    // Scenario: nothing on the clipboard
    let h = clipboard(&world(vec![ok(1.0)], false));
    assert_eq!(label(&h, "cv-count"), "0 formats");
    assert!(has(&h, "cv-none") && has(&h, "s-tool-26"));
    assert_eq!(label(&h, "cv-message"), "The clipboard is empty");
    assert_eq!(label(&h, "cv-detail"), "Select a format to inspect its contents");
    assert_eq!(label(&h, "cv-title"), "Clipboard content");
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] text is the first format, shown read-only with its character count
#[test]
fn text_is_previewed_at_once() {
    // Scenario: "hello" on the clipboard
    let w = world(vec![ok(1.0)], false);
    w.clipboard.write_text("hello").unwrap();
    let h = clipboard(&w);
    assert_eq!(label(&h, "cv-count"), "1 formats");
    assert!(has(&h, "cv-format-text") && has(&h, "cv-text"));
    assert_eq!(label(&h, "cv-detail"), "Text / 5 characters");
    assert_eq!(value(&h, "cv-text"), "hello");
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] an image is previewed as a picture
#[test]
fn an_image_is_previewed_as_a_picture() {
    // Scenario: a 4 x 3 PNG
    let w = world(vec![ok(1.0)], false);
    w.clipboard.write_image(&png(4, 3)).unwrap();
    let mut h = clipboard(&w);
    settle(&mut h);
    assert!(has(&h, "cv-format-image") && has(&h, "cv-image"));
    assert_eq!(label(&h, "cv-detail"), "Image / 4 × 3 px");
}

/// Covers: [F-T-28][FS-15-12][S-TOOL-26] Clear empties the clipboard and the list follows
#[test]
fn clear_empties_the_clipboard_and_refreshes() {
    // Scenario: text, then Clear (the command runs here as the shell would), then the list is empty
    let w = world(vec![ok(1.0)], false);
    w.clipboard.write_text("hello").unwrap();
    let mut h = clipboard(&w);
    click(&mut h, "cv-clear");
    assert_eq!(ids(&h.state().calls), ["tools_screen.clipboard_viewer.clear"]);
    w.system.clipboard.clear();
    w.system.hub.wake();
    settle(&mut h);
    assert!(has(&h, "cv-none"));
    assert_eq!(label(&h, "cv-message"), "The clipboard is empty");
    // Refresh and a choice are local
    assert!(h.state_mut().state.apply(ClipboardAction::Refresh).is_none());
}

// ------------------------------------------------------------- monitor test

struct MRig {
    model: MonitorTestModel,
    now: Instant,
    closed: bool,
}

fn monitor_test() -> Harness<'static, MRig> {
    // The frame function gets the rig's own clock, so a test decides when time moves
    let mut h = Harness::builder().with_size(vec2(640.0, 480.0)).build_ui_state(
        |ui, r: &mut MRig| {
            let theme = theme();
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let i18n = i18n();
            r.closed |= run_monitor_test_frame(
                ui,
                &mut r.model,
                &Look {
                    theme: &theme,
                    i18n: &i18n,
                },
                r.now,
            );
        },
        MRig {
            model: MonitorTestModel::new(Instant::now()),
            now: Instant::now(),
            closed: false,
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-27] the panel shows the title, the five modes and the Grayscale brightness
#[test]
fn the_monitor_test_starts_in_grayscale_with_the_panel() {
    // Scenario: a fresh window
    let h = monitor_test();
    // The root node, the panel, its title and close button, the Grayscale box and the five mode buttons
    for id in [
        "s-tool-27",
        "mt-panel",
        "mt-title",
        "mt-close",
        "mt-gray",
        "mt-mode-grayscale",
        "mt-mode-rgb",
        "mt-mode-gradient",
        "mt-mode-pattern",
        "mt-mode-motion",
    ] {
        assert!(has(&h, id), "{id}");
    }
    assert_eq!(label(&h, "mt-title"), "Monitor test");
    assert_eq!(
        label(&h, "mt-subtitle"),
        "Choose a test pattern and adjust its properties"
    );
    assert_eq!(h.state().model.state().gray, 255);
}

/// Covers: [UI-S-10-01] the monitor test panel is the old card: 320 px wide (14 px of padding), the title over a two-line subtitle with
/// a 28 px close button at the right, the five mode chips in two rows of 28 px, and the field Brightness with its label above (s-tool-27)
#[test]
fn the_monitor_test_panel_is_the_old_card() {
    // Scenario: a fresh window in Grayscale
    let h = monitor_test();
    let panel = rect_of(&h, "mt-panel");
    // Everything is told from the panel's corner, as the old picture is cropped to the panel
    let at = |rect: egui::Rect| rect.translate(-panel.min.to_vec2());
    assert!((panel.width() - 320.0).abs() <= 1.0, "{panel:?}");
    assert!((panel.height() - 226.0).abs() <= 2.0, "{panel:?}");
    // The close button is a 28 px square at the right padding (x 277..305), centred on the 50 px head (y 26..54)
    let close = at(rect_of(&h, "mt-close"));
    assert!(
        (close.width() - 28.0).abs() <= 1.0 && (close.height() - 28.0).abs() <= 1.0,
        "{close:?}"
    );
    assert!(
        (close.right() - 305.0).abs() <= 2.0 && (close.top() - 26.0).abs() <= 2.0,
        "{close:?}"
    );
    // The chips: Grayscale, RGB and Gradient on the first row (y 77), Pattern and Motion under them (y 113), all 28 high
    let (gray, rgb, pattern) = (
        at(rect_of(&h, "mt-mode-grayscale")),
        at(rect_of(&h, "mt-mode-rgb")),
        at(rect_of(&h, "mt-mode-pattern")),
    );
    assert!(
        (gray.left() - 15.0).abs() <= 2.0 && (gray.top() - 77.0).abs() <= 2.0,
        "{gray:?}"
    );
    assert!((gray.height() - 28.0).abs() <= 1.0, "{gray:?}");
    assert!(
        (rgb.left() - gray.right() - 8.0).abs() <= 2.0 && (rgb.top() - gray.top()).abs() <= 1.0,
        "{rgb:?}"
    );
    assert!(
        (pattern.left() - 15.0).abs() <= 2.0 && (pattern.top() - 113.0).abs() <= 2.0,
        "{pattern:?}"
    );
    // The brightness box is 34 high and as wide as the panel's padding leaves it (x 15..305), its label above it
    let gray_box = at(rect_of(&h, "mt-gray"));
    assert!(
        (gray_box.center().y - (177.0 + 17.0)).abs() <= 3.0,
        "{gray_box:?}"
    );
    assert!(
        ink_of(&h, "Brightness").is_some(),
        "the label Brightness is painted"
    );
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-27] each mode button swaps the controls
#[test]
fn a_mode_button_shows_its_controls() {
    // Scenario: RGB, Gradient, Pattern and Motion in turn
    let mut h = monitor_test();
    click(&mut h, "mt-mode-rgb");
    assert!(
        has(&h, "mt-rgb")
            && has(&h, "mt-color")
            && has(&h, "mt-red")
            && has(&h, "mt-green")
            && has(&h, "mt-blue")
            && !has(&h, "mt-gray")
    );
    click(&mut h, "mt-mode-gradient");
    assert!(
        has(&h, "mt-gradient")
            && has(&h, "mt-gradient-direction")
            && has(&h, "mt-gradient-start")
            && has(&h, "mt-gradient-end")
    );
    click(&mut h, "mt-mode-pattern");
    assert!(has(&h, "mt-pattern") && has(&h, "mt-cell") && has(&h, "mt-pattern-kind"));
    click(&mut h, "mt-mode-motion");
    assert!(has(&h, "mt-motion") && has(&h, "mt-speed") && has(&h, "mt-motion-direction"));
    assert_eq!(h.state().model.state().motion_speed, 500.0);
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-27] Space hides the panel, the arrows step the modes and Esc closes
#[test]
fn the_keys_drive_the_window() {
    // Scenario: right arrow, left arrow, Space twice, Esc
    let mut h = monitor_test();
    // Right moves Grayscale → Rgb, Left moves back
    h.key_press(egui::Key::ArrowRight);
    settle(&mut h);
    assert_eq!(h.state().model.state().mode, MonitorTestMode::Rgb);
    h.key_press(egui::Key::ArrowLeft);
    settle(&mut h);
    assert_eq!(h.state().model.state().mode, MonitorTestMode::Grayscale);
    // Space hides the panel, the second Space shows it again
    h.key_press(egui::Key::Space);
    settle(&mut h);
    assert!(!has(&h, "mt-panel"));
    h.key_press(egui::Key::Space);
    settle(&mut h);
    assert!(has(&h, "mt-panel"));
    // The window stays open until Esc and Yes on its question
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(!h.state().closed);
    click(&mut h, "s-escape-yes");
    assert!(h.state().closed);
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-27] the close button closes
#[test]
fn the_close_button_closes() {
    // Scenario: one click
    let mut h = monitor_test();
    click(&mut h, "mt-close");
    assert!(h.state().closed);
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-27] the wheel changes the Motion speed by 50 and the cell size is clamped
#[test]
fn the_wheel_and_the_cell_size_are_clamped() {
    // Scenario: Motion at 500 gets a wheel up (450) and a wheel down (500); the cell size 500 becomes 100
    let mut model = MonitorTestModel::new(Instant::now());
    model.apply(MonitorTestAction::Mode(MonitorTestMode::Motion));
    model.apply(MonitorTestAction::Wheel(-100.0));
    assert_eq!(model.state().motion_speed, 450.0);
    model.apply(MonitorTestAction::Wheel(100.0));
    assert_eq!(model.state().motion_speed, 500.0);
    model.apply(MonitorTestAction::Cell(500.0));
    assert_eq!(model.state().pattern_size, 100);
    // Keys map to actions in a fixed order
    let actions = key_actions(Keys {
        escape: true,
        left: true,
        wheel: 1.0,
        ..Keys::default()
    });
    assert_eq!(
        actions,
        [
            MonitorTestAction::Close,
            MonitorTestAction::Step(-1),
            MonitorTestAction::Wheel(1.0)
        ]
    );
}

/// Covers: [F-T-24][FS-15-11][S-TOOL-27] the panel hides after three idle seconds and returns on movement
#[test]
fn the_panel_hides_when_idle() {
    // Scenario: 3 s without movement hides it; movement shows it again
    let start = Instant::now();
    let mut model = MonitorTestModel::new(start);
    model.tick(start + std::time::Duration::from_millis(2900), false, 0.0);
    assert!(model.state().controls_visible);
    model.tick(start + std::time::Duration::from_millis(3000), false, 0.0);
    assert!(!model.state().controls_visible);
    model.tick(start + std::time::Duration::from_millis(3100), true, 0.0);
    assert!(model.state().controls_visible);
}

// ------------------------------------------------------------------- network

struct NRig {
    state: NetworkState,
    calls: Vec<Call>,
}

fn network(w: &World) -> Harness<'static, NRig> {
    // Open the tool, then draw it through the same frame function the shell window calls
    w.system.hub.set_open(SystemTool::Network, true);
    let mut h = Harness::builder().with_size(vec2(760.0, 900.0)).build_ui_state(
        |ui, r: &mut NRig| {
            let theme = theme();
            theme.apply(ui.ctx());
            sx_ui_kit::icons::install(ui.ctx());
            let i18n = i18n();
            let calls = run_network_frame(
                ui,
                &r.state,
                &Look {
                    theme: &theme,
                    i18n: &i18n,
                },
            );
            r.calls.extend(calls);
        },
        NRig {
            state: NetworkState::new(w.host.clone()),
            calls: Vec::new(),
        },
    );
    h.input_mut().focused = true;
    h.step();
    h
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] a new monitor says checking, shows empty tiles and no events
#[test]
fn a_new_monitor_shows_checking_and_no_events() {
    // Scenario: nothing checked yet
    let h = network(&world(vec![ok(1.0)], false));
    assert_eq!(label(&h, "nm-status"), "Checking...");
    assert!(
        has(&h, "s-tool-28")
            && has(&h, "nm-target")
            && has(&h, "nm-interval")
            && has(&h, "nm-range")
            && has(&h, "nm-start")
    );
    assert_eq!(label(&h, "nm-no-events"), "No connection changes recorded yet.");
    assert!(disabled(&h, "nm-copy") && disabled(&h, "nm-clear") && !disabled(&h, "nm-open-log"));
    assert_eq!(label(&h, "nm-disconnects"), "0");
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] checks fill the tiles, the chart and the event list
#[test]
fn checks_fill_the_tiles_chart_and_events() {
    // Scenario: two good checks, then an outage of two failures
    let w = world(vec![ok(10.0), ok(20.0), down(), down()], false);
    // One round per scripted answer
    for _ in 0..4 {
        w.system.network.round();
    }
    let mut h = network(&w);
    settle(&mut h);
    assert_eq!(label(&h, "nm-status"), "Disconnected.");
    assert_eq!(label(&h, "nm-disconnects"), "1");
    assert!(has(&h, "nm-chart-line") && has(&h, "nm-events"));
    assert_eq!(count(&h, "nm-event"), 2);
    assert!(!has(&h, "nm-no-events"));
    assert!(!disabled(&h, "nm-copy"));
    assert!(count(&h, "nm-chart-failure") >= 1);
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] the event rows show the local date and the status newest first
#[test]
fn an_event_row_shows_the_date_and_status() {
    // Scenario: one Connected event at 2026-01-02 03:04:xx UTC with no offset
    let w = world(vec![ok(1.0)], false);
    w.system.network.round();
    let h = network(&w);
    let row = label(&h, "nm-event");
    assert!(
        row.starts_with("2026-01-02 03:04:") && row.ends_with("Connected."),
        "{row}"
    );
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] Start and Pause follow the monitoring state and the buttons send commands
#[test]
fn the_buttons_send_their_commands() {
    // Scenario: Start while idle, Open log, Copy and Clear with an event
    let w = world(vec![ok(1.0)], false);
    w.system.network.round();
    let mut h = network(&w);
    click(&mut h, "nm-start");
    click(&mut h, "nm-copy");
    click(&mut h, "nm-clear");
    click(&mut h, "nm-open-log");
    assert_eq!(
        ids(&h.state().calls),
        [
            "tools_screen.network_monitor.start",
            "tools_screen.network_monitor.copy",
            "tools_screen.network_monitor.clear",
            "tools_screen.network_monitor.open_log",
        ]
    );
    // Choices map the index to the stable id
    let target = h
        .state_mut()
        .state
        .apply(sx_feature_tools_screen::ui::network_model::NetworkAction::Target(
            1,
        ))
        .unwrap();
    assert_eq!(target.id, "tools_screen.network_monitor.target");
    assert!(target.params["id"].is_string());
}

/// Covers: [F-T-30][FS-15-11][S-TOOL-28] a running monitor offers Pause instead of Start
#[test]
fn a_running_monitor_offers_pause() {
    // Scenario: begin marks it running without starting the worker
    let w = world(vec![ok(1.0)], false);
    assert!(w.system.network.begin());
    let h = network(&w);
    assert!(has(&h, "nm-pause") && !has(&h, "nm-start"));
}
