//! The OCR feature inside a real kernel: the `OCR` job and the window commands.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{FakeIo, Script};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_tools_data::{Ocr, OcrHost, OcrHub};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};

fn rig(script: Script) -> (TestKernel, OcrHub, Arc<FakeIo>) {
    // A kernel with the OCR feature over the scripted edge
    let io = FakeIo::new(script);
    let hub = OcrHub::new();
    let host = OcrHost::new(hub.clone(), io.clone());
    let k = TestKernel::with(KernelBuilder::new().add(Ocr::new(host)))
        .platform(fake_platform())
        .start()
        .unwrap();
    (k, hub, io)
}

/// Covers: [F-T-01][S-TOOL-10] `ocr.start` opens a picture from a file, refuses an unreadable one and counts both
#[test]
fn start_opens_a_file_or_refuses_it() {
    let (mut k, hub, _io) = rig(Script::default());
    k.dispatch_as(
        Origin::Ui,
        "ocr.start",
        json!({ "taskSettings": {}, "file": "/p/a.png" }),
    )
    .unwrap();
    k.settle().unwrap();
    assert!(hub.session().is_some());
    // A file that is not a picture fails with the start key
    let (mut bad, hub, _io) = rig(Script {
        png: None,
        ..Script::default()
    });
    let err = bad
        .dispatch_as(Origin::Ui, "ocr.start", json!({ "file": "/p/x.bin" }))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { ref key, .. } if key == "ocr-error-start"));
    assert!(hub.session().is_none());
}

/// Covers: [F-T-01][S-TOOL-10] `ocr.close` saves the text beside the file; the pack commands toggle the manager
#[test]
fn close_saves_the_text_and_packs_toggle() {
    let (mut k, hub, io) = rig(Script::default());
    k.dispatch_as(Origin::Ui, "ocr.start", json!({ "file": "/p/a.png" }))
        .unwrap();
    k.dispatch_as(Origin::Ui, "ocr.close", json!({ "text": "hello" }))
        .unwrap();
    assert!(hub.session().is_none());
    assert_eq!(
        io.files.lock().unwrap().get("/p/a.txt").map(String::as_str),
        Some("hello")
    );
    // The manager opens and closes
    k.dispatch_as(Origin::Ui, "ocr.packs.open", json!({})).unwrap();
    assert!(hub.packs_open());
    k.dispatch_as(Origin::Ui, "ocr.packs.close", json!({})).unwrap();
    assert!(!hub.packs_open());
}

/// Covers: [F-T-01] the `OCR` job kind is handled by `ocr.start`
#[test]
fn the_ocr_job_is_handled() {
    let (mut k, _hub, _io) = rig(Script::default());
    // The handler command is the one the job runs
    let handler = k.dispatcher().registry().handler_for(JobKind::OCR);
    assert_eq!(handler, Some("ocr.start"));
}
