//! The look of the custom uploader window (S-CU-01) as the old window drew it, read from the painted frame.
//! Ported from: `$TS custom-uploader-settings.tsx`; reference picture `docs/old_screenshot/s-cu-01.dark.png`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod look_support;

use egui::{Pos2, Rect, UiBuilder};
use egui_kittest::Harness;
use look_support::{get_bounds, get_boxes, get_text, get_texts};
use std::sync::Arc;
use sx_feature_upload::MemoryStore;
use sx_feature_upload::UPLOAD_EN;
use sx_feature_upload::custom::{CustomUploaderService, EngineResult, Library, UploadEngine, UploadRequest};
use sx_feature_upload::ui::custom_logic::shown_items;
use sx_feature_upload::ui::custom_model::{Draw, Local, Section, Status};
use sx_feature_upload::ui::custom_render::show_custom;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_platform::fake::SeededRandom;
use sx_sharex_json::{Value, read_json};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// An engine the drawing never asks.
struct NoEngine;

impl UploadEngine for NoEngine {
    fn upload(&self, _: &UploadRequest<'_>) -> Result<EngineResult, String> {
        Err("not used".into())
    }
    fn shorten(&self, _: &str, _: &sx_sharex_json::Value) -> Result<EngineResult, String> {
        Err("not used".into())
    }
    fn share(&self, _: &str, _: &sx_sharex_json::Value) -> Result<EngineResult, String> {
        Err("not used".into())
    }
}

/// What the window is drawn over.
struct Rig {
    library: Library,
    item: Value,
    local: Local,
    theme: Theme,
    i18n: I18n,
}

/// The window on the Request tab with the old picture's one uploader, at the old picture's size.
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
    let store = Arc::new(MemoryStore::new(
        sx_config::default_value("UploadersConfig").unwrap(),
    ));
    let service = CustomUploaderService::new(
        store,
        Arc::new(NoEngine),
        Arc::new(SeededRandom::new(1)),
        "21.0.0",
    );
    let index = service.create();
    let members = r#"{"Name":"Mock host","RequestURL":"https://example.com/upload"}"#;
    assert!(service.update(index, &read_json(members).unwrap()));
    let rig = Rig {
        library: service.library(),
        item: service.get(index).unwrap(),
        local: Local {
            section: Section::Request,
            ..Local::default()
        },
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
                let shown = shown_items(&rig.library, "");
                let status = Status::Applied;
                let draw = Draw {
                    theme: &rig.theme,
                    i18n: &rig.i18n,
                    library: &rig.library,
                    shown: &shown,
                    filtered: false,
                    testing: false,
                    status: &status,
                    effective: Some(0),
                    summary: rig.library.items.first(),
                    item: Some(&rig.item),
                    syntax_result: "",
                };
                // The whole window, without the harness's own margin
                let rect = ui.ctx().content_rect();
                let mut window = ui.new_child(UiBuilder::new().max_rect(rect));
                show_custom(&mut window, &draw, &mut rig.local);
            },
            rig,
        );
    h.run_steps(8);
    h
}

/// The left column of the window.
fn library_column() -> Rect {
    Rect::from_min_max(Pos2::ZERO, Pos2::new(300.0, 700.0))
}

/// The editor at the right of it.
fn editor_column() -> Rect {
    Rect::from_min_max(Pos2::new(300.0, 0.0), Pos2::new(1000.0, 660.0))
}

/// Covers: [UI-S-06-05] Clear all… is the Danger button: error-coloured words
#[test]
fn clear_all_is_drawn_in_the_error_colour() {
    let h = harness();
    // The words of the button, found inside its box
    let error = h.state().theme.palette().error;
    let button = get_bounds(&h, "s-cu-01-clear");
    let words = get_texts(&h);
    assert_eq!(get_text(&words, "Clear all...", button).color, error);
}

/// Covers: [UI-S-06-05] the selected library row has the accent bar, the name over the host
#[test]
fn the_selected_library_row_has_the_accent_bar_and_two_lines() {
    let h = harness();
    let row = get_bounds(&h, "s-cu-01-item-0");
    assert!((row.height() - 48.0).abs() < 1.0, "row is {} high", row.height());
    // The bar is 3 px of the accent at the row's left edge
    let bars = get_boxes(&h, h.state().theme.accent.start);
    assert!(
        bars.iter().any(|b| (b.width() - 3.0).abs() < 0.5
            && (b.left() - row.left()).abs() < 0.5
            && row.contains_rect(*b)),
        "no accent bar in {row:?}"
    );
    let words = get_texts(&h);
    let name = get_text(&words, "Mock host", row);
    let host = get_text(&words, "example.com", row);
    assert!(host.pos.y >= name.pos.y + 14.0 && host.size == 12.0);
}

/// Covers: [UI-S-06-05] the count is a pill, New / Import / Add carry glyphs
#[test]
fn the_count_is_a_pill_and_the_buttons_have_glyphs() {
    let h = harness();
    let words = get_texts(&h);
    let count = get_text(&words, "1 uploader", library_column());
    let pills = get_boxes(&h, h.state().theme.palette().control_pressed);
    assert!(
        pills
            .iter()
            .any(|p| (p.height() - 22.0).abs() < 0.5 && p.contains(count.pos)),
        "the count has no pill"
    );
    // A glyph is left of the words: words that start at the padding have none before them
    for (id, text) in [
        ("s-cu-01-new", "New"),
        ("s-cu-01-import", "Import..."),
        ("s-cu-01-parameters-add", "Add"),
    ] {
        let button = get_bounds(&h, id);
        let inset = get_text(&words, text, button).pos.x - button.left();
        assert!(inset > 28.0, "{text}: words start {inset} px into the button");
    }
}

/// Covers: [UI-S-06-05] labels start at the left of their card, the status line sits in the bar at the bottom
#[test]
fn labels_are_left_aligned_and_the_status_line_is_in_the_bottom_bar() {
    let h = harness();
    let words = get_texts(&h);
    // Column 300 + page padding 24 + card padding 16
    for label in ["Method", "Request URL", "Parameters", "Headers"] {
        let at = get_text(&words, label, editor_column()).pos.x;
        assert!((at - 340.0).abs() <= 2.0, "{label} starts at {at}");
    }
    // The bar is 32 px at the bottom, across the whole window
    let bar = Rect::from_min_max(Pos2::new(0.0, 668.0), Pos2::new(1000.0, 700.0));
    let line = get_text(&words, "Changes are applied immediately.", bar);
    let toolbar = get_boxes(&h, h.state().theme.palette().bg_toolbar);
    assert!(
        toolbar
            .iter()
            .any(|r| (r.top() - 668.0).abs() < 1.0 && r.width() > 990.0),
        "no status bar box"
    );
    assert!(line.pos.x > 30.0, "the line has its check mark before it");
}
