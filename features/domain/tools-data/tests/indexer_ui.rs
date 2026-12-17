//! One kittest per directory indexer state (S-TOOL-21): fresh, generated text, depth limit, save and upload.
//! Ported from: `$TS apps/desktop/e2e/tools-data.test.ts` (Directory indexer).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod fixture;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use fixture::{Fixture, fixture, i18n, theme};
use std::path::Path;
use sx_feature_tools_data::data_tools::Tool;
use sx_feature_tools_data::indexer::ui::model::{IndexerAction, IndexerState};
use sx_feature_tools_data::indexer::ui::window::run_frame;
use sx_platform::fs::FileSystem;

fn window(name: &str) -> (Harness<'static, IndexerState>, Fixture) {
    // The steps below run in order in `window`
    let f = fixture(name);
    f.mem_file("/root/alpha.txt", b"a");
    f.mem_file("/root/inner/beta.txt", b"b");
    f.tools.hub().open(Tool::Indexer, None);
    let mut h = Harness::builder().with_size(vec2(820.0, 640.0)).build_ui_state(
        |ui, s: &mut IndexerState| {
            let theme = theme(ui);
            run_frame(ui, s, &theme, &i18n());
        },
        IndexerState::new(f.tools.clone()),
    );
    h.input_mut().focused = true;
    h.run();
    (h, f)
}

fn disabled(h: &Harness<'static, IndexerState>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn text(h: &Harness<'static, IndexerState>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let accesskit = node.accesskit_node();
    accesskit
        .value()
        .or_else(|| accesskit.label())
        .unwrap_or_default()
}

fn frames(h: &mut Harness<'static, IndexerState>) {
    for _ in 0..4 {
        h.step();
    }
}

fn click(h: &mut Harness<'static, IndexerState>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    frames(h);
}

/// Sets the folder and the plain text format like the user would.
fn text_index(h: &mut Harness<'static, IndexerState>) {
    h.state_mut().apply(IndexerAction::Folder("/root".to_owned()));
    h.state_mut().apply(IndexerAction::Format(1));
    frames(h);
}

/// Covers: [F-T-08][S-TOOL-21] without a folder Generate, Save and Upload are disabled
#[test]
fn fresh_window_locks_generate_and_outputs() {
    // Scenario: open the window with no folder
    let (h, _f) = window("ix-fresh");
    // Every item is handled in turn
    for id in ["s-ix-generate", "s-ix-save", "s-ix-upload"] {
        assert!(disabled(&h, id), "{id} must be disabled");
    }
}

/// Covers: [F-T-08][S-TOOL-21] the text format lists the files of the folder and its subfolders
#[test]
fn text_format_lists_nested_files() {
    // Scenario: folder /root, text format, Generate
    let (mut h, _f) = window("ix-text");
    text_index(&mut h);
    assert!(!disabled(&h, "s-ix-generate"));
    click(&mut h, "s-ix-generate");
    let out = text(&h, "s-ix-source");
    assert!(
        out.contains("alpha.txt") && out.contains("beta.txt"),
        "output: {out}"
    );
    assert!(!disabled(&h, "s-ix-save"));
}

/// Covers: [F-T-08][S-TOOL-21] a depth of one leaves out the nested file
#[test]
fn depth_one_drops_the_nested_file() {
    // Scenario: same folder with depth 1
    let (mut h, _f) = window("ix-depth");
    text_index(&mut h);
    h.state_mut().apply(IndexerAction::Depth(1.0));
    click(&mut h, "s-ix-generate");
    let out = text(&h, "s-ix-source");
    assert!(out.contains("alpha.txt"), "output: {out}");
    assert!(!out.contains("beta.txt"), "output: {out}");
}

/// Covers: [F-T-08][F-UP-10][S-TOOL-21] Save writes the output to the chosen path, Upload hands it to uploads
#[test]
fn save_and_upload_use_the_output() {
    // Scenario: generate, then Save to a picked path and Upload
    let (mut h, f) = window("ix-save");
    text_index(&mut h);
    click(&mut h, "s-ix-generate");
    // The chosen folder exists, as a real save dialog only offers existing ones
    f.mem_file("/out/.keep", b"");
    *f.io.save.lock().unwrap() = Some("/out/index.txt".to_owned());
    click(&mut h, "s-ix-save");
    let saved = f.fs.read(Path::new("/out/index.txt")).unwrap();
    assert!(String::from_utf8_lossy(&saved).contains("alpha.txt"));
    assert!(!text(&h, "s-ix-notice").is_empty());
    click(&mut h, "s-ix-upload");
    assert_eq!(f.tools.hub().take_uploads().len(), 1);
}

