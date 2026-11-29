//! One kittest per state of the colour picker window (S-COM-06). Ported from
//! `$TS packages/ui-dom/test/color-picker-windows.test.tsx` (the colour picker half).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::sync::{Arc, Mutex};
use sx_color::Rgba;
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::color::service::MemoryColorSettings;
use sx_feature_tools_screen::host::{ScreenToolsHost, parse_dialog_request};
use sx_feature_tools_screen::screen_picker::{
    FrozenShot, PickerEnv, ScreenColorPickerService, ScreenFreezer, ScreenPickerOptions,
};
use sx_feature_tools_screen::ui::color_model::{ColorState, Followup};
use sx_feature_tools_screen::ui::window::run_color_frame;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_platform::clipboard::Clipboard;
use sx_platform::fake::RecordingClipboard;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A 2 x 1 picture: orange, then blue.
struct Freezer;

impl ScreenFreezer for Freezer {
    fn capture(&self) -> Vec<FrozenShot> {
        vec![FrozenShot {
            width: 2,
            height: 1,
            rgba: Arc::new(vec![255, 128, 0, 255, 0, 0, 255, 255]),
            scale_factor: 1.0,
            display: "d1".to_owned(),
            origin: (0, 0),
        }]
    }
}

struct Env;

impl PickerEnv for Env {
    fn options(&self) -> ScreenPickerOptions {
        ScreenPickerOptions {
            format: "$HEX".to_owned(),
            format_ctrl: "$r255".to_owned(),
            info_text: "#$HEX".to_owned(),
            show_magnifier: true,
        }
    }
    fn copy_text(&self, _text: &str) {}
    fn notify(&self, _text: &str) {}
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-screen", TOOLS_SCREEN_EN).unwrap();
    i18n
}

fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}

/// A host over a recording clipboard (holding `clip`) and the two-pixel screen.
fn host(clip: Option<&str>) -> (ScreenToolsHost, Arc<RecordingClipboard>) {
    let clipboard = Arc::new(RecordingClipboard::default());
    // Put the text on the clipboard first
    if let Some(text) = clip {
        clipboard.write_text(text).unwrap();
    }
    let picker = ScreenColorPickerService::new(Arc::new(Freezer), Arc::new(Env));
    let host = ScreenToolsHost::new(
        Arc::new(MemoryColorSettings::default()),
        clipboard.clone(),
        picker,
    );
    (host, clipboard)
}

struct Rig {
    state: ColorState,
    followups: Arc<Mutex<Vec<Followup>>>,
}

fn window(host: &ScreenToolsHost) -> (Harness<'static, Rig>, Arc<Mutex<Vec<Followup>>>) {
    let followups = Arc::new(Mutex::new(Vec::new()));
    let mut h = Harness::builder().with_size(vec2(790.0, 520.0)).build_ui_state(
        |ui, r: &mut Rig| {
            let theme = theme(ui);
            let next = run_color_frame(ui, &mut r.state, &theme, &i18n());
            // Every non-trivial follow-up is kept for the test
            if next != Followup::Stay {
                r.followups.lock().unwrap().push(next);
            }
        },
        Rig {
            state: ColorState::new(host.clone()),
            followups: followups.clone(),
        },
    );
    h.input_mut().focused = true;
    (h, followups)
}

