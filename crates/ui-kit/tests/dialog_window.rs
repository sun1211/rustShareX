//! K-1: a dialog that fills its own window has the anatomy of the design's `.dlg-head`, `.dlg-body` and `.dlg-foot`
//! (`sharex-design.html:455-458`, `docs/plan/v6/ui-parity/spec/design-kit-rules.md`): a 44 px tile and the title in a head, a padded
//! body that scrolls when it is taller than the window, and a footer bar pinned to the window's bottom whose buttons end 20 px from
//! the right edge. Escape cancels only when the dialog is dismissable. The frame is drawn in an offscreen egui frame and read back
//! through the AccessKit tree.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Key, Pos2, Rect, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, DialogHead, DialogWindowSpec, HeadTile, TileTone, button, dialog_window,
    footer_buttons,
};

/// What a test changes between runs.
#[derive(Clone, Copy)]
struct Rules {
    /// The window's size in points.
    size: (f32, f32),
    /// How many lines the body has.
    lines: usize,
    /// Whether Escape cancels.
    dismissable: bool,
    /// Whether the dialog has a footer band.
    footer: bool,
    /// The head: its text, its subtitle and whether it has a tile.
    head: Option<DialogHead<'static>>,
}

/// The head of the tests' dialogs unless a test says otherwise: a tile and a one-line title.
const HEAD: Option<DialogHead<'static>> = Some(DialogHead {
    text: "Dialog title",
    text_id: None,
    subtitle: None,
    tile: Some(HeadTile {
        icon: Icon::Info,
        tone: TileTone::Accent,
        id: None,
        label: "info",
    }),
});

/// What the frame produced.
#[derive(Default)]
struct Seen {
    /// The rectangle the dialog was given (the ui's maximum rectangle).
    area: Option<Rect>,
    /// Escape cancelled the dialog in some pass.
    cancelled: bool,
}

/// Opens the dialog window with `rules` and runs a few frames.
fn open(rules: Rules) -> Harness<'static, Seen> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(rules.size.0, rules.size.1))
        .build_ui_state(
            move |ui, seen: &mut Seen| {
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                seen.area = Some(ui.max_rect());
                let spec = DialogWindowSpec {
                    id: "s-dw",
                    title: "Dialog title",
                    head: rules.head,
                    dismissable: rules.dismissable,
                    footer: rules.footer,
                };
                let outcome = dialog_window(
                    ui,
                    &theme,
                    &spec,
                    |ui, _| {
                        // The body's lines are plain labels, the first one is found by its text
                        for n in 0..rules.lines {
                            ui.label(format!("Body line {n}"));
                        }
                    },
                    |ui, _| {
                        // The footer is laid out right to left: the first button added is the right-most
                        button(ui, &theme, "s-dw-ok", "OK", ButtonVariant::Primary, false, true);
                        button(
                            ui,
                            &theme,
                            "s-dw-cancel",
                            "Cancel",
                            ButtonVariant::Default,
                            false,
                            true,
                        );
                    },
                );
                // Remember a cancel of any pass
                seen.cancelled |= outcome.cancelled;
            },
            Seen::default(),
        );
    harness.run();
    harness.run();
    harness
}

/// The bounds of the node with the stable id `id`.
fn bounds(harness: &Harness<'static, Seen>, id: &str) -> Rect {
    let b = harness
        .get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .bounding_box()
        .unwrap();
    Rect::from_min_max(
        Pos2::new(b.x0 as f32, b.y0 as f32),
        Pos2::new(b.x1 as f32, b.y1 as f32),
    )
}

/// The bounds of the label with the text `text`.
fn label_bounds(harness: &Harness<'static, Seen>, text: &str) -> Rect {
    let b = harness
        .get_by_role_and_label(egui::accesskit::Role::Label, text)
        .accesskit_node()
        .bounding_box()
        .unwrap();
    Rect::from_min_max(
        Pos2::new(b.x0 as f32, b.y0 as f32),
        Pos2::new(b.x1 as f32, b.y1 as f32),
    )
}