/// The window as the old one opens: 980 x 680 (the harness keeps 8 px at every side).
fn window_at_old_size(name: &str) -> (Harness<'static, IndexerState>, Fixture) {
    // The window opens at the standard size
    let (mut h, f) = window(name);
    h.set_size(vec2(996.0, 696.0));
    frames(&mut h);
    (h, f)
}

fn rect(h: &Harness<'static, IndexerState>, id: &str) -> egui::Rect {
    h.get_by(|n| n.author_id() == Some(id)).rect()
}

/// Asserts that `rect` is `x`, `y`, `w` by `h` in the old window (+ the harness's 8 px) within 2 px.
fn assert_old(rect: egui::Rect, (x, y, w, h): (f32, f32, f32, f32), what: &str) {
    let want = egui::Rect::from_min_size(egui::pos2(8.0 + x, 8.0 + y), vec2(w, h));
    // Each edge may be off by the rounding of the old picture only
    assert!(
        (rect.min - want.min).abs().max_elem() <= 2.0 && (rect.size() - want.size()).abs().max_elem() <= 2.0,
        "{what}: {rect:?}, the old window has {want:?}"
    );
}

/// The wide rectangles in the card colour, top to bottom and left to right: the cards.
fn cards(h: &Harness<'static, IndexerState>) -> Vec<egui::Rect> {
    let card = theme_of(h).palette().bg_card;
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
    cards.sort_by(|a, b| {
        (a.top(), a.left())
            .partial_cmp(&(b.top(), b.left()))
            .expect("numbers")
    });
    cards
}

/// The theme the fixture draws with.
fn theme_of(_h: &Harness<'static, IndexerState>) -> sx_ui_kit::theme::Theme {
    sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    )
}

/// Where `wanted` was painted, and in what colour.
fn painted(h: &Harness<'static, IndexerState>, wanted: &str) -> Option<(egui::Pos2, egui::Color32)> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The ink is the galley's own, or the shape's when the galley leaves it to the painter
            let ink = match t.galley.job.sections[0].format.color {
                egui::Color32::PLACEHOLDER => t.fallback_color,
                own => own,
            };
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some((t.pos, ink));
        }
        None
    })
}

/// Covers: [UI-S-10-01] the indexer is a toolbar over two panes as the old window: the folder box with Browse and Generate output
/// on the bar, the two option cards on the left, the generated output with Save as and Upload at the right (s-tool-21)
#[test]
fn indexer_shows_the_old_layout() {
    // Scenario: the window as it opens
    let (h, _f) = window_at_old_size("ix-layout");
    // The bar: Browse and Generate output are small buttons 4 px apart on its middle line
    assert_old(rect(&h, "s-ix-browse"), (374.0, 10.0, 75.0, 28.0), "Browse");
    assert_old(
        rect(&h, "s-ix-generate"),
        (453.0, 10.0, 138.0, 28.0),
        "Generate output",
    );
    // The two cards of the left pane, 12 px apart, each as wide as the pane's padding leaves
    let cards = cards(&h);
    assert!(cards.len() >= 2, "{cards:?}");
    assert_old(cards[0], (16.0, 63.0, 282.0, 374.0), "Index options card");
    assert_old(cards[1], (16.0, 449.0, 282.0, 216.0), "HTML output card");
    // The rows of the first card: the format choice, the depth with its hint and the five checkboxes at a 30 px pitch
    let ys: Vec<f32> = [
        "s-ix-format-html",
        "s-ix-depth",
        "s-ix-skip-hidden-folders",
        "s-ix-skip-hidden-files",
        "s-ix-folders-only",
        "s-ix-show-sizes",
        "s-ix-footer",
    ]
    .iter()
    .map(|id| rect(&h, id).center().y)
    .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
    assert!(
        (ys[3] - ys[2] - 30.0).abs() <= 1.5 && (ys[6] - ys[2] - 120.0).abs() <= 2.0,
        "{ys:?}"
    );
    // The output pane: Save as and Upload end at its 16 px padding, 8 px apart
    assert_old(rect(&h, "s-ix-save"), (745.0, 622.0, 113.0, 34.0), "Save as");
    assert_old(rect(&h, "s-ix-upload"), (866.0, 622.0, 98.0, 34.0), "Upload");
    // The invitation is in the middle of the room the output has: its block is 144 high with the hint on the last line, which is
    // 32 px of padding and half of that line (9 px) above the block's foot (old picture: block centre 357, so the hint's 388)
    let hint = rect(&h, "s-ix-hint");
    assert!(
        (hint.center().x - (8.0 + 655.0)).abs() <= 6.0 && (hint.center().y - (8.0 + 388.0)).abs() <= 6.0,
        "{hint:?}"
    );
}

