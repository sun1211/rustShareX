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

/// A destination for the Vgyme page that is ready once its user key is non-empty.
struct VgymeReady;

impl sx_uploaders::types::Destination for VgymeReady {
    fn id(&self) -> &str {
        "image:Vgyme"
    }
    fn check_config(&self, config: &dyn sx_uploaders::types::ConfigSource) -> bool {
        // The same rule as the `$TS` Vgyme definition: a key must be set
        config.text("vgymeUserKey").is_some_and(|k| !k.is_empty())
    }
    fn plan(
        &self,
        _input: &sx_uploaders::types::UploadInput<'_>,
        _config: &dyn sx_uploaders::types::ConfigSource,
    ) -> Result<Vec<sx_uploaders::types::Operation>, sx_uploaders::types::PlanError> {
        Err(sx_uploaders::types::PlanError::Unsupported(
            "not planned here".into(),
        ))
    }
    fn map_results(
        &self,
        _results: &[sx_uploaders::types::OperationResult],
    ) -> sx_uploaders::types::UploadResult {
        sx_uploaders::types::UploadResult::default()
    }
}

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn a_page_is_ready_once_its_destination_validates_the_document() {
    // Criterion: `$status` follows the registry validator over the live document, not a constant
    let mut registry = sx_uploaders::registry::Registry::new();
    registry.register(Box::new(VgymeReady)).unwrap();
    let feature = Upload::new(Arc::new(FakeClock::new(1, 0)), "21.0.0").with_registry(registry);
    let mut k = TestKernel::with(KernelBuilder::new().add(feature))
        .platform(fake_platform())
        .start()
        .unwrap();
    let before = ui(&mut k, "upload.config.view", json!({}));
    assert_eq!(before["$status"]["vgyme"], json!(false));
    ui(
        &mut k,
        "upload.config.set",
        json!({"path": "VgymeUserKey", "value": "abc"}),
    );
    let after = ui(&mut k, "upload.config.view", json!({}));
    assert_eq!(after["$status"]["vgyme"], json!(true));
    // A page whose destination is not registered stays not ready
    assert_eq!(after["$status"]["imgur"], json!(false));
}

/// What `notifications.show_tip` received, as `title: text` (the notifications feature is not part of this kernel).
#[derive(Clone, Default, serde::Serialize)]
struct Tips {
    texts: Vec<String>,
}

/// Stands in for the notifications feature's `notifications.show_tip`.
struct TipProbe;

impl sx_kernel::Command for TipProbe {
    const ID: &'static str = "notifications.show_tip";
    type Params = Value;
    type Output = ();
    fn metadata() -> sx_kernel::CommandMeta {
        sx_kernel::CommandMeta {
            origins: &Origin::ALL,
            ..sx_kernel::CommandMeta::new("cmd.notifications.show_tip")
        }
    }
    fn run(ctx: &mut sx_kernel::Ctx, p: Value) -> Result<(), sx_kernel::CommandError> {
        ctx.write::<Tips, _>(|t| {
            t.texts.push(format!(
                "{}: {}",
                p["title"].as_str().unwrap_or_default(),
                p["text"].as_str().unwrap_or_default()
            ))
        })
    }
}

impl sx_kernel::Feature for TipProbe {
    fn id(&self) -> &'static str {
        "tip-probe"
    }
    fn kind(&self) -> sx_kernel::FeatureKind {
        sx_kernel::FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut sx_kernel::Installer) -> Result<(), sx_kernel::InstallError> {
        ins.slice(true, Tips::default())?;
        ins.command::<Self>()
    }
}

