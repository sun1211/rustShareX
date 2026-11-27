//! Ports of `$TS destination-actions.test.ts` (MEGA part): login with the two-factor retry, folders and disconnect.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_feature_upload::mega::{
    DestinationActions, Folder, LOGIN_FAILED_MESSAGE, MegaClient, MegaError, MegaSession, NO_ACCOUNT_MESSAGE,
};
use sx_feature_upload::{MemoryStore, UploadersStore};
use sx_sharex_json::{Value, read_json};

/// A MEGA client that asks for the second factor until a code arrives, recording the codes it saw.
struct TwoFactor(Mutex<Vec<Option<String>>>);

impl MegaClient for TwoFactor {
    fn login(&self, _email: &str, _password: &str, code: Option<&str>) -> Result<MegaSession, MegaError> {
        self.0.lock().unwrap().push(code.map(str::to_owned));
        // Without a code MEGA asks for the second factor
        if code.is_none() {
            return Err(MegaError {
                code: -26,
                message: "two-factor".into(),
            });
        }
        Ok(MegaSession {
            session_id: "SID".into(),
            master_key: "AAAAAAAAAAAAAAAAAAAAAA".into(),
        })
    }
    fn folders(&self, _s: &MegaSession, _p: &str) -> Result<Vec<Folder>, MegaError> {
        Ok(vec![Folder {
            id: "F1".into(),
            name: "Shots".into(),
        }])
    }
}

/// A MEGA client that refuses every login with −9.
struct Refusing;

impl MegaClient for Refusing {
    fn login(&self, _e: &str, _p: &str, _c: Option<&str>) -> Result<MegaSession, MegaError> {
        Err(MegaError {
            code: -9,
            message: "Object (typically, node or user) not found".into(),
        })
    }
    fn folders(&self, _s: &MegaSession, _p: &str) -> Result<Vec<Folder>, MegaError> {
        Ok(vec![])
    }
}

/// Actions over a default uploaders document with `edits` applied, and the store.
fn setup(edits: &[(&str, &str)], mega: Arc<dyn MegaClient>) -> (DestinationActions, Arc<MemoryStore>) {
    let mut doc = sx_config::default_value("UploadersConfig").unwrap();
    // Apply each edit to the top-level member
    for (key, json) in edits {
        doc.as_object_mut()
            .unwrap()
            .insert(*key, read_json(json).unwrap());
    }
    let store = Arc::new(MemoryStore::new(doc));
    (DestinationActions::new(store.clone(), mega), store)
}

/// A top-level text member of the stored document.
fn member(store: &MemoryStore, key: &str) -> Value {
    store.get().as_object().unwrap().get(key).unwrap().clone()
}

/// Covers: [F-DST-027][F-CU-16][FS-10-09]
/// Ported: asks for the two-factor code on −26, logs in with it, keeps the session and drops the password
#[test]
fn asks_for_the_two_factor_code_on_minus_26_logs_in_with_it_keeps_the_session_and_drops_the_password() {
    let client = Arc::new(TwoFactor(Mutex::new(vec![])));
    let (actions, store) = setup(
        &[("MegaEmail", r#""a@b.c""#), ("MegaPassword", r#""pw""#)],
        client.clone(),
    );
    // 1. Without a session the list asks to connect first
    let listed = actions.list_mega("");
    assert_eq!(
        (listed.ok, listed.message.as_deref()),
        (false, Some(NO_ACCOUNT_MESSAGE))
    );
    // 2. The first login is refused with −26, which asks for the code
    let first = actions.login_mega(None);
    assert_eq!((first.ok, first.needs_code), (false, true));
    // 3. The retry with a code succeeds and only the retry carried it
    assert!(actions.login_mega(Some("123456")).ok);
    assert_eq!(*client.0.lock().unwrap(), vec![None, Some("123456".to_owned())]);
    // 4. The session is kept and the password dropped
    assert_eq!(member(&store, "MegaSessionID").as_str(), Some("SID"));
    assert_eq!(member(&store, "MegaPassword").as_str(), Some(""));
    // 5. With the session the folder tree lists
    let tree = actions.list_mega("");
    assert_eq!(
        (tree.ok, tree.items),
        (
            true,
            vec![Folder {
                id: "F1".into(),
                name: "Shots".into()
            }]
        )
    );
    // 6. Disconnect forgets the session and puts the folder back to the root
    actions.mega_logout();
    assert_eq!(member(&store, "MegaSessionID").as_str(), Some(""));
    assert_eq!(member(&store, "MegaMasterKey").as_str(), Some(""));
    let folder = member(&store, "MegaSelectedFolder");
    assert_eq!(
        folder.as_object().unwrap().get("Id").and_then(Value::as_str),
        Some("")
    );
}

/// Covers: [F-DST-027][F-CU-16][FS-10-09]
/// Ported: refuses to log in without both credentials and reports MEGA's error text
#[test]
fn refuses_to_log_in_without_both_credentials_and_reports_megas_error_text() {
    // 1. An empty password is refused before MEGA is asked
    let (no_password, _) = setup(&[("MegaEmail", r#""a@b.c""#)], Arc::new(Refusing));
    let outcome = no_password.login_mega(None);
    assert_eq!(
        (outcome.ok, outcome.message.as_deref()),
        (false, Some(LOGIN_FAILED_MESSAGE))
    );
    // 2. A refused login (−9) reports MEGA's text and does not ask for a code
    let (refused, _) = setup(
        &[("MegaEmail", r#""a@b.c""#), ("MegaPassword", r#""pw""#)],
        Arc::new(Refusing),
    );
    let outcome = refused.login_mega(None);
    assert_eq!(
        (outcome.ok, outcome.needs_code, outcome.message.is_some()),
        (false, false, true)
    );
}