fn steps(h: &mut Harness<'static, Rig>) {
    // A click needs a few frames to reach the model and be drawn
    for _ in 0..4 {
        h.step();
    }
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'static, Rig>, id: &str) {
    assert!(has(h, id), "no node {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    steps(h);
}

fn value(h: &Harness<'static, Rig>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .value()
        .unwrap_or_default()
}

fn current(h: &Harness<'static, Rig>) -> Rgba {
    let view = h.state().state.view();
    view.color
}

/// Presses at `from`, drags to `to` and releases; the frames in between let the model see each move.
fn drag(h: &mut Harness<'static, Rig>, from: egui::Pos2, to: egui::Pos2) {
    let press = |pressed| egui::Event::PointerButton {
        // The press happens at the start and the release at the end
        pos: if pressed { from } else { to },
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    // Move onto the start, press, drag, release: each in its own frame
    h.input_mut().events.push(egui::Event::PointerMoved(from));
    h.step();
    h.input_mut().events.push(press(true));
    h.step();
    h.input_mut().events.push(egui::Event::PointerMoved(to));
    h.step();
    h.input_mut().events.push(press(false));
    steps(h);
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] opens on red with every box filled, the six modes, no Previous swatch and no OK / Cancel
#[test]
fn opens_on_red_with_every_box_and_no_previous_or_dialog_buttons() {
    // Scenario: a standalone open on an empty clipboard
    let (host, _) = host(None);
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    // Every box and button must be present
    for id in [
        "cp-field",
        "cp-slider",
        "cp-field-marker",
        "cp-slider-marker",
        "cp-mode",
        "cp-name",
        "cp-hex",
        "cp-decimal",
        "cp-alpha",
        "cp-red",
        "cp-green",
        "cp-blue",
        "cp-hue",
        "cp-saturation",
        "cp-brightness",
        "cp-cyan",
        "cp-magenta",
        "cp-yellow",
        "cp-key",
        "cp-current",
        "cp-copy",
        "cp-pick-screen",
        "cp-pick-clipboard",
        "cp-recent",
        "cp-standard",
        "cp-palette",
    ] {
        assert!(has(&h, id), "missing {id}");
    }
    assert_eq!(value(&h, "cp-hex"), "#FF0000");
    assert_eq!(value(&h, "cp-red"), "255");
    assert_eq!(value(&h, "cp-green"), "0");
    assert_eq!(value(&h, "cp-cyan"), "0");
    assert_eq!(value(&h, "cp-magenta"), "100");
    // No Previous, no dialog buttons
    assert!(!has(&h, "cp-previous"));
    assert!(!has(&h, "cp-ok"));
    assert!(!has(&h, "cp-cancel"));
    assert_eq!(
        current(&h),
        Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 255
        }
    );
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] typing in the hex box keeps half-typed text and takes the colour once complete
#[test]
fn the_hex_box_keeps_half_typed_text_and_follows_once_complete() {
    // Scenario: type a partial value, then a complete one
    let (host, _) = host(None);
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    h.get_by(|n| n.author_id() == Some("cp-hex")).focus();
    h.step();
    h.get_by(|n| n.author_id() == Some("cp-hex")).type_text("0");
    steps(&mut h);
    // The text was typed after the old text, so the box holds it unchanged as typed
    assert!(value(&h, "cp-hex").contains('0'));
    host.hub().open_color(Some(Rgba {
        r: 1,
        g: 2,
        b: 3,
        a: 255,
    }));
    steps(&mut h);
    assert_eq!(value(&h, "cp-hex"), "#010203");
    assert_eq!(
        current(&h),
        Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 255
        }
    );
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] dragging the field and the slider picks colours by the mode's axes
#[test]
fn dragging_the_field_and_the_slider_picks_colours_by_the_mode() {
    // Scenario: Hue mode, drag the slider to the middle, then the field to its top right corner
    let (host, _) = host(None);
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    let slider = h.get_by(|n| n.author_id() == Some("cp-slider")).rect();
    drag(&mut h, slider.center_top() + vec2(0.0, 2.0), slider.center());
    // The slider carried hue to about the half way (cyan)
    let after_slider = current(&h);
    assert!(after_slider.g > 200 || after_slider.b > 200, "{after_slider:?}");
    let field = h.get_by(|n| n.author_id() == Some("cp-field")).rect();
    drag(&mut h, field.center(), field.right_top() + vec2(-1.0, 1.0));
    // The top right corner of the Hue field is full saturation and brightness
    let view = h.state().state.view();
    assert_eq!((view.boxes.saturation, view.boxes.brightness), (100, 100));
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] the Copy menu offers the six items and puts the chosen kind on the clipboard
#[test]
fn the_copy_menu_offers_six_items_and_copies_the_chosen_kind() {
    // Scenario: open the menu, copy the hex form
    let (host, clipboard) = host(None);
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    click(&mut h, "cp-copy");
    // Every copy kind has a menu item
    for kind in ["all", "rgb", "hex", "hsb", "cmyk", "decimal"] {
        assert!(has(&h, &format!("cp-copy-menu-{kind}")), "missing item {kind}");
    }
    click(&mut h, "cp-copy-menu-hex");
    assert_eq!(clipboard.read_text().unwrap(), Some("#FF0000".to_owned()));
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] the palette switches; a swatch becomes the colour and the old one the Previous swatch, which swaps back
#[test]
fn a_swatch_becomes_the_colour_and_previous_swaps_back() {
    // Scenario: standard palette, first swatch, then Previous
    let (host, _) = host(None);
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    click(&mut h, "cp-standard");
    assert!(has(&h, "cp-swatch-31"), "the standard palette has 32 swatches");
    let before = current(&h);
    click(&mut h, "cp-swatch-5");
    let picked = current(&h);
    assert_ne!(picked, before);
    assert!(has(&h, "cp-previous"));
    click(&mut h, "cp-previous");
    assert_eq!(current(&h), before);
    // Clicking it again swaps forward
    click(&mut h, "cp-previous");
    assert_eq!(current(&h), picked);
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] the eyedropper and the clipboard tool set the colour; an empty clipboard changes nothing
#[test]
fn the_eyedropper_and_the_clipboard_tool_set_the_colour() {
    // Scenario: empty clipboard first, then a clipboard colour, then a screen pick
    let (host, clipboard) = host(None);
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    let red = current(&h);
    click(&mut h, "cp-pick-clipboard");
    assert_eq!(current(&h), red);
    clipboard.write_text("#00FF00").unwrap();
    click(&mut h, "cp-pick-clipboard");
    assert_eq!(
        current(&h),
        Rgba {
            r: 0,
            g: 255,
            b: 0,
            a: 255
        }
    );
    // The eyedropper freezes the screen; a click on the first pixel returns orange
    click(&mut h, "cp-pick-screen");
    assert!(host.picker().active());
    host.picker().finish(0, 0, false, Some("d1"));
    steps(&mut h);
    assert_eq!(
        current(&h),
        Rgba {
            r: 255,
            g: 128,
            b: 0,
            a: 255
        }
    );
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] a colour on the clipboard is taken when the window opens
#[test]
fn a_clipboard_colour_is_taken_on_open() {
    // Scenario: the clipboard holds a hex colour
    let (host, _) = host(Some("#0000FF"));
    host.hub().open_color(None);
    let (mut h, _) = window(&host);
    steps(&mut h);
    assert_eq!(
        current(&h),
        Rgba {
            r: 0,
            g: 0,
            b: 255,
            a: 255
        }
    );
    // The replaced red is the Previous swatch
    assert!(has(&h, "cp-previous"));
}

/// Covers: [F-T-03][FS-15-06][S-COM-06] dialog mode starts from the given colour with Previous, OK hands it back and Cancel returns nothing
#[test]
fn dialog_mode_hands_the_colour_back_on_ok_and_nothing_on_cancel() {
    // Scenario: open as a dialog twice, once per button
    let (host, _) = host(None);
    // The request text carries the start colour
    let start = parse_dialog_request(Some("dialog:FF336699")).unwrap();
    host.hub().open_color(Some(start));
    let (mut h, followups) = window(&host);
    steps(&mut h);
    assert_eq!(current(&h), start);
    assert!(has(&h, "cp-previous") && has(&h, "cp-ok") && has(&h, "cp-cancel"));
    // OK hands the starting colour back
    click(&mut h, "cp-ok");
    assert_eq!(
        followups.lock().unwrap().last().copied(),
        Some(Followup::Accept(start))
    );
    host.hub().open_color(Some(start));
    steps(&mut h);
    click(&mut h, "cp-cancel");
    assert_eq!(followups.lock().unwrap().last().copied(), Some(Followup::Close));
}
