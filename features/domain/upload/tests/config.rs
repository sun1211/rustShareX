//! Ports of `$TS uploader-config-service.test.ts`: the window's masked view and guarded writes of `UploadersConfig`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use sx_feature_upload::{MemoryStore, Refusal, SECRET_MASK, UploaderConfig, UploadersStore};
use sx_sharex_json::{Value, read_json};

/// The service over a default document with `edits` (key, JSON text) applied, and the store it edits.
fn setup(edits: &[(&str, &str)]) -> (UploaderConfig, Arc<MemoryStore>, Arc<AtomicUsize>) {
    let mut doc = sx_config::default_value("UploadersConfig").unwrap();
    // Apply each edit to the top-level member
    for (key, json) in edits {
        doc.as_object_mut()
            .unwrap()
            .insert(*key, read_json(json).unwrap());
    }
    let store = Arc::new(MemoryStore::new(doc));
    // puush is configured when its key is set, the validator the TS test injects
    let service = UploaderConfig::new(
        store.clone(),
        Box::new(|id, doc| {
            id == "file:Puush"
                && doc
                    .as_object()
                    .and_then(|o| o.get("PuushAPIKey"))
                    .and_then(Value::as_str)
                    .is_some_and(|k| !k.is_empty())
        }),
    );
    let changes = Arc::new(AtomicUsize::new(0));
    let counter = changes.clone();
    service.on_changed(Box::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    (service, store, changes)
}

/// A member of the stored document.
fn stored(store: &MemoryStore, key: &str) -> Value {
    store.get().as_object().unwrap().get(key).unwrap().clone()
}

/// A member of a view.
fn member(view: &Value, key: &str) -> Value {
    view.as_object().unwrap().get(key).unwrap().clone()
}

/// Covers: [F-CU-12][S-DEST-01][FS-10-01]
#[test]
fn view_masks_stored_secrets_keeps_empty_ones_empty_and_reports_which_pages_are_ready() {
    // Scenario: a puush key and an empty SendSpace password
    let (service, _, _) = setup(&[("PuushAPIKey", "\"secret-key\"")]);
    let view = service.view();
    assert_eq!(member(&view, "PuushAPIKey").as_str(), Some(SECRET_MASK));
    assert_eq!(member(&view, "SendSpacePassword").as_str(), Some(""));
    let status = member(&view, "$status");
    assert_eq!(status.as_object().unwrap().get("puush"), Some(&Value::Bool(true)));
    assert_eq!(
        status.as_object().unwrap().get("dropbox"),
        Some(&Value::Bool(false))
    );
}

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn accounts_are_reduced_to_their_state_tokens_never_reach_the_window() {
    // Scenario: a connected Dropbox and a Flickr with a user token
    let (service, _, _) = setup(&[
        (
            "DropboxOAuth2Info",
            r#"{"Client_ID":"id","Client_Secret":"s","Token":{"access_token":"tok-A1","refresh_token":"r-B2"}}"#,
        ),
        ("FlickrOAuthInfo", r#"{"UserToken":"u","UserSecret":"s"}"#),
    ]);
    let view = service.view();
    let dropbox = member(&view, "DropboxOAuth2Info");
    assert_eq!(
        dropbox.as_object().unwrap().get("connected"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        dropbox
            .as_object()
            .unwrap()
            .get("clientId")
            .and_then(Value::as_str),
        Some("id")
    );
    assert_eq!(dropbox.as_object().unwrap().len(), 2);
    let flickr = member(&view, "FlickrOAuthInfo");
    assert_eq!(
        flickr.as_object().unwrap().get("connected"),
        Some(&Value::Bool(true))
    );
    // No token text may appear anywhere in the view
    let text = sx_sharex_json::write_json(&view, sx_sharex_json::WriteOptions::default()).unwrap();
    assert!(!text.contains("tok-A1") && !text.contains("r-B2"), "{text}");
}

/// Covers: [F-CU-12][S-DEST-01]
#[test]
fn set_writes_a_page_field_saves_the_uploaders_file_and_announces_the_change() {
    // Scenario: a text, a check and a port (clamped to the 16-bit range, never refused)
    let (service, store, changes) = setup(&[]);
    assert_eq!(service.set("DropboxUploadPath", &Value::from("/Pics")), Ok(()));
    assert_eq!(service.set("DropboxUseDirectLink", &Value::Bool(true)), Ok(()));
    assert_eq!(service.set("EmailSmtpPort", &Value::from(99_999_999_i64)), Ok(()));
    assert_eq!(stored(&store, "DropboxUploadPath").as_str(), Some("/Pics"));
    assert_eq!(stored(&store, "DropboxUseDirectLink"), Value::Bool(true));
    assert_eq!(stored(&store, "EmailSmtpPort").as_f64(), Some(65_535.0));
    assert_eq!(store.saves(), 3);
    assert_eq!(changes.load(Ordering::SeqCst), 3);
}

/// Covers: [F-CU-12][F-CU-13][S-DEST-01]
#[test]
fn set_refuses_unknown_paths_accounts_status_paths_and_values_of_the_wrong_type() {
    // Scenario: a path outside the pages, an account member, the status map, a string for a check
    let (service, store, _) = setup(&[]);
    let unknown = Err(Refusal::UnknownPath);
    assert_eq!(service.set("ApplicationVersion", &Value::from("x")), unknown);
    assert_eq!(
        service.set("DropboxOAuth2Info", &Value::Object(sx_sharex_json::Object::new())),
        unknown
    );
    assert_eq!(service.set("$status.puush", &Value::Bool(true)), unknown);
    assert_eq!(
        service.set("DropboxUseDirectLink", &Value::from("yes")),
        Err(Refusal::InvalidValue)
    );
    // An enum outside its members is refused too
    assert_eq!(
        service.set("ImgurAccountType", &Value::from("Nobody")),
        Err(Refusal::InvalidValue)
    );
    assert_eq!(store.saves(), 0);
}

/// Covers: [F-CU-13][S-DEST-01]
#[test]
fn a_secret_sent_back_as_the_mask_is_unchanged_a_new_value_replaces_it_empty_clears_it() {
    // Scenario: mask keeps, text replaces, "" clears
    let (service, store, _) = setup(&[("PuushAPIKey", "\"keep-me\"")]);
    assert_eq!(service.set("PuushAPIKey", &Value::from(SECRET_MASK)), Ok(()));
    assert_eq!(stored(&store, "PuushAPIKey").as_str(), Some("keep-me"));
    assert_eq!(store.saves(), 0);
    assert_eq!(service.set("PuushAPIKey", &Value::from("new")), Ok(()));
    assert_eq!(stored(&store, "PuushAPIKey").as_str(), Some("new"));
    assert_eq!(service.set("PuushAPIKey", &Value::from("")), Ok(()));
    assert_eq!(stored(&store, "PuushAPIKey").as_str(), Some(""));
}

/// Covers: [F-CU-13][S-DEST-01]
#[test]
fn lists_keep_the_secrets_of_items_the_window_sent_back_masked() {
    // Scenario: two FTP accounts; the window renames the first and sends passwords masked, adds a third with a new password
    let (service, store, _) = setup(&[(
        "FTPAccountList",
        r#"[{"Name":"one","Host":"h1","Password":"pw1"},{"Name":"two","Host":"h2","Password":"pw2"}]"#,
    )]);
    let sent = read_json(&format!(
        r#"[{{"Name":"uno","Host":"h1","Password":"{m}"}},{{"Name":"two","Host":"h2","Password":"{m}"}},{{"Name":"three","Host":"h3","Password":"fresh"}}]"#,
        m = SECRET_MASK
    ))
    .unwrap();
    assert_eq!(service.set("FTPAccountList", &sent), Ok(()));
    let list = stored(&store, "FTPAccountList");
    let pairs: Vec<(String, String)> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let o = a.as_object().unwrap();
            (
                o.get("Name").unwrap().as_str().unwrap().to_owned(),
                o.get("Password").unwrap().as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("uno".to_owned(), "pw1".to_owned()),
            ("two".to_owned(), "pw2".to_owned()),
            ("three".to_owned(), "fresh".to_owned())
        ]
    );
}

/// Covers: [F-CU-14][S-DEST-01][FS-10-11]
#[test]
fn disconnect_forgets_the_oauth2_token_but_keeps_the_client_oauth1_loses_its_token_set_other_paths_are_refused()
 {
    // Scenario: Dropbox (OAuth 2) and Flickr (OAuth 1), then a plain field
    let (service, store, _) = setup(&[
        (
            "DropboxOAuth2Info",
            r#"{"Client_ID":"id","Client_Secret":"s","Token":{"access_token":"tok"}}"#,
        ),
        (
            "FlickrOAuthInfo",
            r#"{"UserToken":"u","UserSecret":"s","AuthToken":"a","ConsumerKey":"ck"}"#,
        ),
    ]);
    // 1. OAuth 2: the token goes, the client stays
    assert_eq!(service.disconnect("DropboxOAuth2Info"), Ok(()));
    let dropbox = stored(&store, "DropboxOAuth2Info");
    let d = dropbox.as_object().unwrap();
    assert_eq!(d.get("Client_ID").and_then(Value::as_str), Some("id"));
    assert!(d.get("Token").unwrap().is_null());
    // 2. OAuth 1: the token set is emptied
    assert_eq!(service.disconnect("FlickrOAuthInfo"), Ok(()));
    let flickr = stored(&store, "FlickrOAuthInfo");
    let f = flickr.as_object().unwrap();
    assert_eq!(f.get("UserToken").and_then(Value::as_str), Some(""));
    assert_eq!(f.get("UserSecret").and_then(Value::as_str), Some(""));
    assert_eq!(f.get("AuthToken").and_then(Value::as_str), Some(""));
    assert_eq!(f.get("ConsumerKey").and_then(Value::as_str), Some("ck"));
    assert_eq!(service.disconnect("DropboxUploadPath"), Err(Refusal::UnknownPath));
    assert_eq!(store.saves(), 2);
}
