//! The toast card (S-SHELL-08, alias S-COM-10) as the old picture `docs/old_screenshot/s-shell-08.dark.png` draws it (400 x 68).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui::epaint::Shape;
use egui_kittest::Harness;
use sx_contracts::flags::ToastClickAction;
use sx_feature_notifications::settings::ToastPlacement;
use sx_feature_notifications::state::Toast;
use sx_feature_notifications::ui::render::{Draw, show_toast};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The toast of the old picture: no buttons, no picture, "ShareX" over one grey line.
fn toast() -> Toast {
    Toast {
        id: 1,
        title: "ShareX".into(),
        text: "Unable to find a window with specified window title".into(),
        duration_seconds: 4.0,
        fade_seconds: 1.0,
        placement: ToastPlacement::BottomRight,
        size: (400, 68),
        work_area: None,
        image_path: None,
        file_path: None,
        url: None,
        buttons: Vec::new(),
        left_click: "CloseNotification".into(),
        right_click: ToastClickAction::CloseNotification,
        middle_click: ToastClickAction::CloseNotification,
        hovered: false,
        is_image_file: false,
        on_click: None,
    }
}

/// What the last frame painted.
#[derive(Default)]
struct Seen {
    /// The shapes of the root layer, nested lists flattened.
    shapes: Vec<Shape>,
}

/// Adds `shape` to `out`, unpacking nested lists.
fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
    // A list holds more shapes: unpack it, everything else is kept as it is
    if let Shape::Vec(inner) = shape {
        inner.iter().for_each(|s| flatten(s, out));
    } else {
        out.push(shape.clone());
    }
}

/// Draws the toast in a 400 x 68 window (the harness insets its ui by 8 px, so the harness window is 416 x 84) and keeps what it painted.
fn draw() -> Harness<'static, Seen> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(416.0, 84.0))
        .build_ui_state(
            |ui, seen: &mut Seen| {
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let mut i18n = I18n::new();
                i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
                let toast = toast();
                let draw = Draw {
                    theme: &theme,
                    i18n: &i18n,
                    toast: &toast,
                    hovered: false,
                    opacity: 1.0,
                };
                show_toast(ui, &draw);
                // The shapes are handed over at the end of the pass, so read them before the frame ends
                let layer = ui.layer_id();
                let mut shapes = Vec::new();
                ui.ctx().graphics(|g| {
                    // Only the layer of the root ui holds the toast
                    if let Some(list) = g.get(layer) {
                        list.all_entries().for_each(|e| flatten(&e.shape, &mut shapes));
                    }
                });
                seen.shapes = shapes;
            },
            Seen::default(),
        );
    // Two runs so the icon image is loaded and painted
    harness.run();
    harness.run();
    harness
}

/// The text shape of `wanted`.
fn text_of(seen: &Seen, wanted: &str) -> egui::epaint::TextShape {
    seen.shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry a galley
            if let Shape::Text(t) = s {
                return (t.galley.text() == wanted).then(|| t.clone());
            }
            None
        })
        .expect("the text was painted")
}

/// Covers: [UI-K-6-04][UI-S-03-01] `.toast` (`sharex-design.html:487-488`, old picture 400 x 68): a card of the elevated colour with a 1 px strong border and 12 px corners fills the window; a 32 px info tile
/// sits 15 px from the left and 13 px from the top; the title ("ShareX", `.medium`: 13 px / 500 on an 18 px line) and the grey line (`.small.muted.mt8`: 12 px on a 16 px line, secondary
/// colour) start 10 px after the tile, the line under the title's line (egui lines of 20 + 4 + 18 px put the glyphs where the picture has them). The old picture's text measures 43 px (title) and 288 px (line) wide, which is 13 px / 500 and 12 px.
#[test]
fn the_toast_is_a_400_by_68_card_with_a_tile_a_bold_title_and_one_grey_line() {
    let harness = draw();
    let seen = harness.state();
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let p = theme.palette();
    // The card: filled in the elevated colour with the strong border, the size of the window
    let card = seen
        .shapes
        .iter()
        .find_map(|s| {
            // A rectangle with the strong border
            if let Shape::Rect(r) = s {
                return (r.stroke.color == p.border_strong && r.stroke.width == 1.0).then_some(r.clone());
            }
            None
        })
        .expect("the card frame");
    assert_eq!(card.fill, p.bg_elevated, "card fill");
    assert!(
        (card.rect.width() - 400.0).abs() < 1.0 && (card.rect.height() - 68.0).abs() < 1.0,
        "the card is {:?}",
        card.rect.size()
    );
    // The tile: 32 px, accent tint, 15 px from the left and 13 px from the top of the window
    let tile = seen
        .shapes
        .iter()
        .find_map(|s| {
            // The filled square of the accent tint
            if let Shape::Rect(r) = s {
                return (r.fill == theme.accent.subtle && (r.rect.width() - 32.0).abs() < 0.5)
                    .then_some(r.rect);
            }
            None
        })
        .expect("the info tile");
    assert!(
        (tile.left() - card.rect.left() - 15.0).abs() < 0.5,
        "tile x {}",
        tile.left() - card.rect.left()
    );
    assert!(
        (tile.top() - card.rect.top() - 13.0).abs() < 0.5,
        "tile y {}",
        tile.top() - card.rect.top()
    );
    // The title: 13 px / 500, 10 px after the tile
    let title = text_of(seen, "ShareX");
    let format = &title.galley.job.sections[0].format;
    assert_eq!(format.font_id.size, 13.0, "title size");
    assert_eq!(
        format.font_id.family,
        sx_ui_kit::fonts::weight_family(500),
        "title weight"
    );
    assert!(
        (title.pos.x - tile.right() - 10.0).abs() < 0.5,
        "title x {}",
        title.pos.x - tile.right()
    );
    // The grey line: 12 px, the secondary colour, one row, 4 px under the title's 20 px line (the CSS 18 + 8 + 16 split the same 42 px)
    let line = text_of(seen, "Unable to find a window with specified window title");
    assert_eq!(
        line.galley.job.sections[0].format.color, p.text_secondary,
        "line colour"
    );
    assert_eq!(line.galley.job.sections[0].format.font_id.size, 12.0, "line size");
    assert_eq!(line.galley.rows.len(), 1, "the line wraps");
    let step = line.pos.y - title.pos.y;
    assert!(
        (step - (20.0 + 4.0 + (18.0 - line.galley.size().y) / 2.0 - (20.0 - title.galley.size().y) / 2.0))
            .abs()
            < 1.5,
        "the line is {step} px under the title"
    );
}
