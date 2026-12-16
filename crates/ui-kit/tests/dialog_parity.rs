//! D: the confirmation card has the anatomy and the behaviour of the Electron dialog (`$TS packages/ui-dom/src/primitives/dialog.tsx`,
//! `sharex-design.html:455-462`): a head with the tile and the title, the message, the answers on the right of a footer bar;
//! focus goes to the named button or to the card; Escape and the scrim answer `cancel` only when it is set; Enter acts on the
//! focused button only. The card is drawn in an offscreen egui frame and read back through the AccessKit tree.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::widgets::{ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, confirm_dialog};

/// The answers of a "Cancel / Upload" question, as the debug-log upload asks it (plan D-4 row 1).
const ANSWERS: [ConfirmButton<'static>; 2] = [
    ConfirmButton {
        id: "s-cancel",
        label: "Cancel",
        variant: ButtonVariant::Default,
        icon: None,
    },
    ConfirmButton {
        id: "s-upload",
        label: "Upload",
        variant: ButtonVariant::Primary,
        icon: Some(Icon::CloudUpload),
    },
];

/// What a test changes between runs: which answers Escape gives and which button has the focus.
#[derive(Clone, Copy)]
struct Rules {
    cancel: Option<usize>,
    focus: Option<usize>,
}

/// What the frame produced.
#[derive(Default)]
struct Seen {
    answer: Option<usize>,
}

/// Opens the confirmation with `rules` in an 800 x 600 window and runs a few frames.
fn open(rules: Rules) -> Harness<'static, Seen> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(800.0, 600.0))
        .build_ui_state(
            move |ui, seen: &mut Seen| {
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                let spec = ConfirmSpec {
                    id: "s-dlg",
                    title: "Upload debug log?",
                    message: "The log is sent to the configured destination.",
                    icon: Icon::TriangleAlert,
                    tone: TileTone::Warning,
                    width: 440.0,
                    size: 13.0,
                    muted: false,
                    buttons: &ANSWERS,
                    cancel: rules.cancel,
                    focus: rules.focus,
                };
                // Keep the first answer of the run
                if let Some(answer) = confirm_dialog(ui.ctx(), &theme, &spec) {
                    seen.answer.get_or_insert(answer);
                }
            },
            Seen::default(),
        );
    harness.run();
    harness.run();
    harness
}

/// The bounds of the node with the stable id `id`.
fn bounds(harness: &Harness<'static, Seen>, id: &str) -> egui::Rect {
    let b = harness
        .get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .bounding_box()
        .unwrap();
    egui::Rect::from_min_max(
        Pos2::new(b.x0 as f32, b.y0 as f32),
        Pos2::new(b.x1 as f32, b.y1 as f32),
    )
}

/// Whether the node with the stable id `id` has the keyboard focus.
fn has_focus(harness: &Harness<'static, Seen>, id: &str) -> bool {
    harness
        .get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_focused()
}

/// Covers: [D-1] a 440 px card centred in an 800 px window spans 180..620, so inside its 1 px border and 20 px of padding the
/// head's title starts after the 44 px tile and the 14 px gap (181 + 20 + 44 + 14 = 259); the answers sit in the footer 8 px
/// apart in the order of the list, the last one 20 px from the right edge (620 - 1 - 20 = 599) and all 34 px high.
#[test]
fn the_head_and_the_answers_follow_the_card_geometry() {
    let harness = open(Rules {
        cancel: Some(0),
        focus: None,
    });
    // The title is a real node whose left edge is the head's text column
    let title = harness
        // The dialog container has the same accessible name; the head's text is the label
        .get_by_role_and_label(egui::accesskit::Role::Label, "Upload debug log?")
        .accesskit_node()
        .bounding_box()
        .unwrap();
    assert!((title.x0 - 259.0).abs() < 0.5, "the title starts at {}", title.x0);
    let (cancel, upload) = (bounds(&harness, "s-cancel"), bounds(&harness, "s-upload"));
    // The list order is the screen order, left to right
    assert!(
        cancel.left() < upload.left(),
        "cancel {cancel:?} upload {upload:?}"
    );
    assert!((upload.left() - cancel.right() - 8.0).abs() < 0.5, "the gap");
    assert!(
        (upload.right() - 599.0).abs() < 0.5,
        "the right padding: upload {upload:?}"
    );
    assert!((upload.height() - 34.0).abs() < 0.5 && (cancel.height() - 34.0).abs() < 0.5);
}

/// Covers: [D-2] Escape answers the cancel button when `cancel` is set.
#[test]
fn escape_answers_the_cancel_button() {
    let mut harness = open(Rules {
        cancel: Some(0),
        focus: None,
    });
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().answer, Some(0));
}