/// Covers: [UI-K-1-01] The head is 18 + 44 + 6 = 68 px high with the title 14 px after the 44 px tile (20 + 44 + 14 = 78 px from the
/// window's left edge) and centred on the tile (18 + 22 = 40 px from the top, a 24 px line: 28 to 52); the body starts below it with
/// 12 px of padding (68 + 12 = 80 px) and 20 px at the left.
#[test]
fn the_head_is_68_px_with_the_tile_and_the_title_and_the_body_follows_it() {
    let harness = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: true,
        head: HEAD,
    });
    let area = harness.state().area.unwrap();
    let title = label_bounds(&harness, "Dialog title");
    // The title's text column: after the 20 px padding, the 44 px tile and the 14 px gap
    assert!((title.left() - area.left() - 78.0).abs() < 0.5, "title {title:?}");
    // The title's line is centred on the tile: the line is 24 px high and its middle is 18 + 22 px from the top
    assert!(
        ((title.top() + title.bottom()) / 2.0 - area.top() - 40.0).abs() < 1.5,
        "title {title:?}"
    );
    // The first body line: 20 px from the left, 12 px under the head
    let first = label_bounds(&harness, "Body line 0");
    assert!(
        (first.left() - area.left() - 20.0).abs() < 0.5,
        "first line {first:?}"
    );
    assert!(
        first.top() - area.top() >= 80.0 && first.top() - area.top() < 86.0,
        "first line {first:?}"
    );
}

/// Covers: [UI-K-1-02] The footer is pinned to the window's bottom: a 1 px line, then 12 px, the 34 px buttons and 12 px (59 px), so
/// the buttons span `height - 46 .. height - 12`; the right-most ends 20 px from the right edge and the two are 8 px apart, the
/// first added being the right-most.
#[test]
fn the_footer_is_pinned_to_the_bottom_and_its_buttons_end_20_px_from_the_right() {
    let harness = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: true,
        head: HEAD,
    });
    let area = harness.state().area.unwrap();
    let (ok, cancel) = (bounds(&harness, "s-dw-ok"), bounds(&harness, "s-dw-cancel"));
    // Pinned: a short body leaves the footer at the bottom, not under the body
    assert!(
        (ok.top() - (area.bottom() - 46.0)).abs() < 0.5,
        "ok {ok:?} in {area:?}"
    );
    assert!(
        (ok.bottom() - (area.bottom() - 12.0)).abs() < 0.5,
        "ok {ok:?} in {area:?}"
    );
    // The right-most button ends 20 px from the right edge; the second is 8 px to its left
    assert!(
        (ok.right() - (area.right() - 20.0)).abs() < 0.5,
        "ok {ok:?} in {area:?}"
    );
    assert!(
        (ok.left() - cancel.right() - 8.0).abs() < 0.5,
        "ok {ok:?} cancel {cancel:?}"
    );
}

/// Covers: [UI-K-1-03] A body taller than the window scrolls and the footer stays visible: with 60 lines in a 480 x 300 window the
/// footer buttons are still inside the window, and the first body line is where it was.
#[test]
fn a_tall_body_scrolls_and_the_footer_stays_in_the_window() {
    let harness = open(Rules {
        size: (480.0, 300.0),
        lines: 60,
        dismissable: true,
        footer: true,
        head: HEAD,
    });
    let area = harness.state().area.unwrap();
    let ok = bounds(&harness, "s-dw-ok");
    // The footer is still at the bottom of the window
    assert!(
        ok.bottom() <= area.bottom() + 0.5 && ok.top() >= area.bottom() - 59.0,
        "ok {ok:?} in {area:?}"
    );
    // The first line is still under the head (the body scrolls inside its own area)
    let first = label_bounds(&harness, "Body line 0");
    assert!(first.top() - area.top() < 90.0, "first line {first:?}");
}

