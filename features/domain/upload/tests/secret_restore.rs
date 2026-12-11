//! A list edit of the destination window keeps each item's OWN secret (screen S-DEST-01, FTP account list, F-CU-13).
//!
//! The window works on the masked view (`UploaderConfig::view`): Remove and Duplicate send the list back with every secret as
//! the mask, and the service restores the real secret behind each mask. `$TS` `uploader-config-service.ts` `restoreMasked`
//! compares lists by POSITION, so after Remove of the first account the remaining one is read as "the first" and gets the
//! first account's password; the copy of Duplicate has no counterpart at its position and loses its password. These tests
//! state the intended behaviour (the password follows the account); they FAIL while the restore is positional.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_upload::{MemoryStore, UploaderConfig, UploadersStore};
use sx_sharex_json::{Value, read_json};

/// The service over a default document whose FTP account list holds `one` (password `pw1`) and `two` (password `pw2`).
fn setup() -> (UploaderConfig, Arc<MemoryStore>) {
    let mut doc = sx_config::default_value("UploadersConfig").unwrap();
    // Two accounts with different passwords, so a mix-up is visible
    doc.as_object_mut().unwrap().insert(
        "FTPAccountList",
        read_json(
            r#"[{"Name":"one","Host":"h1","Password":"pw1"},{"Name":"two","Host":"h2","Password":"pw2"}]"#,
        )
        .unwrap(),
    );
    let store = Arc::new(MemoryStore::new(doc));
    // No page needs a readiness rule here
    let service = UploaderConfig::new(store.clone(), Box::new(|_, _| false));
    (service, store)
}

/// The (name, password) pairs of the stored FTP account list.
fn stored_accounts(store: &MemoryStore) -> Vec<(String, String)> {
    let doc = store.get();
    let list = doc
        .as_object()
        .unwrap()
        .get("FTPAccountList")
        .unwrap()
        .as_array()
        .unwrap()
        .to_vec();
    // One pair per account
    list.iter()
        .map(|account| {
            let account = account.as_object().unwrap();
            let text = |key: &str| account.get(key).and_then(Value::as_str).unwrap().to_owned();
            (text("Name"), text("Password"))
        })
        .collect()
}

/// The list the window holds: the masked view's `FTPAccountList` items.
fn window_list(service: &UploaderConfig) -> Vec<Value> {
    let view = service.view();
    view.as_object()
        .unwrap()
        .get("FTPAccountList")
        .unwrap()
        .as_array()
        .unwrap()
        .to_vec()
}

/// Covers: [S-DEST-01][F-CU-13] Remove of the first FTP account leaves the second one with ITS OWN password (bug: it gets the first's)
#[test]
fn removing_the_first_account_keeps_the_password_of_the_remaining_one() {
    let (service, store) = setup();
    // 1. The window removes account #1 from the masked list it holds and sends the rest back
    let mut list = window_list(&service);
    list.remove(0);
    assert_eq!(service.set("FTPAccountList", &Value::Array(list)), Ok(()));
    // 2. The one that remains is "two" and it must keep "pw2"
    assert_eq!(
        stored_accounts(&store),
        vec![("two".to_owned(), "pw2".to_owned())]
    );
}

/// Covers: [S-DEST-01][F-CU-13] Duplicate of the second FTP account gives the copy the password of ITS SOURCE (bug: it is empty)
#[test]
fn a_duplicate_carries_the_password_of_its_source() {
    let (service, store) = setup();
    // 1. The window duplicates account #2: the copy is the same masked item under a new name, at the end of the list
    let mut list = window_list(&service);
    let mut copy = list[1].clone();
    copy.as_object_mut()
        .unwrap()
        .insert("Name", Value::String("two (copy)".to_owned()));
    list.push(copy);
    assert_eq!(service.set("FTPAccountList", &Value::Array(list)), Ok(()));
    // 2. Both originals keep their passwords and the copy has the source's password "pw2"
    assert_eq!(
        stored_accounts(&store),
        vec![
            ("one".to_owned(), "pw1".to_owned()),
            ("two".to_owned(), "pw2".to_owned()),
            ("two (copy)".to_owned(), "pw2".to_owned()),
        ]
    );
}
