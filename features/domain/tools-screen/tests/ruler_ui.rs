//! One kittest per state of the ruler window (S-TOOL-24). Ported from `$TS packages/ui-dom/test/ruler-window.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::Arc;
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::ruler::RulerService;
use sx_feature_tools_screen::screen_picker::{FrozenShot, ScreenFreezer};
use sx_feature_tools_screen::ui::ruler_model::{Followup, RulerState};
use sx_feature_tools_screen::ui::widgets::Look;
use sx_feature_tools_screen::ui::window::run_ruler_frame;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::RecordingClipboard;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A 100 x 50 picture: columns 0..59 white, 60..99 black.
struct Freezer;

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        let mut rgba = Vec::new();
        // Row by row, white then black
        for _ in 0..50 {
            for x in 0..100 {
                // Left 60 columns are white, the rest black
                let v = if x < 60 { 255 } else { 0 };
                rgba.extend([v, v, v, 255]);
            }
        }
        vec![FrozenShot {
            width: 100,
            height: 50,
            rgba: Arc::new(rgba),
            scale_factor: 1.0,
            display: String::new(),
            origin: (0, 0),
        }]
    }
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-screen", TOOLS_SCREEN_EN).unwrap();
    i18n
}

struct Rig {
    state: RulerState,
    followups: Vec<Followup>,
}

/// A window `width` points wide over the 100 x 50 picture.
fn ruler(width: f32) -> (Harness<'static, Rig>, RulerService, Arc<RecordingClipboard>) {
    let clipboard = Arc::new(RecordingClipboard::default());
    let service = RulerService::new(Arc::new(Freezer), clipboard.clone());
    assert!(service.begin());
    // The window over the frozen picture
    let mut h = Harness::builder()
        .with_size(vec2(width, width / 2.0))
        .build_ui_state(
            |ui, r: &mut Rig| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let look = Look {
                    theme: &Theme::new(Mode::Dark, Accent::default_accent()),
                    i18n: &i18n(),
                };
                let next = run_ruler_frame(ui, &mut r.state, None, &look);
                // Every close is kept for the test
                if next != Followup::Stay {
                    r.followups.push(next);
                }
            },
            Rig {
                state: RulerState::new(service.clone()),
                followups: Vec::new(),
            },
        );
    h.input_mut().focused = true;
    h.step();
    (h, service, clipboard)
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn label(h: &Harness<'static, Rig>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .to_owned()
}

fn send(h: &mut Harness<'static, Rig>, event: Event) {
    h.input_mut().events.push(event);
    // A few frames let the model see the event
    for _ in 0..3 {
        h.step();
    }
}

