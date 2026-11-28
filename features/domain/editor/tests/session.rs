//! The document lifecycle: save format, blank pictures, encoding and the exit confirmation. Ported from
//! `$TS packages/ui-dom/test/editor-session.test.tsx` (helpers and task-mode cases) and the Save-as cases of
//! `packages/core/test/editor/session.test.ts` that R3-16 deferred (session#14..#16).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::float_cmp)]

use sx_annotations::pt;
use sx_editor_core::{EditorCore, EditorTool, ImageEditorOptions, PointerInput};
use sx_feature_editor::session::{
    BlankImage, CancelStep, DocumentSession, ExitAnswer, ExitStep, Screen, encode_editor_image,
    make_blank_image, parse_hex, save_format_of,
};
use sx_raster::RgbaImage;

/// A core with a 200x100 white picture.
fn core() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(RgbaImage::new(200, 100, vec![255; 200 * 100 * 4]).unwrap());
    core
}

/// Draws a rectangle so the editor has unsaved changes.
fn draw(core: &mut EditorCore) {
    core.set_active_tool(EditorTool::Rectangle);
    core.pointer_down(&PointerInput::at(pt(10.0, 10.0)));
    core.pointer_move(&PointerInput::at(pt(80.0, 60.0)));
    core.pointer_up(&PointerInput::at(pt(80.0, 60.0)));
}

/// Covers: [F-ED-02] save format follows the extension; blank pictures are transparent or solid and clamped
#[test]
fn save_format_follows_the_extension_and_blank_pictures_are_clamped() {
    // 1. JPEG files are written as JPEG, everything else as PNG.
    let formats = ["/a/b.JPG", "/a/b.jpeg", "/a/b.png"].map(|p| save_format_of(Some(p)));
    assert_eq!(formats, ["jpeg", "jpeg", "png"]);
    assert_eq!(save_format_of(None), "png");
    // 2. A transparent and a solid red picture.
    let transparent = make_blank_image(&BlankImage {
        width: 2.0,
        height: 1.0,
        background: "Transparent".into(),
    });
    let red = make_blank_image(&BlankImage {
        width: 2.0,
        height: 1.0,
        background: "#FF0000".into(),
    });
    assert_eq!(transparent.data(), [0; 8]);
    assert_eq!(red.data(), [255, 0, 0, 255, 255, 0, 0, 255]);
    // 3. Sizes are clamped to 1..=10000.
    let clamped = make_blank_image(&BlankImage {
        width: 99_999.0,
        height: 0.0,
        background: "Transparent".into(),
    });
    assert_eq!((clamped.width(), clamped.height()), (10_000, 1));
}

/// Covers: [F-ED-02] colours read as #RRGGBB, #AARRGGBB or Transparent and nothing else
#[test]
fn hex_colours_parse_in_the_originals_forms() {
    assert_eq!(parse_hex("#FF8000"), Some([255, 128, 0, 255]));
    assert_eq!(parse_hex("80FF8000"), Some([255, 128, 0, 128]));
    assert_eq!(parse_hex(" transparent "), Some([0, 0, 0, 0]));
    // Unreadable values draw nothing.
    assert_eq!(parse_hex("#12345"), None);
    assert_eq!(parse_hex("red"), None);
}

/// Covers: [F-ED-03] session#14 encodes by the extension's format: PNG, JPEG, GIF, BMP
#[test]
fn encodes_by_the_formats_signature() {
    // The first three bytes tell the format
    let image = RgbaImage::new(2, 2, vec![255; 16]).unwrap();
    let head = |format: &str| encode_editor_image(&image, format).unwrap()[..3].to_vec();
    assert_eq!(head("png"), [0x89, 0x50, 0x4e]);
    assert_eq!(head("jpeg"), [0xff, 0xd8, 0xff]);
    assert_eq!(head("gif"), [0x47, 0x49, 0x46]);
    assert_eq!(head("bmp")[..2], [0x42, 0x4d]);
}

/// Covers: [F-ED-03][PS-04] session#15 and session#16 Save as writes what the pipeline writes; an unknown format is PNG
#[test]
fn unknown_formats_are_png_and_auto_jpeg_never_applies() {
    // A large noisy picture that auto-JPEG would otherwise switch to JPEG.
    let mut seed = 3_u32;
    let data: Vec<u8> = (0..400 * 400 * 4)
        .map(|_| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as u8
        })
        .collect();
    let image = RgbaImage::new(400, 400, data).unwrap();
    // 1. "webp" is not offered by Save as: PNG signature, never JPEG.
    let bytes = encode_editor_image(&image, "webp").unwrap();
    assert_eq!(bytes[..3], [0x89, 0x50, 0x4e]);
    // 2. The pipeline's encoder with the same settings gives the same bytes.
    let settings = sx_codecs::PrepareSettings {
        image_format: "png".into(),
        auto_use_jpeg: false,
        ..Default::default()
    };
    assert_eq!(bytes, sx_codecs::prepare_image(&image, &settings).unwrap().bytes);
}

/// Covers: [F-ED-01][FS-14-01] Cancel with unsaved changes asks first; with nothing changed or the prompt off it just cancels
#[test]
fn cancel_asks_only_when_there_are_unsaved_changes() {
    let mut core = core();
    let mut session = DocumentSession::new(true);
    session.picture_loaded();
    // 1. Nothing changed: Cancel cancels without a prompt.
    assert_eq!(session.request_cancel(&core, true), CancelStep::Finish);
    // 2. A change with the confirmation on asks; with it off Cancel just cancels.
    draw(&mut core);
    session.on_changed();
    assert_eq!(session.request_cancel(&core, true), CancelStep::AskExit);
    assert_eq!(session.request_cancel(&core, false), CancelStep::Finish);
}

/// Covers: [F-ED-01][FS-14-01] the answers to the exit confirmation: Cancel stays, No discards, Yes keeps the edits
#[test]
fn each_answer_to_the_exit_confirmation_has_its_own_outcome() {
    assert_eq!(DocumentSession::answer_exit(ExitAnswer::Cancel), ExitStep::Stay);
    assert_eq!(
        DocumentSession::answer_exit(ExitAnswer::No),
        ExitStep::Close { keep_changes: false }
    );
    assert_eq!(
        DocumentSession::answer_exit(ExitAnswer::Yes),
        ExitStep::Close { keep_changes: true }
    );
}

/// Covers: [F-ED-02][FS-14-14] a standalone editor starts at the start screen and a loaded picture opens the editor
#[test]
fn a_standalone_editor_starts_at_the_start_screen() {
    let mut core = core();
    let mut session = DocumentSession::new(false);
    // 1. No picture yet: the start screen.
    assert_eq!(session.screen(), Screen::Start);
    // 2. A loaded picture opens the editor and the picture is clean.
    session.picture_loaded();
    assert_eq!(session.screen(), Screen::Editor);
    assert!(!session.is_dirty(&core));
    // 3. Drawing makes it dirty; saving makes it clean again; the next change dirties it once more.
    draw(&mut core);
    session.on_changed();
    assert!(session.is_dirty(&core));
    session.mark_saved();
    assert!(!session.is_dirty(&core));
    session.on_changed();
    assert!(session.is_dirty(&core));
    // 4. A task-mode session never shows the start screen.
    assert_eq!(DocumentSession::new(true).screen(), Screen::Editor);
}
