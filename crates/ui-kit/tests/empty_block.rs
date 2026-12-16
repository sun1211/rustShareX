//! The empty state is the kit's `.empty` block (`$TS theme/generated/kit-css.ts`): a centred column with 32 points above and
//! below, 8 between its parts, a 36 point glyph, a 14 point bold title and a 12 point hint that is left out when empty.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::{Rect, Shape, Vec2};
use egui_kittest::Harness;
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::{Accent, Mode, Theme};
use sx_ui_kit::widgets::empty_block;

/// Where the block started and what it took.
#[derive(Default)]
struct Seen {
    block: Option<Rect>,
}

/// The block with the title "Nothing yet" and `hint` at the top of a 400 x 300 window.
fn draw(hint: &'static str) -> Harness<'static, Seen> {
    // The block's rectangle is kept as the state of the frame
    let mut h = Harness::builder()
        .with_size(Vec2::new(400.0, 300.0))
        .build_ui_state(
            move |ui, seen: &mut Seen| {
                let theme = Theme::new(Mode::Dark, Accent::default_accent());
                theme.apply(ui.ctx());
                icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let block = empty_block(ui, &theme, "s-empty", Icon::Scan, "Nothing yet", hint);
                seen.block = Some(block.rect);
            },
            Seen::default(),
        );
    h.run();
    h
}

/// Where the painted text `words` stands.
fn get_painted(h: &Harness<'static, Seen>, words: &str) -> Rect {
    h.output()
        .shapes
        .iter()
        .find_map(|clipped| {
            // Only a text shape says where words stand
            let Shape::Text(text) = &clipped.shape else {
                return None;
            };
            // A centred line is anchored at its middle: the galley's own rectangle says where it starts
            (text.galley.job.text == words).then(|| text.galley.rect.translate(text.pos.to_vec2()))
        })
        .unwrap_or_else(|| panic!("'{words}' is not painted"))
}

/// Covers: [UI-K-4-06]
#[test]
fn the_empty_block_has_the_kit_padding_gaps_and_glyph_size() {
    let h = draw("Start a capture.");
    let block = h.state().block.unwrap();
    let title = get_painted(&h, "Nothing yet");
    let hint = get_painted(&h, "Start a capture.");
    // 32 of padding, the 36 glyph and the gap stand above the title
    assert!(
        (title.min.y - block.min.y - 76.0).abs() < 0.5,
        "{block:?} {title:?}"
    );
    assert!((hint.min.y - title.max.y - 8.0).abs() < 0.5, "{title:?} {hint:?}");
    assert!(
        (block.max.y - hint.max.y - 32.0).abs() < 0.5,
        "{block:?} {hint:?}"
    );
    // Both texts are centred
    assert!((title.center().x - 200.0).abs() < 1.0, "{title:?}");
    assert!((hint.center().x - 200.0).abs() < 1.0, "{hint:?}");
}

/// Covers: [UI-K-4-06] a block without a hint ends 32 points under its title (the old component leaves the line out)
#[test]
fn a_block_without_a_hint_ends_under_its_title() {
    let h = draw("");
    let block = h.state().block.unwrap();
    let title = get_painted(&h, "Nothing yet");
    assert!(
        (block.max.y - title.max.y - 32.0).abs() < 0.5,
        "{block:?} {title:?}"
    );
}
