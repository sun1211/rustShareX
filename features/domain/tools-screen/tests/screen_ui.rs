//! One kittest per state of the screen colour picker overlay (S-CAP-02). Ported from
//! `$TS packages/ui-dom/test/color-picker-windows.test.tsx` (the screen colour picker half).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::{Arc, Mutex};
use sx_feature_tools_screen::screen_picker::{
    FrozenShot, PickMode, PickOutcome, PickerEnv, ScreenColorPickerService, ScreenFreezer,
    ScreenPickerOptions,
};
use sx_feature_tools_screen::ui::screen_model::{Followup, ScreenState, preview_position};
use sx_feature_tools_screen::ui::widgets::Look;
use sx_feature_tools_screen::ui::window::run_screen_frame;
use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A 200 x 100 picture where pixel (x, y) is (x, y, 7).
struct Freezer;

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        // Fill every pixel from its own coordinates
        let mut rgba = Vec::new();
        // Row by row
        for y in 0..100u8 {
            // Each column
            for x in 0..200u8 {
                rgba.extend([x, y, 7, 255]);
            }
        }
        vec![FrozenShot {
            width: 200,
            height: 100,
            rgba: Arc::new(rgba),
            scale_factor: 1.0,
            display: String::new(),
            origin: (0, 0),
        }]
    }
}

#[derive(Default)]
struct Env {
    magnifier_off: Mutex<bool>,
    copied: Mutex<Vec<String>>,
}

impl PickerEnv for Env {
    fn options(&self) -> ScreenPickerOptions {
        ScreenPickerOptions {
            format: "$HEX".to_owned(),
            format_ctrl: "$r255, $g255, $b255".to_owned(),
            info_text: "#$HEX".to_owned(),
            show_magnifier: !*self.magnifier_off.lock().unwrap(),
        }
    }
    fn copy_text(&self, text: &str) {
        self.copied.lock().unwrap().push(text.to_owned());
    }
    fn notify(&self, _text: &str) {}
}

struct Rig {
    state: ScreenState,
    followups: Vec<Followup>,
}

fn overlay(env: &Arc<Env>) -> (Harness<'static, Rig>, ScreenColorPickerService) {
    overlay_sized(env, vec2(200.0, 100.0))
}

