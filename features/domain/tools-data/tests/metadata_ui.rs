//! One kittest per metadata window state (S-TOOL-12): empty, opened by dialog, opened by job, a failed read, search,
//! copy all, strip with confirmation and cancel. Ported from: `$TS apps/desktop/e2e/tools-data.test.ts` (Metadata).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../../../../libs/metadata/tests/common/mod.rs"]
mod common;
mod fixture;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use fixture::{Fixture, fixture, i18n, theme};
use sx_feature_tools_data::data_tools::Tool;
use sx_feature_tools_data::metadata::ui::model::MetadataState;
use sx_feature_tools_data::metadata::ui::window::run_frame;

fn window(name: &str, arg: Option<String>) -> (Harness<'static, MetadataState>, Fixture) {
    let f = fixture(name);
    f.tools.hub().open(Tool::Metadata, arg);
    let mut h = Harness::builder().with_size(vec2(800.0, 600.0)).build_ui_state(
        |ui, s: &mut MetadataState| {
            let theme = theme(ui);
            run_frame(ui, s, &theme, &i18n());
        },
        MetadataState::new(f.tools.clone()),
    );
    h.input_mut().focused = true;
    // The queued read runs on the frame after the request, the rows draw on the next
    for _ in 0..4 {
        h.step();
    }
    (h, f)
}

