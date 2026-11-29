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
