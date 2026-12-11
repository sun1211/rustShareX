//! MEGA Disconnect writes the picked folder under the schema's key spelling (screen S-DEST-01, MEGA page, F-DST-027).
//!
//! The schema (`libs/config/src/generated.rs`, class `MegaFolderInfo`, from the original `MegaApiClient` folder info) names the
//! members `ID` and `Name`. `mega_logout` writes `Id`, so the saved file gets a stray `Id` member next to the schema's `ID`
//! and the folder id the uploader reads stays whatever it was. This test FAILS while the code writes `Id`. (The older test
//! `tests/mega.rs` `asks_for_the_two_factor_code_...` asserts the `Id` spelling and must change with the fix.)
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_upload::mega::{DestinationActions, Folder, MegaClient, MegaError, MegaSession};
use sx_feature_upload::{MemoryStore, UploadersStore};
use sx_sharex_json::{Value, read_json};

/// A MEGA client the logout never calls.
struct Unused;

impl MegaClient for Unused {
    fn login(&self, _e: &str, _p: &str, _c: Option<&str>) -> Result<MegaSession, MegaError> {
        // Logout does not log in
        panic!("mega_logout does not log in");
    }
    fn folders(&self, _s: &MegaSession, _p: &str) -> Result<Vec<Folder>, MegaError> {
        // Logout does not list folders
        panic!("mega_logout does not list folders");
    }
}

/// Covers: [F-DST-027][S-DEST-01] Disconnect resets `MegaSelectedFolder` to exactly the schema members `ID` and `Name`, both empty
#[test]
fn disconnect_writes_the_schema_keys_of_the_picked_folder() {
    // Scenario: a connected account with a picked folder
    let mut doc = sx_config::default_value("UploadersConfig").unwrap();
    doc.as_object_mut().unwrap().insert(
        "MegaSelectedFolder",
        read_json(r#"{"ID":"F1","Name":"Shots"}"#).unwrap(),
    );
    let store = Arc::new(MemoryStore::new(doc));
    let actions = DestinationActions::new(store.clone(), Arc::new(Unused));
    // 1. Disconnect
    actions.mega_logout();
    // 2. The folder member has exactly the schema's keys, in order, with empty texts
    let doc = store.get();
    let folder = doc.as_object().unwrap().get("MegaSelectedFolder").unwrap();
    let object = folder.as_object().unwrap();
    let keys: Vec<&str> = object.keys().collect();
    assert_eq!(keys, vec!["ID", "Name"]);
    assert_eq!(object.get("ID").and_then(Value::as_str), Some(""));
    assert_eq!(object.get("Name").and_then(Value::as_str), Some(""));
}

/// Covers: [F-DST-027][S-DEST-01] picking a MEGA folder stores it as exactly `{"ID": <id>, "Name": <name>}`, the keys the MEGA uploader reads
///
/// The test needs the `ui` feature (the window's decisions live in `ui::logic`): it runs under `cargo test --workspace`, where
/// the desktop app switches the feature on for every member, and under `cargo test -p sx-feature-upload --features ui`.
#[cfg(feature = "ui")]
#[test]
fn picking_a_mega_folder_stores_the_schema_keys_id_and_name() {
    use sx_feature_upload::ui::logic::stored_folder;
    // Scenario: the user picks the folder "Shots" with node id "F1" in the MEGA browser
    let folder = Folder {
        id: "F1".to_owned(),
        name: "Shots".to_owned(),
    };
    let stored = stored_folder("MegaFolderInfo", &folder);
    // 1. Exactly the two schema members, in this order, with the picked values
    let object = stored.as_object().expect("a folder is stored as an object");
    let keys: Vec<&str> = object.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["ID", "Name"]);
    assert_eq!(object.get("ID").and_then(|v| v.as_str()), Some("F1"));
    assert_eq!(object.get("Name").and_then(|v| v.as_str()), Some("Shots"));
}
