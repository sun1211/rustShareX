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