/// Covers: [F-UI-06][F-DST-001] owner review 2026-12-28 #11: choosing a destination that is not set up tells the user in one toast; one
/// that is set up, or needs nothing, says nothing
#[test]
fn choosing_a_destination_that_is_not_set_up_tells_the_user() {
    let p = fake_platform();
    let store = Arc::new(MemoryStore::new(
        sx_config::default_value("UploadersConfig").unwrap(),
    ));
    // The real destinations answer whether they are set up
    let feature =
        Upload::with_store(store.clone(), Arc::new(FakeClock::new(1, 0)), "21.0.0").with_platform(&p);
    let mut k = TestKernel::with(KernelBuilder::new().add(feature).add(TipProbe))
        .platform(p)
        .start()
        .unwrap();
    let tips = |k: &TestKernel| k.view().get::<Tips>().unwrap().texts.clone();
    // 1. Chevereto has no address and no key yet
    ui(&mut k, "upload.dest.check", json!({ "id": "image:Chevereto" }));
    assert_eq!(
        tips(&k),
        ["Chevereto is not set up: Open Destination settings to set it up."]
    );
    // 2. With both it is set up: nothing more is said
    ui(
        &mut k,
        "upload.config.set",
        json!({ "path": "CheveretoUploader.UploadURL", "value": "https://x.test/api/1/upload" }),
    );
    ui(
        &mut k,
        "upload.config.set",
        json!({ "path": "CheveretoUploader.APIKey", "value": "k" }),
    );
    ui(&mut k, "upload.dest.check", json!({ "id": "image:Chevereto" }));
    // 3. Paste2 needs no account
    ui(&mut k, "upload.dest.check", json!({ "id": "text:Paste2" }));
    assert_eq!(tips(&k).len(), 1);
    // 4. An id that is no destination is refused, not reported to the user as one that is not set up
    assert!(
        k.dispatch_as(
            Origin::Ui,
            "upload.dest.check",
            json!({ "id": "image:NoSuchHost" })
        )
        .is_err()
    );
    assert_eq!(tips(&k).len(), 1);
}

/// Covers: [F-UI-06][F-DST-001] owner review 2026-12-28 #13: this build ships no application keys, so a service that needs one cannot work
/// whatever the user sets up; the toast says that, also for Imgur, whose anonymous upload counts as set up. A key of the user's own ends it
#[test]
fn choosing_a_service_without_an_application_key_says_it_cannot_be_used() {
    let p = fake_platform();
    let store = Arc::new(MemoryStore::new(
        sx_config::default_value("UploadersConfig").unwrap(),
    ));
    let feature =
        Upload::with_store(store.clone(), Arc::new(FakeClock::new(1, 0)), "21.0.0").with_platform(&p);
    let mut k = TestKernel::with(KernelBuilder::new().add(feature).add(TipProbe))
        .platform(p)
        .start()
        .unwrap();
    // The toast a choice raises, `None` for none
    let mut tip = |id: &str| {
        let before = k.view().get::<Tips>().unwrap().texts.len();
        ui(&mut k, "upload.dest.check", json!({ "id": id }));
        k.view().get::<Tips>().unwrap().texts.get(before).cloned()
    };
    // 1. The key is part of an anonymous upload, of a sign-in or of a login
    for (id, label) in [
        ("image:Imgur", "Imgur"),
        ("text:Pastebin", "Pastebin"),
        ("file:SendSpace", "SendSpace"),
        ("file:Dropbox", "Dropbox"),
        ("image:Flickr", "Flickr"),
        ("shortener:BITLY", "bit.ly"),
        ("image:ImageShack", "ImageShack"),
        ("file:MediaFire", "MediaFire"),
    ] {
        assert_eq!(
            tip(id),
            Some(format!(
                "{label} cannot be used yet: This build has no application key for this service yet. Choose another one."
            )),
            "{id}"
        );
    }
    // 2. Paste.ee takes a key of the user, so it is only not set up
    assert_eq!(
        tip("text:Paste_ee"),
        Some("Paste.ee is not set up: Open Destination settings to set it up.".to_owned())
    );
    // 3. A client id in the settings file stands in for the missing key: Imgur works, Dropbox still needs its sign-in
    let mut doc = sx_feature_upload::UploadersStore::get(&*store);
    let own = sx_sharex_json::read_json(r#"{"Client_ID":"own","Client_Secret":"s"}"#).unwrap();
    // Both accounts get the same made-up client
    for member in ["ImgurOAuth2Info", "DropboxOAuth2Info"] {
        doc.as_object_mut().unwrap().insert(member, own.clone());
    }
    sx_feature_upload::UploadersStore::replace(&*store, doc);
    assert_eq!(tip("image:Imgur"), None);
    assert_eq!(
        tip("file:Dropbox"),
        Some("Dropbox is not set up: Open Destination settings to set it up.".to_owned())
    );
}