/// Covers: [D-2] a card without `cancel` cannot be dismissed: Escape and a press on the scrim do nothing.
#[test]
fn a_dismiss_proof_card_ignores_escape_and_the_scrim() {
    // Escape first, then a press in the top-left corner (the scrim)
    let mut harness = open(Rules {
        cancel: None,
        focus: None,
    });
    harness.key_press(Key::Escape);
    harness.run();
    click_at(&mut harness, Pos2::new(5.0, 5.0));
    assert_eq!(harness.state().answer, None);
}

/// Presses and releases the primary button at `pos`.
fn click_at(harness: &mut Harness<'static, Seen>, pos: Pos2) {
    harness.event(Event::PointerMoved(pos));
    // Press, then release
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        });
    }
    harness.run();
}

/// Covers: [D-2] a press on the scrim answers `cancel`; a press inside the card does not.
#[test]
fn the_scrim_cancels_and_the_card_does_not() {
    // A press inside the card first
    // Then a press on the scrim in a fresh run
    let mut inside = open(Rules {
        cancel: Some(0),
        focus: None,
    });
    // The middle of the window is inside the centred card
    click_at(&mut inside, Pos2::new(400.0, 300.0));
    assert_eq!(
        inside.state().answer,
        None,
        "a press inside the card must not cancel"
    );
    let mut outside = open(Rules {
        cancel: Some(0),
        focus: None,
    });
    click_at(&mut outside, Pos2::new(5.0, 5.0));
    assert_eq!(outside.state().answer, Some(0), "a press on the scrim cancels");
}

/// Covers: [D-2] with no button named the card itself has the focus, and Enter then answers nothing (Electron has no global
/// default button).
#[test]
fn without_a_named_button_the_card_has_the_focus_and_enter_does_nothing() {
    // Opened with no button named
    // Enter has no default button to press
    let mut harness = open(Rules {
        cancel: Some(0),
        focus: None,
    });
    assert!(has_focus(&harness, "s-dlg"), "the card must have the focus");
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().answer, None);
}

/// Covers: [D-2] the named button has the focus on open and Enter presses it.
#[test]
fn the_named_button_has_the_focus_and_enter_presses_it() {
    // Opened with the second button named
    // Enter presses the focused button
    let mut harness = open(Rules {
        cancel: Some(0),
        focus: Some(1),
    });
    assert!(
        has_focus(&harness, "s-upload"),
        "the Upload button must have the focus"
    );
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(harness.state().answer, Some(1));
}

/// Covers: [D-2] Tab wraps inside the card: from the last button it goes back to the first, and Shift+Tab goes the other way.
#[test]
fn tab_wraps_inside_the_card() {
    let mut harness = open(Rules {
        cancel: Some(0),
        focus: Some(1),
    });
    // Forward from the last button (Upload) lands on the first (Cancel)
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        has_focus(&harness, "s-cancel"),
        "Tab from the last button must wrap to the first"
    );
    // Backward from the first lands on the last
    harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
    harness.run();
    assert!(
        has_focus(&harness, "s-upload"),
        "Shift+Tab from the first button must wrap to the last"
    );
}

/// Covers: [D-1] the card has the design's chrome: the strong border colour and the large shadow.
#[test]
fn the_card_has_the_strong_border_and_the_large_shadow() {
    use sx_ui_kit::widgets::{OverlayCardSpec, TileTone, overlay_card};
    // The card is drawn in the modal's own layer, so its shapes are read from the frame output
    let ctx = egui::Context::default();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(&ctx);
    icons::install(&ctx);
    // An area is sized on its first pass, drawn on the second and fades in over a few more
    let mut shapes: Vec<egui::Shape> = Vec::new();
    // Frames far enough apart in time for the modal to finish fading in
    for pass in 0..8 {
        // The time moves on so that the fade-in of the modal finishes
        let input = egui::RawInput {
            time: Some(f64::from(pass) * 0.25),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let spec = OverlayCardSpec {
                id: "s-plain",
                title: "Plain",
                width: 300.0,
                icon: icons::Icon::Settings,
                tone: TileTone::Accent,
                subtitle: None,
                head: false,
                close_id: None,
                close_label: "",
                dismissable: true,
                role: egui::accesskit::Role::Dialog,
                child_focus: false,
            };
            overlay_card(ui.ctx(), &theme, &spec, |ui, _| ui.label("Body"), |_, _| ());
        });
        // egui insists that texture deltas are applied or cleared before they are dropped
        output.textures_delta.clear();
        shapes = output.shapes.into_iter().map(|clipped| clipped.shape).collect();
    }
    // Nested lists are unpacked so that every rectangle is seen
    let shapes: Vec<egui::Shape> = shapes.into_iter().flat_map(flatten).collect();
    // The card's frame: a rectangle stroked with the strong border colour
    let strong = theme.palette().border_strong;
    let card = shapes.iter().any(|shape| {
        // Only rectangles carry the frame
        let egui::Shape::Rect(r) = shape else { return false };
        r.stroke.color == strong && r.stroke.width == 1.0
    });
    assert!(card, "no rectangle with the strong 1 px border");
    // The shadow: a blurred rectangle of 40 px
    let shadow = shapes.iter().any(|shape| {
        // Only rectangles carry the shadow
        let egui::Shape::Rect(r) = shape else { return false };
        r.blur_width == 40.0
    });
    assert!(shadow, "no 40 px blurred shadow under the card");
}

