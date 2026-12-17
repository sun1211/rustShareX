//! One kittest per QR window state (S-TOOL-11): empty, typed, copy, save, scan, upload and a refused content.
//! Ported from: `$TS apps/desktop/e2e/tools-data.test.ts` (QR code window) and `packages/ui-dom` QR tests.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod fixture;

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use fixture::{Fixture, fixture, i18n, theme};
use std::path::Path;
use sx_feature_tools_data::data_tools::Tool;
use sx_feature_tools_data::qr::ui::model::QrState;
use sx_feature_tools_data::qr::ui::window::run_frame;
use sx_platform::clipboard::ClipboardKind;
use sx_platform::fs::FileSystem;

fn window(name: &str) -> (Harness<'static, QrState>, Fixture) {
    // The steps below run in order in `window`
    let f = fixture(name);
    f.tools.hub().open(Tool::Qr, None);
    let mut h = Harness::builder().with_size(vec2(760.0, 560.0)).build_ui_state(
        |ui, s: &mut QrState| {
            let theme = theme(ui);
            run_frame(ui, s, &theme, &i18n());
        },
        QrState::new(f.tools.clone()),
    );
    h.input_mut().focused = true;
    h.run();
    (h, f)
}

/// Lets the click or typing reach the state and the next frame draw its effect.
fn settle(h: &mut Harness<'static, QrState>) {
    h.step();
    h.step();
    h.step();
}

fn has(h: &Harness<'static, QrState>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled(h: &Harness<'static, QrState>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn click(h: &mut Harness<'static, QrState>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    settle(h);
}

fn type_into(h: &mut Harness<'static, QrState>, text: &str) {
    // The field takes the typing only once it holds the focus
    h.get_by(|n| n.author_id() == Some("s-qr-content")).focus();
    h.run();
    h.get_by(|n| n.author_id() == Some("s-qr-content"))
        .type_text(text);
    settle(h);
}

fn label(h: &Harness<'static, QrState>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
}

/// Covers: [F-T-02][S-TOOL-11] with no content the hint shows and Copy, Save and Upload are disabled
#[test]
fn empty_content_shows_the_hint_and_locks_the_outputs() {
    // Scenario: open the window without text
    let (h, _f) = window("qr-empty");
    assert!(has(&h, "s-qr-empty"));
    assert!(!has(&h, "s-qr-preview"));
    // Every item is handled in turn
    for id in ["s-qr-copy", "s-qr-save", "s-qr-upload"] {
        assert!(disabled(&h, id), "{id} must be disabled without a code");
    }
}

/// Covers: [F-T-02][S-TOOL-11] typing content makes the preview and enables the outputs; clearing returns to the hint
#[test]
fn typing_makes_a_code_and_clearing_returns_to_the_hint() {
    // Scenario: type a URL, then clear it
    let (mut h, _f) = window("qr-typing");
    type_into(&mut h, "https://getsharex.com");
    assert_eq!(h.state().text(), "https://getsharex.com");
    assert!(has(&h, "s-qr-preview"), "no preview after typing");
    assert!(!disabled(&h, "s-qr-copy"));
    // Clearing the box is the same action the field sends when emptied
    h.state_mut()
        .apply(sx_feature_tools_data::qr::ui::model::QrAction::Text(String::new()));
    settle(&mut h);
    assert!(has(&h, "s-qr-empty"));
    assert!(!has(&h, "s-qr-preview"));
}

/// Covers: [F-T-02][S-TOOL-11] Copy image puts a picture on the clipboard
#[test]
fn copy_puts_the_code_picture_on_the_clipboard() {
    // Scenario: type, press Copy image
    let (mut h, f) = window("qr-copy");
    type_into(&mut h, "copy me");
    click(&mut h, "s-qr-copy");
    assert!(
        f.clipboard.writes().contains(&ClipboardKind::Image),
        "writes: {:?}",
        f.clipboard.writes()
    );
}

/// Covers: [F-T-02][S-TOOL-11] Save writes a PNG to the chosen path and the status says so
#[test]
fn save_writes_a_png_and_reports_it() {
    // Scenario: type, answer the save picker, press Save
    let (mut h, f) = window("qr-save");
    type_into(&mut h, "hello qr");
    *f.io.save.lock().unwrap() = Some("/out/qr-saved.png".to_owned());
    click(&mut h, "s-qr-save");
    let bytes = f.fs.read(Path::new("/out/qr-saved.png")).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert_eq!(label(&h, "s-qr-status"), "QR code saved.");
}

/// Covers: [F-T-02][S-TOOL-11] scanning the saved picture decodes its content back into the box
#[test]
fn scan_image_decodes_the_saved_code() {
    // Scenario: save a code, clear the box, scan the file
    let (mut h, f) = window("qr-scan");
    type_into(&mut h, "round trip 42");
    *f.io.save.lock().unwrap() = Some("/out/qr-scan.png".to_owned());
    click(&mut h, "s-qr-save");
    let mut cleared = QrState::new(f.tools.clone());
    cleared.apply(sx_feature_tools_data::qr::ui::model::QrAction::Text(String::new()));
    *h.state_mut() = cleared;
    *f.io.file.lock().unwrap() = Some("/out/qr-scan.png".to_owned());
    click(&mut h, "s-qr-scan-image");
    assert_eq!(h.state().text(), "round trip 42");
    assert_eq!(label(&h, "s-qr-status"), "Decoded 1 value(s).");
}

/// Covers: [F-T-02][F-UP-10][S-TOOL-11] Upload hands the code picture to the image task pipeline
#[test]
fn upload_hands_the_code_picture_to_the_pipeline() {
    // Scenario: type, press Upload
    let (mut h, f) = window("qr-upload");
    type_into(&mut h, "upload me");
    click(&mut h, "s-qr-upload");
    let tasks = f.screen.tasks.lock().unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(&tasks[0][1..4], b"PNG");
}

/// Covers: [F-T-02][S-TOOL-11] a content that is too large says so and draws no code
#[test]
fn a_content_that_is_too_large_says_so() {
    // Scenario: 5000 characters do not fit any QR code
    let (mut h, _f) = window("qr-large");
    type_into(&mut h, &"x".repeat(5000));
    assert_eq!(
        label(&h, "s-qr-status"),
        "The content is too large for a QR code."
    );
    assert!(!has(&h, "s-qr-preview"));
    assert!(disabled(&h, "s-qr-copy"));
}

/// Covers: [F-T-02][S-TOOL-11] a cancelled picker scans nothing and saves nothing
#[test]
fn cancelled_pickers_change_nothing() {
    // Scenario: both pickers answer cancel
    let (mut h, f) = window("qr-cancel");
    type_into(&mut h, "keep");
    click(&mut h, "s-qr-scan-image");
    click(&mut h, "s-qr-save");
    assert_eq!(h.state().text(), "keep");
    assert_eq!(label(&h, "s-qr-status"), "");
    assert!(!f.fs.exists(Path::new("/out/qr-saved.png")));
}

/// The window at the old window's size.
fn at_old_size(name: &str) -> (Harness<'static, QrState>, Fixture) {
    let (mut h, f) = window(name);
    h.set_size(egui::vec2(940.0, 610.0));
    settle(&mut h);
    (h, f)
}

/// Whether `wanted` was painted, and where.
fn painted_at(h: &Harness<'static, QrState>, wanted: &str) -> Option<egui::Pos2> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some(t.pos);
        }
        None
    })
}