/// Covers: [UI-S-10-02] Generate output and Upload are the accent buttons (`variant="primary"`): their words are painted in the
/// accent's ink while they work, Save as stays plain
#[test]
fn generate_and_upload_are_the_accent_buttons() {
    // Scenario: a folder is set and its index generated, so that both buttons work
    let (mut h, _f) = window_at_old_size("ix-accent");
    text_index(&mut h);
    click(&mut h, "s-ix-generate");
    let ink = theme_of(&h).accent.foreground;
    assert_eq!(painted(&h, "Generate output").expect("Generate").1, ink);
    assert_eq!(painted(&h, "Upload").expect("Upload").1, ink);
    assert_ne!(painted(&h, "Save as…").expect("Save as").1, ink);
}

/// Covers: [UI-S-10-39] the output format is the segmented choice HTML | Text | XML | JSON with the chosen one selected; a click
/// on another segment changes the format and the card under the options follows it
#[test]
fn the_format_is_a_segmented_choice_and_the_second_card_follows_it() {
    // Scenario: HTML is the default
    let (mut h, _f) = window_at_old_size("ix-seg");
    assert!(has(&h, "s-ix-card-html") && !has(&h, "s-ix-card-xml"));
    click(&mut h, "s-ix-format-xml");
    // The XML card replaced the HTML one
    assert!(has(&h, "s-ix-card-xml") && !has(&h, "s-ix-card-html"));
    assert!(
        h.get_by(|n| n.author_id() == Some("s-ix-format-xml"))
            .accesskit_node()
            .is_selected()
            == Some(true)
    );
}

/// Covers: [UI-S-10-40] a failed generation shows its reason in a box above the output area, which keeps its invitation
#[test]
fn a_failed_generation_is_a_box_above_the_invitation() {
    // Scenario: the folder does not exist
    let (mut h, _f) = window_at_old_size("ix-fail");
    h.state_mut()
        .apply(IndexerAction::Folder("/no/such/folder".to_owned()));
    frames(&mut h);
    click(&mut h, "s-ix-generate");
    // The reason is a node of its own and the invitation is still there under it
    assert!(!text(&h, "s-ix-error").is_empty());
    assert!(rect(&h, "s-ix-error").bottom() <= rect(&h, "s-ix-hint").top());
}

/// Covers: [UI-S-10-41] once the output is ready the state is a pill beside the heading
#[test]
fn the_ready_state_is_a_pill_beside_the_heading() {
    // Scenario: generate a text index
    let (mut h, _f) = window_at_old_size("ix-ready");
    text_index(&mut h);
    click(&mut h, "s-ix-generate");
    assert_eq!(text(&h, "s-ix-state"), "Ready to save or upload");
    let (heading, pill) = (
        painted(&h, "Generated output").expect("heading").0,
        rect(&h, "s-ix-state"),
    );
    // The pill is at the right end of the heading's row
    assert!(
        pill.left() > heading.x + 100.0 && (pill.center().y - heading.y).abs() < 12.0,
        "{heading:?} {pill:?}"
    );
}

fn has(h: &Harness<'static, IndexerState>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Covers: [UI-S-10-42] the CSS file's Browse button asks the picker for a file and puts its path in the CSS box; a cancelled
/// picker leaves the box as it was
#[test]
fn browse_css_puts_the_chosen_file_in_the_css_box() {
    // Scenario: custom CSS on, the picker answers once and then cancels
    let (mut h, f) = window_at_old_size("ix-css");
    h.state_mut().apply(IndexerAction::CustomCss(true));
    frames(&mut h);
    *f.io.file.lock().unwrap() = Some("/css/mine.css".to_owned());
    click(&mut h, "s-ix-css-browse");
    assert_eq!(text(&h, "s-ix-css-path"), "/css/mine.css");
    // Cancelled: the path stays
    *f.io.file.lock().unwrap() = None;
    click(&mut h, "s-ix-css-browse");
    assert_eq!(text(&h, "s-ix-css-path"), "/css/mine.css");
}