/// Covers: [UI-F-11-01] a card without a footer is as tall as its head and body, even when that is more than the 400 points egui
/// gives a new area: head 68 + body padding 12 + 16 + a 600 high body + the two borders = 698.
/// Spec: the old start screen is a 440 high card with no footer (`dialogs.tsx:176`); a card must not be cut at the area's default size.
#[test]
fn a_tall_card_without_a_footer_is_not_cut_short() {
    use sx_ui_kit::widgets::{OverlayCardSpec, TileTone, overlay_card_plain};
    let ctx = egui::Context::default();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(&ctx);
    icons::install(&ctx);
    let strong = theme.palette().border_strong;
    let mut height = 0.0_f32;
    // Frames far enough apart in time for the modal to finish fading in
    for pass in 0..8 {
        let input = egui::RawInput {
            time: Some(f64::from(pass) * 0.25),
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(1000.0, 900.0),
            )),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let spec = OverlayCardSpec {
                id: "s-tall",
                title: "Tall",
                width: 400.0,
                icon: icons::Icon::Settings,
                tone: TileTone::Accent,
                subtitle: None,
                head: true,
                close_id: None,
                close_label: "",
                dismissable: true,
                role: egui::accesskit::Role::Dialog,
                child_focus: false,
            };
            // A body that is 600 points high
            overlay_card_plain(ui.ctx(), &theme, &spec, |ui, _| {
                ui.allocate_space(egui::Vec2::new(10.0, 600.0));
            });
        });
        // egui insists that texture deltas are applied or cleared before they are dropped
        output.textures_delta.clear();
        let shapes: Vec<egui::Shape> = output.shapes.into_iter().flat_map(|c| flatten(c.shape)).collect();
        // The card's frame is the rectangle stroked with the strong border colour
        height = shapes
            .iter()
            .filter_map(|shape| {
                // Only a rectangle can be the frame
                let egui::Shape::Rect(r) = shape else {
                    return None;
                };
                (r.stroke.color == strong && r.stroke.width == 1.0).then(|| r.rect.height())
            })
            .fold(height, f32::max);
    }
    assert!((height - 698.0).abs() < 2.0, "card height {height}");
}

/// The shapes of `shape`, nested lists unpacked.
fn flatten(shape: egui::Shape) -> Vec<egui::Shape> {
    // A list holds more shapes; everything else is one
    if let egui::Shape::Vec(inner) = shape {
        return inner.into_iter().flat_map(flatten).collect();
    }
    vec![shape]
}

/// Covers: [D-4 row 7] a `.popup` dialog is padded 12 px, has the strong border and the medium (24 px) shadow, not the card's 40 px.
#[test]
fn the_popup_has_twelve_pixels_of_room_and_the_medium_shadow() {
    use sx_ui_kit::widgets::{DialogSpec, popup_dialog};
    let ctx = egui::Context::default();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(&ctx);
    icons::install(&ctx);
    // Frames far enough apart for the modal to finish fading in
    let mut shapes: Vec<egui::Shape> = Vec::new();
    // Frames far enough apart in time for the modal to finish fading in
    for pass in 0..8 {
        let input = egui::RawInput {
            time: Some(f64::from(pass) * 0.25),
            ..egui::RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let spec = DialogSpec {
                id: "s-popup",
                title: "Popup",
                width: 380.0,
                dismissable: true,
                role: egui::accesskit::Role::Dialog,
                child_focus: false,
            };
            popup_dialog(ui.ctx(), &theme, &spec, |ui| ui.label("Body"));
        });
        output.textures_delta.clear();
        shapes = output.shapes.into_iter().map(|clipped| clipped.shape).collect();
    }
    let shapes: Vec<egui::Shape> = shapes.into_iter().flat_map(flatten).collect();
    let rects: Vec<&egui::epaint::RectShape> = shapes
        .iter()
        .filter_map(|shape| {
            // Only rectangles
            let egui::Shape::Rect(r) = shape else { return None };
            Some(r)
        })
        .collect();
    // The frame: the strong border, 380 px wide in all (`box-sizing: border-box`: 12 px of padding and the borders inside)
    let strong = theme.palette().border_strong;
    let frame = rects
        .iter()
        .find(|r| r.stroke.color == strong && r.stroke.width == 1.0)
        .expect("a rectangle with the strong 1 px border");
    assert!((frame.rect.width() - 380.0).abs() < 1.0, "frame {:?}", frame.rect);
    // The shadow is the medium one: a blur of 24 px (`0 8px 24px -4px`: blur 24 less 4 of spread folded in)
    let blur = rects.iter().map(|r| r.blur_width).fold(0.0_f32, f32::max);
    assert!((blur - 20.0).abs() < 0.6, "shadow blur {blur}");
}