fn button(pos: Pos2, which: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: which,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn key(key: egui::Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24] shows the frozen picture and the hover line under the pointer
#[test]
fn the_window_shows_the_frame_and_the_hover_line_under_the_pointer() {
    // Scenario: before any move there is no hover; a move into the white block shows its run
    let (mut h, _, _) = ruler(100.0);
    assert!(has(&h, "s-tool-24") && has(&h, "ruler-canvas"));
    assert!(!has(&h, "ruler-hover"));
    send(&mut h, Event::PointerMoved(pos2(10.5, 10.5)));
    assert_eq!(label(&h, "ruler-hover"), "60 px");
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24] pointer input is sent in picture pixels
#[test]
fn input_is_sent_in_picture_pixels() {
    // Scenario: a window half as wide as the picture; a click at (10, 5) is picture (20, 10)
    let (mut h, service, _) = ruler(50.0);
    send(&mut h, Event::PointerMoved(pos2(10.5, 5.5)));
    send(&mut h, button(pos2(10.5, 5.5), PointerButton::Primary, true));
    send(&mut h, button(pos2(10.5, 5.5), PointerButton::Primary, false));
    let line = service.view().unwrap().measurements[0];
    assert_eq!((line.sample.x, line.sample.y), (21, 11));
    assert_eq!(label(&h, "ruler-m-0"), "60 px");
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24] the wheel changes the tolerance and shows its pill
#[test]
fn the_wheel_changes_the_tolerance_and_shows_the_pill() {
    // Scenario: wheel up once
    let (mut h, service, _) = ruler(100.0);
    send(&mut h, Event::PointerMoved(pos2(10.5, 10.5)));
    send(
        &mut h,
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        },
    );
    assert_eq!(service.view().unwrap().tolerance, 1);
    assert_eq!(label(&h, "ruler-pill"), "Tolerance: 1%");
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24] each key maps to one input; Shift nudges 10 px; Esc closes
#[test]
fn each_key_maps_to_one_input_and_escape_closes() {
    // Scenario: keep a line, then press the keyboard map
    let (mut h, service, clip) = ruler(100.0);
    // Press and release keep a line at the pointer
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Primary, true));
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Primary, false));
    // Arrows nudge by one pixel, Shift by ten
    send(&mut h, key(egui::Key::ArrowDown, Modifiers::NONE));
    assert_eq!(service.view().unwrap().measurements[0].sample.y, 11);
    send(&mut h, key(egui::Key::ArrowUp, Modifiers::SHIFT));
    assert_eq!(service.view().unwrap().measurements[0].sample.y, 1);
    // V and Space switch the axis
    send(&mut h, key(egui::Key::V, Modifiers::NONE));
    assert_eq!(
        service.view().unwrap().axis,
        sx_tools_data::ruler::RulerAxis::Vertical
    );
    send(&mut h, key(egui::Key::Space, Modifiers::NONE));
    assert_eq!(
        service.view().unwrap().axis,
        sx_tools_data::ruler::RulerAxis::Horizontal
    );
    // Ctrl+C copies the measurement text
    send(&mut h, key(egui::Key::C, Modifiers::COMMAND));
    assert_eq!(clip.read_text().unwrap().as_deref(), Some("60 px"));
    send(&mut h, key(egui::Key::Delete, Modifiers::NONE));
    assert!(service.view().unwrap().measurements.is_empty());
    // Escape asks first, Enter on the question closes the window
    send(&mut h, key(egui::Key::Escape, Modifiers::NONE));
    h.run();
    assert!(has(&h, "s-escape") && h.state().followups.is_empty());
    send(&mut h, key(egui::Key::Enter, Modifiers::NONE));
    assert_eq!(h.state().followups, [Followup::Close]);
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24] right click on a measurement removes it, elsewhere it closes the window
#[test]
fn right_click_removes_a_measurement_or_closes() {
    // Scenario: keep a line, remove it by right click (stays open), right click again closes
    let (mut h, service, _) = ruler(100.0);
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Primary, true));
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Primary, false));
    assert_eq!(service.view().unwrap().measurements.len(), 1);
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Secondary, true));
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Secondary, false));
    assert!(service.view().unwrap().measurements.is_empty());
    assert!(h.state().followups.is_empty());
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Secondary, true));
    send(&mut h, button(pos2(10.5, 10.5), PointerButton::Secondary, false));
    assert_eq!(h.state().followups, [Followup::Close]);
}

/// Covers: [F-T-26][FS-15-11][S-TOOL-24] a drag draws its rectangle and the release keeps the snapped one with both sides
#[test]
fn a_drag_draws_its_rectangle_and_keeps_the_snapped_one() {
    // Scenario: drag over the white block
    let (mut h, _, _) = ruler(100.0);
    send(&mut h, Event::PointerMoved(pos2(5.5, 5.5)));
    send(&mut h, button(pos2(5.5, 5.5), PointerButton::Primary, true));
    send(&mut h, Event::PointerMoved(pos2(30.5, 20.5)));
    assert!(has(&h, "ruler-drag"));
    send(&mut h, button(pos2(30.5, 20.5), PointerButton::Primary, false));
    assert!(!has(&h, "ruler-drag"));
    assert_eq!(label(&h, "ruler-m-0"), "26 × 16 px");
}
