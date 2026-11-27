//! The upload commands through the kernel: the custom uploader library, the config view and what `state.inspect` shows.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_upload::{MemoryStore, Upload, UploadState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::FakeClock;

/// The kernel with the upload feature over an in-memory uploaders document.
fn rig() -> (TestKernel, Arc<MemoryStore>) {
    // The uploaders document starts at the schema defaults
    let p = fake_platform();
    let store = Arc::new(MemoryStore::new(
        sx_config::default_value("UploadersConfig").unwrap(),
    ));
    let feature = Upload::with_store(store.clone(), Arc::new(FakeClock::new(1, 0)), "21.0.0");
    let k = TestKernel::with(KernelBuilder::new().add(feature))
        .platform(p)
        .start()
        .unwrap();
    (k, store)
}

/// Dispatches as the UI and returns the output.
fn ui(k: &mut TestKernel, id: &str, params: Value) -> Value {
    k.dispatch_as(Origin::Ui, id, params).unwrap().output
}

/// Covers: [S-CU-01][F-CU-02]
#[test]
fn creating_and_updating_an_uploader_goes_through_commands_and_saves() {
    let (mut k, store) = rig();
    // 1. Create returns the index and the library lists it
    assert_eq!(ui(&mut k, "upload.custom.create", json!({})), json!(0));
    let ok = ui(
        &mut k,
        "upload.custom.update",
        json!({"index": 0, "patch": {"Name": "Mine", "RequestURL": "https://x.test/up", "DestinationType": "ImageUploader"}}),
    );
    assert_eq!(ok, json!(true));
    let lib = ui(&mut k, "upload.custom.library", json!({}));
    assert_eq!(lib["items"][0]["title"], json!("Mine"));
    // 2. A wrong type is refused and writes nothing
    let bad = ui(
        &mut k,
        "upload.custom.update",
        json!({"index": 0, "patch": {"Name": 5}}),
    );
    assert_eq!(bad, json!(false));
    // 3. Every change asked for a save
    assert!(store.saves() >= 2);
    // 4. The inspected state holds counts only
    assert_eq!(k.view().get::<UploadState>().unwrap().custom_count, 1);
}

/// Covers: [S-CU-01][F-CU-11]
#[test]
fn import_and_export_round_trip_through_commands() {
    let (mut k, _store) = rig();
    let text = r#"{"Version":"13.0.1","Name":"Imp","DestinationType":"ImageUploader","RequestMethod":"POST","RequestURL":"https://h.test/u"}"#;
    let report = ui(
        &mut k,
        "upload.custom.import",
        json!({"files": [{"name": "a.sxcu", "text": text}, {"name": "b.txt", "text": text}]}),
    );
    // Only the `.sxcu` file counts
    assert_eq!(report["imported"], json!(1));
    let file = ui(&mut k, "upload.custom.export", json!({"index": 0}));
    assert_eq!(file["fileName"], json!("Imp.sxcu"));
    // An unknown index is refused with the original's message
    let err = k.dispatch_as(Origin::Ui, "upload.custom.export", json!({"index": 9}));
    assert!(err.is_err());
}

/// Covers: [S-CU-01][F-CU-18]
#[test]
fn the_syntax_test_and_the_config_view_mask_secrets() {
    let (mut k, _store) = rig();
    let shown = ui(
        &mut k,
        "upload.custom.testSyntax",
        json!({"responseText": "{\"a\":\"b\"}", "expression": "{json:a}"}),
    );
    assert_eq!(shown, json!("b"));
    // A secret written through the command comes back masked and never reaches the inspected state
    ui(
        &mut k,
        "upload.config.set",
        json!({"path": "EmailPassword", "value": "topsecretvalue"}),
    );
    let view = ui(&mut k, "upload.config.view", json!({}));
    assert!(!view.to_string().contains("topsecretvalue"));
    let inspected = serde_json::to_string(k.view().get::<UploadState>().unwrap()).unwrap();
    assert!(!inspected.contains("topsecretvalue"));
}