/// Covers: [UI-S-10-01] the QR window shows the old scan buttons, the content box with its hint, the size row and the code
/// column's words, each where the old window has it (s-tool-11)
#[test]
fn qr_shows_the_old_labels_in_order() {
    // Scenario: the window as it opens
    let (h, _f) = at_old_size("qr-labels");
    let at = |words: &str| painted_at(&h, words).unwrap_or_else(|| panic!("{words:?} is not on the screen"));
    // The toolbar, left to right
    let bar = [at("Scan screen"), at("Scan region…"), at("Scan image…")];
    assert!(
        bar[0].x < bar[1].x && bar[1].x < bar[2].x && bar[2].y < 46.0,
        "{bar:?}"
    );
    // The left column, top to bottom
    let left = [
        at("Content"),
        at("Enter text or a URL to encode"),
        at("QR code size:"),
    ];
    assert!(
        left[0].y < left[1].y && left[1].y < left[2].y && left[2].x < 560.0,
        "{left:?}"
    );
    // The code column at the right: the box's words above the three buttons
    let empty = at("Enter content to generate a QR code");
    let buttons = [at("Copy image"), at("Save…"), at("Upload")];
    assert!(empty.x > 560.0 && buttons[0].y > empty.y, "{empty:?} {buttons:?}");
    assert!(
        buttons[0].x < buttons[1].x && buttons[1].x < buttons[2].x,
        "{buttons:?}"
    );
}

/// Covers: [UI-S-10-23] the code box is a white square of 260 px in the right column, in the dark theme too (`.tool-qr-box`)
#[test]
fn the_code_box_is_a_white_square() {
    // Scenario: the window as it opens (the tests draw the dark theme)
    let (h, _f) = at_old_size("qr-box");
    let boxed = h.output().shapes.iter().find_map(|s| {
        // Only a white rectangle can be the box
        if let egui::Shape::Rect(r) = &s.shape {
            return (r.fill == egui::Color32::WHITE && r.rect.width() > 200.0).then_some(r.rect);
        }
        None
    });
    let boxed = boxed.expect("a white box");
    assert!(
        (boxed.width() - 260.0).abs() < 0.5 && (boxed.height() - 260.0).abs() < 0.5,
        "{boxed:?}"
    );
    assert!(boxed.left() > 560.0, "{boxed:?}");
}
