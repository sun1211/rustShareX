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
    let mut h = Harness::builder().with_size(vec2(820.0, 1100.0)).build_ui_state(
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
