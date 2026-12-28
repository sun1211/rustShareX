//! The account, MEGA and custom-uploader-test commands through the kernel, over the platform fakes.
//!
//! Covers: [F-CU-12][F-CU-14][S-DEST-01] accounts connect through commands whose answer lands in the state.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_upload::custom::{EngineResult, UploadEngine, UploadRequest};
use sx_feature_upload::mega::{Folder, MegaClient, MegaError, MegaSession};
use sx_feature_upload::{MemoryStore, Upload, UploadState};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::fake::{Exchange, FakeClock, ReplayHttpClient};
use sx_sharex_json::read_json;

/// The kernel over a document holding an Imgur client, with `exchanges` scripted on the HTTP client.
fn rig(
    exchanges: Vec<Exchange>,
    tweak: impl FnOnce(Upload) -> Upload,
) -> (TestKernel, Arc<MemoryStore>, ReplayHttpClient) {
    // Start from the schema defaults so the store holds a valid document
    let mut doc = sx_config::default_value("UploadersConfig").unwrap();
    doc.as_object_mut().unwrap().insert(
        "ImgurOAuth2Info",
        read_json(r#"{"Client_ID":"CID","Client_Secret":"CSEC"}"#).unwrap(),
    );
    let store = Arc::new(MemoryStore::new(doc));
    let http = ReplayHttpClient::new(exchanges);
    let mut platform = fake_platform();
    platform.http = Arc::new(http.clone());
    let feature = tweak(
        Upload::with_store(store.clone(), Arc::new(FakeClock::new(1_000, 0)), "21.0.0")
            .with_platform(&platform),
    );
    let k = TestKernel::with(KernelBuilder::new().add(feature))
        .platform(platform)
        .start()
        .unwrap();
    (k, store, http)
}

/// Dispatches as the UI.
fn ui(k: &mut TestKernel, id: &str, params: Value) -> Value {
    k.dispatch_as(Origin::Ui, id, params).unwrap().output
}

/// A MEGA client that asks for the two-factor code first.
struct ScriptedMega {
    logins: Mutex<Vec<Option<String>>>,
}

impl MegaClient for ScriptedMega {
    fn login(&self, _email: &str, _password: &str, code: Option<&str>) -> Result<MegaSession, MegaError> {
        self.logins.lock().unwrap().push(code.map(str::to_owned));
        // Without the code MEGA answers -26, as the real service does for a 2FA account
        match code {
            None => Err(MegaError {
                code: -26,
                message: "two-factor".into(),
            }),
            Some(_) => Ok(MegaSession {
                session_id: "SID".into(),
                master_key: "MK".into(),
            }),
        }
    }

    fn folders(&self, _session: &MegaSession, _parent: &str) -> Result<Vec<Folder>, MegaError> {
        Ok(vec![Folder {
            id: "n1".into(),
            name: "Private folder".into(),
        }])
    }
}

/// An engine that answers one fixed link for an upload.
struct LinkEngine;

impl UploadEngine for LinkEngine {
    fn upload(&self, _request: &UploadRequest<'_>) -> Result<EngineResult, String> {
        Ok(EngineResult {
            url: "https://x.test/a.png".into(),
            ..EngineResult::default()
        })
    }
    fn shorten(&self, _url: &str, _settings: &sx_sharex_json::Value) -> Result<EngineResult, String> {
        Err("no".into())
    }
    fn share(&self, _url: &str, _settings: &sx_sharex_json::Value) -> Result<EngineResult, String> {
        Err("no".into())
    }
}

/// Covers: [F-CU-12][F-CU-14][S-DEST-01][FS-10-06]
#[test]
fn a_pasted_pin_is_exchanged_on_a_job_and_the_token_is_stored() {
    // Criterion: complete sends the exchange through the platform client; the outcome shows in the state, the token only in the document
    let (mut k, store, http) = rig(
        vec![Exchange::ok(
            "POST",
            "https://api.imgur.com/oauth2/token",
            200,
            br#"{"access_token":"AT-SECRET","refresh_token":"RT","expires_in":3600,"account_username":"u"}"#,
        )],
        |u| u,
    );
    ui(
        &mut k,
        "upload.account.complete",
        json!({"member": "ImgurOAuth2Info", "code": "1234"}),
    );
    k.settle().unwrap();
    assert!(http.unused().is_empty());
    let state = serde_json::to_value(k.view().get::<UploadState>().unwrap()).unwrap();
    assert_eq!(state["account"]["ok"], json!(true), "{state}");
    // The token is stored but never inspected
    assert!(!state.to_string().contains("AT-SECRET"));
    let doc = sx_feature_upload::UploadersStore::get(&*store);
    assert!(format!("{doc:?}").contains("AT-SECRET"));
}

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn a_flow_that_fails_reports_its_message_and_without_a_platform_the_command_is_disabled() {
    // Criterion: no application key → the fixed message; no platform pieces → the command refuses
    let (mut k, _s, _h) = rig(vec![], |u| u);
    ui(
        &mut k,
        "upload.account.start",
        json!({"member": "DropboxOAuth2Info"}),
    );
    k.settle().unwrap();
    let state = serde_json::to_value(k.view().get::<UploadState>().unwrap()).unwrap();
    assert_eq!(state["account"]["ok"], json!(false), "{state}");
    assert_eq!(
        state["account"]["message"],
        json!(sx_feature_upload::NO_KEY_MESSAGE)
    );
    // A feature without the platform has no account service
    let bare = Upload::new(Arc::new(FakeClock::new(1, 0)), "21.0.0");
    let mut k2 = TestKernel::with(KernelBuilder::new().add(bare))
        .platform(fake_platform())
        .start()
        .unwrap();
    assert!(
        k2.dispatch_as(
            Origin::Ui,
            "upload.account.start",
            json!({"member": "DropboxOAuth2Info"})
        )
        .is_err()
    );
}

/// Covers: [F-CU-12][S-DEST-01][FS-10-09]
#[test]
fn mega_asks_for_the_two_factor_code_then_logs_in_and_lists_folders_without_inspecting_them() {
    // Criterion: -26 sets needsCode; the retry with the code stores the session; folder names stay out of the state
    let mega = Arc::new(ScriptedMega {
        logins: Mutex::new(Vec::new()),
    });
    let (mut k, store, _h) = rig(vec![], |u| u.with_mega(mega.clone()));
    // The stored credentials the login reads
    let mut doc = sx_feature_upload::UploadersStore::get(&*store);
    doc.as_object_mut()
        .unwrap()
        .insert("MegaEmail", sx_sharex_json::Value::String("a@b.test".into()));
    doc.as_object_mut()
        .unwrap()
        .insert("MegaPassword", sx_sharex_json::Value::String("pw".into()));
    sx_feature_upload::UploadersStore::replace(&*store, doc);
    ui(&mut k, "upload.mega.login", json!({}));
    k.settle().unwrap();
    let state = serde_json::to_value(k.view().get::<UploadState>().unwrap()).unwrap();
    assert_eq!(state["mega"]["needsCode"], json!(true), "{state}");
    ui(&mut k, "upload.mega.login", json!({"code": "123456"}));
    k.settle().unwrap();
    assert_eq!(
        mega.logins.lock().unwrap().as_slice(),
        &[None, Some("123456".to_owned())]
    );
    ui(&mut k, "upload.mega.list", json!({"parentId": ""}));
    k.settle().unwrap();
    let folders = ui(&mut k, "upload.mega.folders", json!({}));
    assert_eq!(folders[0]["name"], json!("Private folder"));
    let state = serde_json::to_string(k.view().get::<UploadState>().unwrap()).unwrap();
    assert!(
        !state.contains("Private folder") && !state.contains("SID") && !state.contains("pw"),
        "{state}"
    );
    // Logging out clears the stored session
    assert_eq!(ui(&mut k, "upload.mega.logout", json!({})), json!(true));
}

/// Covers: [F-CU-09][S-CU-01]
#[test]
fn the_custom_uploader_test_runs_through_the_engine_and_reports_when_there_is_none() {
    // Criterion: a created uploader tests to the engine's link; the default engine says it is missing
    let (mut k, _s, _h) = rig(vec![], |u| u.with_engine(Arc::new(LinkEngine)));
    ui(&mut k, "upload.custom.create", json!({}));
    let out = ui(
        &mut k,
        "upload.custom.test",
        json!({"kind": "ImageUploader", "index": 0}),
    );
    assert_eq!(out["status"], json!("Completed"), "{out}");
    assert_eq!(out["url"], json!("https://x.test/a.png"));
    // An index that does not exist runs nothing
    let none = ui(
        &mut k,
        "upload.custom.test",
        json!({"kind": "ImageUploader", "index": 9}),
    );
    assert_eq!(none["status"], json!("Cancelled"));
    let (mut k, _s, _h) = rig(vec![], |u| u);
    ui(&mut k, "upload.custom.create", json!({}));
    let out = ui(
        &mut k,
        "upload.custom.test",
        json!({"kind": "ImageUploader", "index": 0}),
    );
    assert_eq!(out["status"], json!("Failed"), "{out}");
}

/// Covers: [F-CU-12][S-DEST-01] owner review 2026-12-28 #14: while a sign-in step or a listing talks to the server the window knows it, and
/// it ends with the answer, also with a failed one
#[test]
fn a_step_that_talks_to_the_server_is_counted_until_it_ends() {
    // Nothing runs before the step, one while it waits, none after its answer
    let (mut k, _s, _h) = rig(vec![], |u| u);
    let running = |k: &TestKernel| k.view().get::<UploadState>().unwrap().running;
    assert_eq!(running(&k), 0);
    k.dispatch_as(
        Origin::Ui,
        "upload.account.start",
        json!({"member": "DropboxOAuth2Info"}),
    )
    .unwrap();
    assert_eq!(running(&k), 1);
    k.settle().unwrap();
    assert_eq!(running(&k), 0);
}
