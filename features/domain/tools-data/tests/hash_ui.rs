//! One kittest per hash checker state (S-TOOL-20): empty, checking a file, matching, differing, comparing two files
//! and a missing file. Ported from: `$TS apps/desktop/e2e/tools-data.test.ts` (Hash checker window).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod fixture;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use fixture::{Fixture, fixture, i18n, theme};
use std::time::Duration;
use sx_feature_tools_data::data_tools::Tool;
use sx_feature_tools_data::hash::ui::model::HashState;
use sx_feature_tools_data::hash::ui::window::run_frame;

/// SHA-256 of "abc".
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

fn window(name: &str) -> (Harness<'static, HashState>, Fixture) {
    // The steps below run in order in `window`
    let f = fixture(name);
    f.tools.hub().open(Tool::Hash, None);
    let mut h = Harness::builder().with_size(vec2(720.0, 520.0)).build_ui_state(
        |ui, s: &mut HashState| {
            let theme = theme(ui);
            run_frame(ui, s, &theme, &i18n());
        },
        HashState::new(f.tools.clone()),
    );
    h.input_mut().focused = true;
    h.run();
    (h, f)
}

fn node_value(h: &Harness<'static, HashState>, id: &str) -> String {
    let node = h.get_by(|n| n.author_id() == Some(id));
    let accesskit = node.accesskit_node();
    accesskit
        .value()
        .or_else(|| accesskit.label())
        .unwrap_or_default()
}

fn disabled(h: &Harness<'static, HashState>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn click(h: &mut Harness<'static, HashState>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run();
}

/// Frames until the worker has produced a result (the hash runs on its own thread).
fn wait_for_result(h: &mut Harness<'static, HashState>) {
    // The steps below run in order in `wait_for_result`
    // Every item is handled in turn
    for _ in 0..400 {
        h.step();
        // Only the case that applies is handled
        if !node_value(h, "s-hc-result").is_empty() {
            // Nothing more to do here
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no hash result");
}

/// Covers: [F-T-05][S-TOOL-20] the window opens with no files, the second row hidden and a Check button
#[test]
fn opens_empty_with_a_single_file_row() {
    // Scenario: open the window with nothing set
    let (h, _f) = window("hash-empty");
    assert!(h.query_by(|n| n.author_id() == Some("s-hc-check")).is_some());
    assert!(h.query_by(|n| n.author_id() == Some("s-hc-second")).is_none());
    assert_eq!(node_value(&h, "s-hc-result"), "");
}

/// Covers: [F-T-05][S-TOOL-20] checking a file with "abc" shows the SHA-256 digest
#[test]
fn checking_a_file_shows_its_sha256() {
    // Scenario: a file holding "abc", Check
    let (mut h, f) = window("hash-check");
    let path = f.disk_file("abc.txt", b"abc");
    h.state().drop_file(&path);
    h.run();
    click(&mut h, "s-hc-check");
    wait_for_result(&mut h);
    assert_eq!(node_value(&h, "s-hc-result").to_lowercase(), ABC);
}

/// Covers: [F-T-05][S-TOOL-20] a target equal to the result marks a match
#[test]
fn a_matching_target_marks_match() {
    // Scenario: hash "abc", target is its digest
    let (mut h, f) = window("hash-match");
    let path = f.disk_file("abc.txt", b"abc");
    h.state().drop_file(&path);
    f.tools.hash().set_target_hash(ABC);
    click(&mut h, "s-hc-check");
    wait_for_result(&mut h);
    assert_eq!(node_value(&h, "s-hc-target-box"), "match");
}

/// Covers: [F-T-05][S-TOOL-20] a different target marks a difference
#[test]
fn a_different_target_marks_differ() {
    // Scenario: hash "abc", target is another digest
    let (mut h, f) = window("hash-differ");
    let path = f.disk_file("abc.txt", b"abc");
    h.state().drop_file(&path);
    f.tools.hash().set_target_hash(&"0".repeat(64));
    click(&mut h, "s-hc-check");
    wait_for_result(&mut h);
    assert_eq!(node_value(&h, "s-hc-target-box"), "differ");
}

/// Covers: [F-T-05][S-TOOL-20] Compare two files shows the second row and compares the two digests
#[test]
fn compare_two_files_shows_the_second_row() {
    // Scenario: tick Compare, give two equal files
    let (mut h, f) = window("hash-two");
    let (a, b) = (f.disk_file("a.txt", b"abc"), f.disk_file("b.txt", b"abc"));
    f.tools.hash().set_compare_two_files(true);
    f.tools.hash().set_first_file(&a);
    f.tools.hash().set_second_file(&b);
    h.run();
    assert!(h.query_by(|n| n.author_id() == Some("s-hc-second")).is_some());
    click(&mut h, "s-hc-check");
    wait_for_result(&mut h);
    assert_eq!(node_value(&h, "s-hc-target-box"), "match");
}

/// Covers: [F-T-05][S-TOOL-20] a file that does not exist reports a failure and leaves no digest
#[test]
fn a_missing_file_leaves_no_digest() {
    // Scenario: Check a path that is not there
    let (mut h, f) = window("hash-missing");
    h.state().drop_file(&format!("{}/nope.bin", f.dir.display()));
    click(&mut h, "s-hc-check");
    // Every item is handled in turn
    for _ in 0..60 {
        h.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(node_value(&h, "s-hc-result"), "");
    assert!(!disabled(&h, "s-hc-check"));
}

/// The window at the old window's size.
fn at_old_size(name: &str) -> (Harness<'static, HashState>, Fixture) {
    let (mut h, f) = window(name);
    h.set_size(vec2(700.0, 560.0));
    h.run();
    (h, f)
}

/// Every entry of `wanted` is a node, each one after the one before it: lower, or further right on the same line.
fn assert_in_order(h: &Harness<'static, HashState>, wanted: &[&str]) {
    let mut last = egui::pos2(-1.0, -1.0);
    // The list is read top to bottom, as the old picture is
    for text in wanted {
        let next = h
            .query_all_by_label(text)
            // A node without a rectangle has no place in the order
            .filter(|n| n.accesskit_node().bounding_box().is_some())
            .map(|n| n.rect().left_center())
            // Only a node below the previous one, or further right on its line, keeps the order
            .filter(|p| p.y > last.y + 6.0 || ((p.y - last.y).abs() <= 6.0 && p.x > last.x))
            .min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap());
        last = next.unwrap_or_else(|| panic!("no {text:?} after {last:?}"));
    }
}

/// The colour the words `wanted` were painted in.
fn painted_colour(h: &Harness<'static, HashState>, wanted: &str) -> egui::Color32 {
    let words = h
        .output()
        .shapes
        .iter()
        .find_map(|s| {
            // Only text shapes carry words
            if let egui::Shape::Text(t) = &s.shape {
                // The one with the wanted words
                return (t.galley.text() == wanted).then(|| t.clone());
            }
            None
        })
        .expect("the words were painted");
    let laid = words.galley.job.sections[0].format.color;
    // A placeholder means the painter chose the colour
    let painter_chose = laid == egui::Color32::PLACEHOLDER;
    [laid, words.fallback_color][usize::from(painter_chose)]
}

/// The theme the fixture draws with.
fn dark() -> sx_ui_kit::theme::Theme {
    sx_ui_kit::theme::Theme::new(
        sx_ui_kit::theme::Mode::Dark,
        sx_ui_kit::theme::Accent::default_accent(),
    )
}

/// Covers: [UI-S-10-01] the hash checker shows the old card titles, row labels and buttons, in the old order (s-tool-20)
#[test]
fn hash_checker_shows_the_old_labels_in_order() {
    // Scenario: the window as it opens
    let (h, _f) = at_old_size("hash-labels");
    assert_in_order(
        &h,
        &[
            "Files",
            "Compare two files",
            "File:",
            "Browse…",
            "Hash type:",
            "Results",
            "Result",
            "Target hash",
            "Check",
        ],
    );
    // The row labels are words on the screen, not only the fields' names
    for words in ["File:", "Hash type:", "Result", "Target hash"] {
        assert!(is_painted(&h, words), "{words:?} is not on the screen");
    }
    // The old window has no line saying that nothing was compared
    assert!(!is_painted(&h, "No comparison"));
}

/// Whether `wanted` was painted.
fn is_painted(h: &Harness<'static, HashState>, wanted: &str) -> bool {
    h.output()
        .shapes
        .iter()
        .any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == wanted))
}

