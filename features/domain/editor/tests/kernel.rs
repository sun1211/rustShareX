//! The editor feature inside a real kernel: the `ImageEditor` and `ImageBeautifier` jobs open sessions on the hub,
//! over a file system with a real PNG.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_editor::hub::EditorHub;
use sx_feature_editor::{Editor, session::encode_editor_image};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};
use sx_platform::fake::MemoryFileSystem;
use sx_raster::RgbaImage;

fn rig() -> (TestKernel, EditorHub) {
    // A fake folder with one real PNG and one text file
    let fs = MemoryFileSystem::new();
    let png = encode_editor_image(&RgbaImage::new(6, 4, vec![90; 6 * 4 * 4]).unwrap(), "png").unwrap();
    fs.seed(Path::new("/p/a.png"), &png);
    fs.seed(Path::new("/p/notes.txt"), b"not a picture");
    let mut p = fake_platform();
    p.fs = Arc::new(fs);
    let hub = EditorHub::default();
    let k = TestKernel::with(KernelBuilder::new().add(Editor::new(&p, hub.clone())))
        .platform(p)
        .start()
        .unwrap();
    (k, hub)
}

/// Covers: [F-ED-01][FS-14-01] the ImageEditor job opens a file, or the start screen without one
#[test]
fn image_editor_job_opens_a_file_or_the_start_screen() {
    let (mut k, hub) = rig();
    k.dispatch_as(
        Origin::Ui,
        "editor.open",
        json!({ "taskSettings": {}, "file": "/p/a.png" }),
    )
    .unwrap();
    k.settle().unwrap();
    let active = hub.active().unwrap();
    assert_eq!(active.image.as_ref().map(RgbaImage::width), Some(6));
    assert_eq!(active.path.as_deref(), Some("/p/a.png"));
    assert!(!active.beautify);
    // Without a file the start screen shows
    hub.finish(active.id, sx_feature_editor::hub::SessionOutcome::Cancelled);
    k.dispatch_as(Origin::Ui, "editor.open", json!({ "taskSettings": {} }))
        .unwrap();
    k.settle().unwrap();
    assert!(hub.active().unwrap().image.is_none());
}

/// Covers: [F-BEA-01][FS-14-01] the ImageBeautifier job opens the editor with the Background panel
#[test]
fn image_beautifier_job_opens_with_the_background_panel() {
    let (mut k, hub) = rig();
    k.dispatch_as(Origin::Ui, "editor.beautify", json!({ "file": "/p/a.png" }))
        .unwrap();
    k.settle().unwrap();
    assert!(hub.active().unwrap().beautify);
}

/// Covers: [F-ED-01] a file that is no picture opens nothing and is reported; close cancels the session
#[test]
fn a_text_file_is_refused_and_close_ends_the_session() {
    // Set up, act, then check the result
    let (mut k, hub) = rig();
    let err = k
        .dispatch_as(Origin::Ui, "editor.open", json!({ "file": "/p/notes.txt" }))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { ref key, .. } if key == "editor-error-open"));
    assert!(!hub.wants_open());
    k.dispatch_as(Origin::Ui, "editor.open", json!({})).unwrap();
    k.dispatch_as(Origin::Ui, "editor.close", json!({})).unwrap();
    assert!(!hub.wants_open());
}