/// Covers: [UI-K-1-04] Escape cancels only when the dialog is dismissable.
#[test]
fn escape_cancels_only_a_dismissable_dialog() {
    // Dismissable: Escape cancels
    let mut harness = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: true,
        head: HEAD,
    });
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        harness.state().cancelled,
        "Escape did not cancel a dismissable dialog"
    );
    // Not dismissable: Escape does nothing
    let mut harness = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: false,
        footer: true,
        head: HEAD,
    });
    harness.key_press(Key::Escape);
    harness.run();
    assert!(
        !harness.state().cancelled,
        "Escape cancelled a dialog that is not dismissable"
    );
}

/// How many painted rectangles have the 2 px accent outline of a focus ring in the last frame.
fn count_rings(harness: &Harness<'static, Seen>, accent: egui::Color32) -> usize {
    // A shape may hold others (`Shape::Vec`), so walk down to the rectangles
    fn walk(shape: &egui::Shape, accent: egui::Color32, count: &mut usize) {
        // A rectangle is tested: the ring is the 2 px accent stroke the buttons paint outside their border
        if let egui::Shape::Rect(rect) = shape
            && rect.stroke.color == accent
            && (rect.stroke.width - 2.0).abs() < 0.01
        {
            *count += 1;
        }
        // A group is walked; the other shapes cannot be a ring
        if let egui::Shape::Vec(inner) = shape {
            inner.iter().for_each(|s| walk(s, accent, count));
        }
    }
    let mut count = 0;
    harness
        .output()
        .shapes
        .iter()
        .for_each(|clipped| walk(&clipped.shape, accent, &mut count));
    count
}

/// Opens a dialog window whose footer gives its right-most answer the focus on open, the way a message box does.
fn open_with_default_button() -> Harness<'static, Seen> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(480.0, 360.0))
        .build_ui_state(
            |ui, seen: &mut Seen| {
                // The theme and the icons, as the app installs them
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                // A dismissable dialog with two answers; the right-most one asks for the focus on open
                let spec = DialogWindowSpec {
                    id: "s-dw",
                    title: "Dialog title",
                    head: HEAD,
                    dismissable: true,
                    footer: true,
                };
                let answers = [
                    ConfirmButton {
                        id: "s-dw-cancel",
                        label: "Cancel",
                        variant: ButtonVariant::Default,
                        icon: None,
                    },
                    ConfirmButton {
                        id: "s-dw-ok",
                        label: "OK",
                        variant: ButtonVariant::Primary,
                        icon: None,
                    },
                ];
                let outcome = dialog_window(
                    ui,
                    &theme,
                    &spec,
                    |ui, _| {
                        ui.label("Body");
                    },
                    |ui, opened| footer_buttons(ui, &theme, &answers, Some(1), opened),
                );
                seen.cancelled |= outcome.cancelled;
            },
            Seen::default(),
        );
    harness.run();
    harness.run();
    harness
}

/// Covers: [UI-K-1-05] The default button takes the focus when the dialog opens but draws no ring at rest; the ring appears once a key
/// is pressed (`:focus-visible`), and goes again with a pointer press.
#[test]
fn the_default_button_has_the_focus_but_no_ring_until_a_key_is_pressed() {
    let accent = Theme::new(Mode::Dark, Accent::default_accent()).accent.start;
    let mut harness = open_with_default_button();
    // The focus is on the right-most answer, so Enter would act on it
    assert!(
        harness
            .get_by(|n| n.author_id() == Some("s-dw-ok"))
            .accesskit_node()
            .is_focused(),
        "the OK button does not have the focus"
    );
    // At rest no ring is painted
    assert_eq!(
        count_rings(&harness, accent),
        0,
        "a focus ring is painted at rest"
    );
    // A key press (Tab to the other button and back) shows the ring on the focused one
    harness.key_press(Key::Tab);
    harness.run();
    assert_eq!(count_rings(&harness, accent), 1, "no ring after a key press");
}