/// The overlay on a window `size` points big.
fn overlay_sized(env: &Arc<Env>, size: egui::Vec2) -> (Harness<'static, Rig>, ScreenColorPickerService) {
    let picker = ScreenColorPickerService::new(Arc::new(Freezer), env.clone());
    assert!(picker.begin(PickMode::Copy));
    let mut h = Harness::builder().with_size(size).build_ui_state(
        |ui, r: &mut Rig| {
            sx_ui_kit::icons::install(ui.ctx());
            sx_ui_kit::fonts::install(ui.ctx());
            let look = Look {
                theme: &Theme::new(Mode::Dark, Accent::default_accent()),
                i18n: &I18n::new(),
            };
            let next = run_screen_frame(ui, &mut r.state, None, &look);
            // Every close is kept for the test
            if next != Followup::Stay {
                r.followups.push(next);
            }
        },
        Rig {
            state: ScreenState::new(picker.clone()),
            followups: Vec::new(),
        },
    );
    h.input_mut().focused = true;
    h.step();
    (h, picker)
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn send(h: &mut Harness<'static, Rig>, event: Event) {
    h.input_mut().events.push(event);
    // A couple of frames let the model see the event
    for _ in 0..2 {
        h.step();
    }
}

fn button(pos: Pos2, which: PointerButton, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button: which,
        pressed,
        modifiers,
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

fn info(h: &Harness<'static, Rig>) -> String {
    h.state().state.preview().unwrap().info_text
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02] the pointer shows the preview with magnifier, swatch and info text for the pixel under it
#[test]
fn the_pointer_shows_the_preview_for_the_pixel_under_it() {
    // Scenario: before any move there is no preview; a move to (10, 20) shows pixel (10, 20)
    let (mut h, _) = overlay(&Arc::new(Env::default()));
    assert!(has(&h, "s-cap-02"));
    assert!(!has(&h, "scp-preview"));
    send(&mut h, Event::PointerMoved(pos2(10.5, 20.5)));
    // Every preview part must appear
    for id in ["scp-preview", "scp-magnifier", "scp-swatch", "scp-info"] {
        assert!(has(&h, id), "missing {id}");
    }
    assert_eq!(info(&h), "#0A1407");
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02] the magnifier is left out when the option is off, and a pointer outside the picture keeps the last colour
#[test]
fn the_magnifier_follows_the_option_and_the_last_colour_stays_outside_the_picture() {
    // Scenario: option off, then the pointer leaves the picture
    let env = Arc::new(Env::default());
    *env.magnifier_off.lock().unwrap() = true;
    let (mut h, _) = overlay(&env);
    send(&mut h, Event::PointerMoved(pos2(10.5, 20.5)));
    assert!(has(&h, "scp-preview"));
    assert!(!has(&h, "scp-magnifier"));
    send(&mut h, Event::PointerMoved(pos2(500.0, 500.0)));
    assert_eq!(info(&h), "#0A1407");
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02] a left click picks the pressed pixel with Ctrl state from the release, then closes
#[test]
fn a_left_click_copies_the_pressed_pixel_and_ctrl_picks_the_other_format() {
    // Scenario: plain click copies Format; Ctrl on the release copies FormatCtrl
    let env = Arc::new(Env::default());
    let (mut h, picker) = overlay(&env);
    let at = pos2(10.5, 20.5);
    // The pointer picks the pixel under it
    send(&mut h, Event::PointerMoved(at));
    send(&mut h, button(at, PointerButton::Primary, true, Modifiers::NONE));
    send(&mut h, button(at, PointerButton::Primary, false, Modifiers::NONE));
    // The plain click copies the Format text
    assert_eq!(env.copied.lock().unwrap().as_slice(), ["0A1407"]);
    assert!(!picker.active());
    assert_eq!(h.state().followups, vec![Followup::Close]);
    let env = Arc::new(Env::default());
    let (mut h, _) = overlay(&env);
    send(&mut h, button(at, PointerButton::Primary, true, Modifiers::NONE));
    // Ctrl on the release selects the other format
    send(
        &mut h,
        button(
            at,
            PointerButton::Primary,
            false,
            Modifiers {
                ctrl: true,
                command: true,
                ..Modifiers::NONE
            },
        ),
    );
    assert_eq!(env.copied.lock().unwrap().as_slice(), ["10, 20, 7"]);
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02] right click cancels and closes; Esc does after the question
#[test]
fn right_click_and_escape_cancel() {
    // Scenario: one cancel per route, nothing is copied
    let env = Arc::new(Env::default());
    let (mut h, picker) = overlay(&env);
    send(
        &mut h,
        button(pos2(5.0, 5.0), PointerButton::Secondary, false, Modifiers::NONE),
    );
    assert_eq!(picker.outcome(), PickOutcome::Cancelled);
    assert_eq!(h.state().followups, vec![Followup::Close]);
    let (mut h, picker) = overlay_sized(&env, vec2(600.0, 400.0));
    send(&mut h, key(egui::Key::Escape, Modifiers::NONE));
    // Nothing is cancelled and nothing is picked while the question is open
    assert_ne!(picker.outcome(), PickOutcome::Cancelled);
    assert!(h.state().followups.is_empty());
    h.run();
    h.get_by(|n| n.author_id() == Some("s-escape-yes")).click();
    h.run();
    assert_eq!(picker.outcome(), PickOutcome::Cancelled);
    assert_eq!(h.state().followups, vec![Followup::Close]);
    assert!(env.copied.lock().unwrap().is_empty());
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02] arrows move the sampled pixel by one picture pixel, Shift by ten
#[test]
fn arrows_move_the_sampled_pixel_by_one_and_shift_by_ten() {
    // Scenario: start at (10, 20); Right, then Shift+Down
    let (mut h, _) = overlay(&Arc::new(Env::default()));
    send(&mut h, Event::PointerMoved(pos2(10.5, 20.5)));
    send(&mut h, key(egui::Key::ArrowRight, Modifiers::NONE));
    assert_eq!(info(&h), "#0B1407");
    send(&mut h, key(egui::Key::ArrowDown, Modifiers::SHIFT));
    assert_eq!(info(&h), "#0B1E07");
}

/// Covers: [F-T-04][FS-15-07][S-CAP-02] the preview sits right and below the pointer, flips near the edges and stays inside the window
#[test]
fn the_preview_flips_near_the_edges_and_stays_inside() {
    // Scenario: the four placements of the original
    assert_eq!(preview_position((10.0, 10.0), 500.0, 400.0), (28.0, 28.0));
    assert_eq!(preview_position((480.0, 10.0), 500.0, 400.0), (322.0, 28.0));
    assert_eq!(preview_position((10.0, 390.0), 500.0, 400.0), (28.0, 182.0));
    assert_eq!(preview_position((5.0, 5.0), 100.0, 100.0), (0.0, 0.0));
}

/// Covers: [UI-S-07-05] the card is the old one's (`$TS screen-color-picker-window.tsx`, picture `s-cap-02`): 140 wide and
/// as high as its parts, the 122 magnifier and the 22 high swatch 6 apart inside a 1 point frame and 6 of padding, and no
/// mark on the middle pixel of the magnifier
#[test]
fn the_preview_card_holds_its_parts_where_the_old_card_has_them() {
    let env = Arc::new(Env::default());
    let (mut h, _picker) = overlay_sized(&env, vec2(300.0, 200.0));
    send(&mut h, Event::PointerMoved(pos2(41.0, 31.0)));
    let painted = |h: &Harness<'static, Rig>| {
        h.output()
            .shapes
            .iter()
            .filter_map(|clipped| {
                // The card, its parts and their frames are all rectangles
                let egui::Shape::Rect(shape) = &clipped.shape else {
                    return None;
                };
                Some((shape.rect, shape.fill, shape.stroke.width))
            })
            .collect::<Vec<_>>()
    };
    let rects = painted(&h);
    let card = rects
        .iter()
        .find(|(r, ..)| r.min == pos2(59.0, 0.0) && (r.width() - 140.0).abs() < 0.5)
        .unwrap_or_else(|| panic!("no card at the pointer: {rects:?}"))
        .0;
    assert!((card.height() - 184.0).abs() < 1.5, "{card:?}");
    // The magnifier is 120 of pixels in a 1 point frame
    let magnifier = egui::Rect::from_min_size(pos2(66.0, 7.0), vec2(122.0, 122.0));
    assert!(
        rects
            .iter()
            .any(|(r, _, stroke)| *r == magnifier && *stroke == 1.0),
        "{rects:?}"
    );
    // The picture is 200 wide over 300 points (`frame.width / window.innerWidth`), so (41, 31) is its pixel (27, 20)
    let swatch = egui::Rect::from_min_size(pos2(66.0, 135.0), vec2(126.0, 22.0));
    let colour = egui::Color32::from_rgb(27, 20, 7);
    assert!(
        rects.iter().any(|(r, fill, _)| *r == swatch && *fill == colour),
        "{rects:?}"
    );
    let info = h.output().shapes.iter().find_map(|clipped| {
        // The one text of the card
        let egui::Shape::Text(text) = &clipped.shape else {
            return None;
        };
        Some(text.pos)
    });
    assert_eq!(info, Some(pos2(66.0, 163.0)));
    // A square of one magnified pixel drawn with a line would mark the middle: the old magnifier draws the pixels only
    assert!(
        !rects
            .iter()
            .any(|(r, _, stroke)| *stroke > 0.0 && r.width() < 12.0),
        "the middle pixel is outlined"
    );
}