/// Covers: [UI-S-10-03] the progress bar is inside the Files card, under Hash type, and as wide as the card (s-tool-20)
#[test]
fn the_progress_bar_is_inside_the_files_card() {
    // Scenario: the window as it opens
    let (h, _f) = at_old_size("hash-progress-bar");
    let rect = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    let (kind, next) = (rect("s-hc-type"), rect("s-hc-results"));
    // The bar's track is the only rectangle 6 px high
    let bar = h
        .output()
        .shapes
        .iter()
        .find_map(|s| {
            // Only rectangles can be the track
            if let egui::Shape::Rect(r) = &s.shape {
                return ((r.rect.height() - 6.0).abs() < 0.5).then_some(r.rect);
            }
            None
        })
        .expect("the progress track was painted");
    assert!(bar.top() > kind.bottom(), "{bar:?} under {kind:?}");
    assert!(bar.bottom() < next.top(), "{bar:?} above {next:?}");
    assert!(bar.width() > 600.0, "{bar:?}");
}

/// Covers: [UI-S-10-02] Check is the accent button: its words are painted in the accent's ink (`.btn.primary`)
#[test]
fn check_is_the_accent_button() {
    // Scenario: the window as it opens
    let (h, _f) = at_old_size("hash-primary");
    assert_eq!(painted_colour(&h, "Check"), dark().accent.foreground);
}

/// Covers: [UI-S-10-17] matching hashes are told in the success colour (`.success-t`)
#[test]
fn matching_hashes_are_told_in_green() {
    // Scenario: hash "abc", target is its digest
    let (mut h, f) = window("hash-green");
    let path = f.disk_file("abc.txt", b"abc");
    h.state().drop_file(&path);
    f.tools.hash().set_target_hash(ABC);
    click(&mut h, "s-hc-check");
    wait_for_result(&mut h);
    h.run();
    let status = node_value(&h, "s-hc-status");
    assert!(!status.is_empty());
    assert_eq!(painted_colour(&h, &status), dark().palette().success);
}