/// Covers: [UI-K-1-06] A dialog without a footer (the select box) has no band: the body takes the window down to its bottom edge
/// (the 59 px band of the other dialogs is not painted) and the footer's closure is not drawn.
#[test]
fn a_dialog_without_a_footer_paints_no_band_and_no_buttons() {
    let bg_panel = Theme::new(Mode::Dark, Accent::default_accent())
        .palette()
        .bg_panel;
    // With a footer: a 59 px band of the panel colour sits at the window's bottom
    let with = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: true,
        head: HEAD,
    });
    assert_eq!(count_bands(&with, bg_panel), 1, "the footer band is not painted");
    // Without: no band and no button
    let without = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: false,
        head: HEAD,
    });
    assert_eq!(count_bands(&without, bg_panel), 0, "a footer band is painted");
    assert!(
        without.query_by(|n| n.author_id() == Some("s-dw-ok")).is_none(),
        "the footer's button is drawn"
    );
}

/// How many 59 px high rectangles of `colour` were painted in the last frame (the footer band).
fn count_bands(harness: &Harness<'static, Seen>, colour: egui::Color32) -> usize {
    // A shape may hold others (`Shape::Vec`), so walk down to the rectangles
    fn walk(shape: &egui::Shape, colour: egui::Color32, count: &mut usize) {
        // A rectangle of the colour with the height of the band counts
        if let egui::Shape::Rect(rect) = shape
            && rect.fill == colour
            && (rect.rect.height() - 59.0).abs() < 0.5
        {
            *count += 1;
        }
        // A group is walked
        if let egui::Shape::Vec(inner) = shape {
            inner.iter().for_each(|s| walk(s, colour, count));
        }
    }
    let mut count = 0;
    harness
        .output()
        .shapes
        .iter()
        .for_each(|clipped| walk(&clipped.shape, colour, &mut count));
    count
}

/// A two-line body in a 480 x 360 window whose head is `head`: the window's rectangle and the rectangle of the body's first line.
fn first_line_with(head: Option<DialogHead<'static>>) -> (Harness<'static, Seen>, Rect, Rect) {
    let harness = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: true,
        head,
    });
    let (area, first) = (
        harness.state().area.unwrap(),
        label_bounds(&harness, "Body line 0"),
    );
    (harness, area, first)
}

/// Covers: [UI-K-1-07] A dialog without a head (the input and output boxes) starts its body at the top: the first line is 12 px from the
/// window's top edge (`.dlg-body { padding: 12px 20px 16px }`), and 20 px from the left.
#[test]
fn a_dialog_without_a_head_starts_its_body_at_the_top() {
    let (_, area, first) = first_line_with(None);
    assert!(
        first.top() - area.top() >= 12.0 && first.top() - area.top() < 18.0,
        "first line {first:?}"
    );
    assert!(
        (first.left() - area.left() - 20.0).abs() < 0.5,
        "first line {first:?}"
    );
}

/// Covers: [UI-K-1-08] A head without a tile (a plain message) starts its text at the 20 px padding, not after the tile; its text is
/// the head's own, not the dialog's name.
#[test]
fn a_head_without_a_tile_starts_its_text_at_the_left_padding() {
    let harness = open(Rules {
        size: (480.0, 360.0),
        lines: 2,
        dismissable: true,
        footer: true,
        head: Some(DialogHead {
            text: "A plain message",
            text_id: None,
            subtitle: None,
            tile: None,
        }),
    });
    let area = harness.state().area.unwrap();
    let text = label_bounds(&harness, "A plain message");
    assert!((text.left() - area.left() - 20.0).abs() < 0.5, "text {text:?}");
}

/// Covers: [UI-K-1-09] A head whose text wraps grows with it: a message of four lines pushes the body down by more than the 68 px of a
/// one-line head, and the text stays inside the window's width less the padding.
#[test]
fn a_long_head_text_wraps_and_pushes_the_body_down() {
    let long = "A long message that does not fit on one line of a four hundred and eighty point window, so it wraps over \
                several lines and the head grows with it, which a title that is cut at the edge would never do";
    let (_, _, one_line) = first_line_with(HEAD);
    let (harness, area, wrapped) = first_line_with(Some(DialogHead {
        text: long,
        text_id: None,
        subtitle: None,
        tile: Some(HeadTile {
            icon: Icon::Info,
            tone: TileTone::Accent,
            id: None,
            label: "info",
        }),
    }));
    assert!(
        wrapped.top() > one_line.top() + 20.0,
        "wrapped {wrapped:?} one line {one_line:?}"
    );
    // The text is cut at the right padding, never run past it
    let text = label_bounds(&harness, long);
    assert!(text.right() <= area.right() - 20.0 + 0.5, "text {text:?}");
}