fn has(h: &Harness<'static, MetadataState>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled(h: &Harness<'static, MetadataState>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn label(h: &Harness<'static, MetadataState>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let accesskit = node.accesskit_node();
    accesskit
        .value()
        .or_else(|| accesskit.label())
        .unwrap_or_default()
}

fn click(h: &mut Harness<'static, MetadataState>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    // Every item is handled in turn
    for _ in 0..4 {
        h.step();
    }
}

fn rows(h: &Harness<'static, MetadataState>) -> usize {
    (0..200).take_while(|n| has(h, &format!("s-md-row-{n}"))).count()
}

/// Covers: [F-T-06][S-TOOL-12] the window starts empty: hint shown, Copy and Strip disabled
#[test]
fn starts_empty_with_the_outputs_locked() {
    // Scenario: open the window without a file
    let (h, _f) = window("md-empty", None);
    assert!(has(&h, "s-md-message"));
    assert_eq!(rows(&h), 0);
    assert!(disabled(&h, "s-md-copy"));
    assert!(disabled(&h, "s-md-strip"));
}

/// Covers: [F-T-06][S-TOOL-12] opening a file through the dialog shows its name, path and one row per tag
#[test]
fn open_shows_name_path_and_rows() {
    // Scenario: answer the open dialog with a PNG, press Open
    let (mut h, f) = window("md-open", None);
    let path = f.disk_file("tagged.png", &common::png_with_metadata());
    *f.io.file.lock().unwrap() = Some(path.clone());
    click(&mut h, "s-md-open");
    assert_eq!(label(&h, "s-md-name"), "tagged.png");
    assert_eq!(label(&h, "s-md-path"), path);
    assert!(rows(&h) > 0, "no rows drawn");
    assert!(!disabled(&h, "s-md-copy"));
    // The count text names exactly the rows read
    assert!(label(&h, "s-md-count").contains(&rows(&h).to_string()));
}

/// Covers: [F-T-06][S-TOOL-12] a job with a file reads it as soon as the window opens
#[test]
fn a_job_file_is_read_on_open() {
    // Scenario: the window opens with the file as its request
    let f0 = fixture("md-job-src");
    let path = f0.disk_file("job.png", &common::png_with_metadata());
    let (h, _f) = window("md-job", Some(path));
    assert!(rows(&h) > 0);
    assert_eq!(label(&h, "s-md-name"), "job.png");
}

/// Covers: [F-T-06][S-TOOL-12] a file that cannot be read shows the reason and no rows
#[test]
fn a_missing_file_shows_the_failure() {
    // Scenario: the request names a file that is not there
    let (h, f) = window("md-missing", Some("/definitely/not/here.png".to_owned()));
    assert_eq!(rows(&h), 0);
    assert!(has(&h, "s-md-message"));
    assert!(disabled(&h, "s-md-strip"));
    drop(f);
}

/// Covers: [F-T-06][S-TOOL-12] a search that matches nothing shows the no-match line
#[test]
fn a_search_without_hits_shows_no_match() {
    // Scenario: open a PNG, search for text no tag has
    let f0 = fixture("md-search-src");
    let path = f0.disk_file("s.png", &common::png_with_metadata());
    let (mut h, _f) = window("md-search", Some(path));
    h.get_by(|n| n.author_id() == Some("s-md-search")).focus();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-md-search"))
        .type_text("zzzz-no-such-tag");
    // Every item is handled in turn
    for _ in 0..4 {
        h.step();
    }
    assert_eq!(rows(&h), 0);
    assert!(has(&h, "s-md-message"));
}

/// Covers: [F-T-06][S-TOOL-12] Copy all puts every row on the clipboard as text
#[test]
fn copy_all_copies_the_rows() {
    // Scenario: open a PNG, press Copy
    let f0 = fixture("md-copy-src");
    let path = f0.disk_file("c.png", &common::png_with_metadata());
    let (mut h, f) = window("md-copy", Some(path));
    click(&mut h, "s-md-copy");
    let copied = f.io.copied.lock().unwrap();
    assert_eq!(copied.len(), 1);
    assert!(
        copied[0].contains('\t') || copied[0].contains(':'),
        "copied: {}",
        copied[0]
    );
}

/// Covers: [F-T-06][S-TOOL-12] Strip asks first, and confirming removes the metadata and says so
#[test]
fn strip_asks_then_removes() {
    // Scenario: open a PNG, press Strip, confirm
    let f0 = fixture("md-strip-src");
    let path = f0.disk_file("strip.png", &common::png_with_metadata());
    let (mut h, f) = window("md-strip", Some(path.clone()));
    let before = rows(&h);
    click(&mut h, "s-md-strip");
    assert!(has(&h, "s-md-confirm"));
    click(&mut h, "s-md-confirm-strip");
    assert!(!has(&h, "s-md-confirm"));
    assert!(!label(&h, "s-md-notice").is_empty());
    assert!(rows(&h) < before, "rows {} -> {}", before, rows(&h));
    assert!(std::fs::metadata(&path).is_ok());
    drop(f);
}

/// Covers: [F-T-06][S-TOOL-12] declining the confirmation leaves the file and the rows untouched
#[test]
fn declining_the_strip_changes_nothing() {
    // Scenario: open a PNG, press Strip, cancel
    let f0 = fixture("md-cancel-src");
    let path = f0.disk_file("keep.png", &common::png_with_metadata());
    let before_bytes = std::fs::read(&path).unwrap();
    let (mut h, _f) = window("md-cancel", Some(path.clone()));
    let before = rows(&h);
    click(&mut h, "s-md-strip");
    click(&mut h, "s-md-confirm-cancel");
    assert!(!has(&h, "s-md-confirm"));
    assert_eq!(rows(&h), before);
    assert_eq!(std::fs::read(&path).unwrap(), before_bytes);
}

/// The window at the old window's size, without a file.
fn empty_at_old_size(name: &str) -> (Harness<'static, MetadataState>, Fixture) {
    let (mut h, f) = window(name, None);
    h.set_size(vec2(900.0, 650.0));
    h.run();
    (h, f)
}

/// Covers: [UI-S-10-01] the metadata window shows the old header, count line and empty state, in the old order (s-tool-12)
#[test]
fn metadata_shows_the_old_labels_in_order() {
    // Scenario: open the window without a file
    let (h, _f) = empty_at_old_size("md-labels");
    // The header is two columns side by side, so each is its own list
    assert_in_order(&h, &["No file selected", "Open or drop any supported file"]);
    assert_in_order(&h, &["Open…", "Copy all", "Strip metadata…"]);
    assert_in_order(
        &h,
        &[
            "Strip metadata…",
            "Metadata",
            "0 tags",
            "Open or drop a file to inspect its metadata",
            "Open or drop any supported file",
        ],
    );
}

/// Every entry of `wanted` is a node, each one after the one before it: lower, or further right on the same line.
fn assert_in_order(h: &Harness<'static, MetadataState>, wanted: &[&str]) {
    let mut last = egui::pos2(-1.0, -1.0);
    // The list is read top to bottom, as the old picture is
    for text in wanted {
        let next = h
            .query_all_by_label(text)
            // The group around the empty state has the same words but no rectangle of its own
            .filter(|n| n.accesskit_node().bounding_box().is_some())
            .map(|n| n.rect().left_center())
            // Only a node below the previous one, or further right on its line, keeps the order
            .filter(|p| p.y > last.y + 6.0 || ((p.y - last.y).abs() <= 6.0 && p.x > last.x))
            .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
        last = next.unwrap_or_else(|| panic!("no {text:?} after {last:?}"));
    }
}

/// Covers: [UI-S-10-02] Strip metadata… is a danger button: its words are painted in the error colour (`.btn.danger`)
#[test]
fn strip_is_a_danger_button() {
    // Scenario: with a file that can be stripped the button is on
    let f0 = fixture("md-danger-src");
    let path = f0.disk_file("d.png", &common::png_with_metadata());
    let (h, _f) = window("md-danger", Some(path));
    assert!(!disabled(&h, "s-md-strip"));
    // The painted label, found by its words
    let words = h
        .output()
        .shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry words
            if let egui::Shape::Text(t) = &s.shape {
                // The one with the label's words
                return (t.galley.text() == "Strip metadata…").then(|| t.clone());
            }
            None
        })
        .expect("the label was painted");
    let error = sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    )
    .palette()
    .error;
    // A laid out colour wins over the fallback one
    let laid = words.galley.job.sections[0].format.color;
    // A placeholder means the painter chose the colour
    let painter_chose = laid == egui::Color32::PLACEHOLDER;
    let colour = [laid, words.fallback_color][usize::from(painter_chose)];
    assert_eq!(colour, error);
}

/// Covers: [UI-S-10-16] a search without hits leaves Copy all and the search box usable: the old window disables them only
/// when the file has no rows (`disabled={rows.length === 0}`)
#[test]
fn a_search_without_hits_keeps_copy_and_search_on() {
    // Scenario: open a PNG, search for text no tag has
    let f0 = fixture("md-keep-src");
    let path = f0.disk_file("k.png", &common::png_with_metadata());
    let (mut h, _f) = window("md-keep", Some(path));
    h.get_by(|n| n.author_id() == Some("s-md-search")).focus();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-md-search"))
        .type_text("zzzz-no-such-tag");
    // Every item is handled in turn
    for _ in 0..4 {
        h.step();
    }
    assert_eq!(rows(&h), 0);
    assert!(!disabled(&h, "s-md-copy"));
    assert!(!disabled(&h, "s-md-search"));
}