/// Covers: [UI-P-2-05] The dialog's own node carries the rectangle of the card, so a picture can be cropped to the card: a 440 px
/// card centred in an 800 px window is the rectangle x 180..620 (the same card as the geometry test above), and the node
/// is as high as the card's content plus its two borders (more than the 68 px head alone).
#[test]
fn the_card_node_has_the_rectangle_of_the_card() {
    let harness = open(Rules {
        cancel: Some(0),
        focus: None,
    });
    // The node of the card by its stable id; without bounds there is nothing to crop to
    let card = harness
        .get_by(|n| n.author_id() == Some("s-dlg"))
        .accesskit_node()
        .bounding_box()
        .expect("the dialog node has bounds");
    assert!(
        (card.x0 - 180.0).abs() < 0.5 && (card.x1 - 620.0).abs() < 0.5,
        "the card spans {} to {}",
        card.x0,
        card.x1
    );
    assert!(card.y1 - card.y0 > 68.0, "the card is {} high", card.y1 - card.y0);
}

/// Covers: [UI-S-04-34] a head's subtitle wraps (`.dlg-head .s` is a block in a flex column, the old *Notification buttons* card of picture
/// `s-set-02c`): a 520 px card with the 71-character subtitle takes two 18 px lines, so the head is 18 px taller (86 instead of 68), the tile and the
/// close button stay centred on the head's text, and the text column ends 14 px before the close button (the flex gap): 520 - 1 - 20 - 34 - 14 = 451.
#[test]
fn a_long_subtitle_wraps_and_the_head_grows_with_it() {
    use sx_ui_kit::widgets::{OverlayCardSpec, TileTone, overlay_card};
    const LONG: &str = "Choose the actions shown at the bottom of after-capture notifications.";
    let mut harness = Harness::builder()
        .with_size(Vec2::new(800.0, 600.0))
        .build_ui(move |ui| {
            let theme = Theme::new(Mode::Dark, Accent::default_accent());
            theme.apply(ui.ctx());
            icons::install(ui.ctx());
            let spec = OverlayCardSpec {
                id: "s-wrap",
                title: "Notification buttons",
                width: 520.0,
                icon: icons::Icon::Bell,
                tone: TileTone::Accent,
                subtitle: Some(LONG),
                head: true,
                close_id: Some("s-wrap-close"),
                close_label: "Close",
                dismissable: true,
                role: egui::accesskit::Role::Dialog,
                child_focus: false,
            };
            overlay_card(ui.ctx(), &theme, &spec, |ui, _| ui.label("Body"), |_, _| ());
        });
    harness.run();
    harness.run();
    // 1. The subtitle is cut into two lines: its label is two lines high and ends before the close button
    let subtitle = harness
        .get_by_role_and_label(egui::accesskit::Role::Label, LONG)
        .accesskit_node()
        .bounding_box()
        .unwrap();
    assert!(
        (subtitle.y1 - subtitle.y0 - 36.0).abs() < 1.0,
        "the subtitle is {} high",
        subtitle.y1 - subtitle.y0
    );
    let card = bounds_of(&harness, "s-wrap");
    assert!(
        subtitle.x1 as f32 <= card.left() + 451.0 + 0.5,
        "the text column reaches {}, card {card:?}",
        subtitle.x1
    );
    // 2. The close button is centred on the head's text: card top + border 1 + 18 + (24 + 2 + 36) / 2 = card top + 50
    let close = bounds_of(&harness, "s-wrap-close");
    assert!(
        (close.center().y - (card.top() + 50.0)).abs() < 1.0,
        "the close button is centred on {}, card {card:?}",
        close.center().y
    );
}

/// The bounds of the node with the stable id `id` (a harness of any state).
fn bounds_of(harness: &Harness<'_>, id: &str) -> egui::Rect {
    let b = harness
        .get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .bounding_box()
        .unwrap();
    egui::Rect::from_min_max(
        Pos2::new(b.x0 as f32, b.y0 as f32),
        Pos2::new(b.x1 as f32, b.y1 as f32),
    )
}