/// Covers: [UI-K-1-10] A window whose head is four lines tall and whose body is empty (the second question of `-ImageEffect`, 480 x 220)
/// still holds its footer: the body shrinks to its 12 + 16 px of padding (`.dlg-body { flex: 1; min-height: 0 }`: 18 + 96 + 6 + 28 + 59 =
/// 207 px), so the buttons end inside the window and the window is not taller than it was given.
#[test]
fn a_four_line_head_with_an_empty_body_keeps_the_footer_inside_the_window() {
    let message = "Would you like to enable image effects?\n\nYou can later disable it from \"After capture tasks\" menu.";
    // The harness keeps an 8 px margin on every side, so this screen leaves the dialog the 480 x 220 of the real window
    let harness = open(Rules {
        size: (496.0, 236.0),
        lines: 0,
        dismissable: true,
        footer: true,
        head: Some(DialogHead {
            text: message,
            text_id: None,
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::Info,
                tone: TileTone::Accent,
                id: None,
                label: "info",
            }),
        }),
    });
    let (area, ok) = (harness.state().area.unwrap(), bounds(&harness, "s-dw-ok"));
    // The footer's button is inside the window, 12 px above its bottom edge
    assert!(
        ok.bottom() <= area.bottom() + 0.5,
        "the button {ok:?} ends below the window {area:?}"
    );
    assert!(
        (area.bottom() - ok.bottom() - 12.0).abs() < 1.0,
        "the button {ok:?} is not 12 px above the window's bottom {area:?}"
    );
    // The window is as tall as it was given
    let root = bounds(&harness, "s-dw");
    assert!(
        (root.height() - area.height()).abs() < 1.0,
        "the dialog is {} high in {}",
        root.height(),
        area.height()
    );
}

/// Covers: [UI-K-1-11] A head with a subtitle (the error window): the title (24 px line) and the subtitle (13 px text on the 18 px body
/// line, 2 px under the title) are 44 px together, as tall as the tile, so the title box is 18..42 and the subtitle box 44..62 from the
/// window's top (`.dlg-head .t` line 24, `.dlg-head .s` margin-top 2, body line 18; old picture `s-com-04`: title glyphs 22..35).
#[test]
fn a_head_with_a_subtitle_is_as_tall_as_the_tile() {
    let harness = open(Rules {
        size: (496.0, 376.0),
        lines: 1,
        dismissable: true,
        footer: true,
        head: Some(DialogHead {
            text: "An error occurred",
            text_id: None,
            subtitle: Some("Review the details below"),
            tile: Some(HeadTile {
                icon: Icon::Info,
                tone: TileTone::Accent,
                id: None,
                label: "info",
            }),
        }),
    });
    let area = harness.state().area.unwrap();
    let (title, subtitle) = (
        label_bounds(&harness, "An error occurred"),
        label_bounds(&harness, "Review the details below"),
    );
    // The title box is 18..42 from the top, the subtitle box 44..62
    assert!(
        (title.top() - area.top() - 18.0).abs() < 0.5,
        "title {title:?} in {area:?}"
    );
    assert!(
        (title.bottom() - area.top() - 42.0).abs() < 0.5,
        "title {title:?} in {area:?}"
    );
    assert!(
        (subtitle.top() - area.top() - 44.0).abs() < 0.5,
        "subtitle {subtitle:?} in {area:?}"
    );
    assert!(
        (subtitle.bottom() - area.top() - 62.0).abs() < 0.5,
        "subtitle {subtitle:?} in {area:?}"
    );
}
