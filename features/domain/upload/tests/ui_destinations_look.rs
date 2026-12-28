//! The look of the destination settings window (S-DEST-01) as the old window drew it, read from the painted frame.
//! Ported from: `$TS destination-settings.tsx`, `editors.tsx`; reference picture `docs/old_screenshot/s-dest-01.dark.png`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod look_support;

use egui::{Pos2, Rect, UiBuilder};
use egui_kittest::Harness;
use look_support::{get_bounds, get_text, get_texts, has_fill};
use serde_json::json;
use sx_feature_upload::UPLOAD_EN;
use sx_feature_upload::page_model::{Card, page_cards};
use sx_feature_upload::pages::PAGES;
use sx_feature_upload::ui::model::{Draw, Local};
use sx_feature_upload::ui::render::show_destinations;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the window is drawn over.
struct Rig {
    local: Local,
    cards: Vec<Card>,
    theme: Theme,
    i18n: I18n,
}

/// The destination window on the Imgur page with a connected account, at the size of the old window.
fn harness() -> Harness<'static, Rig> {
    let mut i18n = I18n::new();
    // The catalogs the window draws its texts from
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("upload", UPLOAD_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let page = PAGES.iter().find(|p| p.id == "imgur").unwrap();
    let rig = Rig {
        local: Local {
            page: "imgur".to_owned(),
            ..Local::default()
        },
        cards: page_cards(page),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(
            |ui, rig: &mut Rig| {
                // The look, then the window over the state
                rig.theme.apply(ui.ctx());
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                // A connected account, so that Disconnect is usable
                let config = json!({ "ImgurOAuth2Info": { "connected": true } });
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    config: &config,
                    cards: &rig.cards,
                    preview: "",
                };
                // The whole window, without the harness's own margin
                let rect = ui.ctx().content_rect();
                let mut window = ui.new_child(UiBuilder::new().max_rect(rect));
                show_destinations(&mut window, &draw, &mut rig.local);
            },
            rig,
        );
    h.run_steps(8);
    h
}

/// Covers: [UI-S-06-01] Disconnect is the Danger button: error-coloured words
#[test]
fn disconnect_is_drawn_in_the_error_colour() {
    let h = harness();
    // The words of the button, found inside its box
    let error = h.state().theme.palette().error;
    let button = get_bounds(&h, "s-dest-account-disconnect-imgur-imguroauth2info");
    let words = get_texts(&h);
    assert_eq!(get_text(&words, "Disconnect", button).color, error);
}

/// Covers: [UI-S-06-01] the open page and its category are the accent pills of the tree
#[test]
fn the_tree_marks_the_open_page_and_its_category_with_the_accent_pill() {
    let h = harness();
    let accent = h.state().theme.accent.start;
    let words = get_texts(&h);
    // The pill is the accent tint the kit gives a selected row (`.tree .ti.on`)
    let tint = h.state().theme.accent.subtle;
    // The open page, and the category whose first page it is
    for id in ["s-dest-nav-imgur", "s-dest-nav-imageuploaders"] {
        let row = get_bounds(&h, id);
        assert!(has_fill(&h, row, tint), "{id} has no accent pill");
    }
    let tree = Rect::from_min_max(Pos2::ZERO, Pos2::new(240.0, 700.0));
    assert_eq!(get_text(&words, "Imgur", tree).color, accent);
    // Another page and another category are not marked
    for id in ["s-dest-nav-flickr", "s-dest-nav-textuploaders"] {
        assert!(!has_fill(&h, get_bounds(&h, id), tint), "{id} is marked");
    }
}

/// Covers: [UI-S-06-01] the page is headed by its name, and the labels start at the left edge of their card
#[test]
fn the_page_has_its_title_and_left_aligned_labels() {
    let h = harness();
    let words = get_texts(&h);
    let page = Rect::from_min_max(Pos2::new(240.0, 0.0), Pos2::new(1000.0, 700.0));
    // The old title: 18 px, at the page padding
    let title = get_text(&words, "Imgur", page);
    assert_eq!(title.size, 18.0);
    assert!((title.pos.x - 294.0).abs() <= 2.0, "title x {}", title.pos.x);
    // Page padding 24 + card padding 16 past the 240 px tree
    // A label of each card
    for label in ["Status:", "PIN:", "Account type"] {
        let at = get_text(&words, label, page).pos.x;
        assert!((at - 281.0).abs() <= 2.0, "{label} starts at {at}");
    }
}

/// Covers: [UI-S-06-01] Refresh albums spans the card; the account buttons carry their glyphs
#[test]
fn the_picker_button_spans_the_card_and_the_account_buttons_have_glyphs() {
    let h = harness();
    let refresh = get_bounds(&h, "s-dest-service-refresh-imgur");
    let status = get_bounds(&h, "s-dest-status-imgur");
    // The card's content runs from the label column to its right padding
    assert!(refresh.width() > 640.0, "refresh is {} wide", refresh.width());
    assert!((refresh.left() - 281.0).abs() <= 2.0 && status.left() < 320.0);
    // A glyph is a textured mesh inside the button, left of its words
    let words = get_texts(&h);
    // Each button with a glyph in the old window
    for (id, text) in [
        (
            "s-dest-account-open-imgur-imguroauth2info",
            "Open authorization page",
        ),
        ("s-dest-account-refresh-imgur-imguroauth2info", "Refresh token"),
        ("s-dest-account-disconnect-imgur-imguroauth2info", "Disconnect"),
    ] {
        let button = get_bounds(&h, id);
        let inset = get_text(&words, text, button).pos.x - button.left();
        // Padding 11 + glyph 16 + gap 8: words that start at the padding have no glyph before them
        assert!(inset > 28.0, "{text}: words start {inset} px into the button");
    }
}

/// Covers: [S-DEST-01] owner review 2026-12-28 #14: while a server is asked the title line says so, and nothing on the page moves
#[test]
fn the_page_says_that_the_service_is_being_asked() {
    let mut h = harness();
    let line = "Contacting the service…";
    // Where every text of the page stands, without the line itself
    let places = |h: &Harness<'static, Rig>| -> Vec<(String, Pos2)> {
        get_texts(h)
            .into_iter()
            .filter(|t| t.text != line)
            .map(|t| (t.text, t.pos))
            .collect()
    };
    // A spinner asks for frames for ever, so the frames are counted
    h.run_steps(3);
    assert!(!get_texts(&h).iter().any(|t| t.text == line));
    let before = places(&h);
    h.state_mut().local.busy = true;
    h.run_steps(3);
    assert!(get_texts(&h).iter().any(|t| t.text == line));
    assert_eq!(places(&h), before);
}
