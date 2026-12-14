//! Import of an original ShareX install or a `$TS` install, with the secrets moved to the store (R4-02).
//! Ported from: `$TS packages/core/test/services/import-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Options, Rig, VERSION};
use serde_json::{Value, json};
use std::path::Path;
use sx_kernel::CommandError;

const SRC: &str = "/home/Documents/ShareX";
const PROXY_KEY: &str = "app.ProxySettings.Password";
const AI_KEY: &str = "app.DefaultTaskSettings.ToolsSettings.AIOptions.OpenAIAPIKey";

/// An original install: plain proxy password, a DPAPI key, custom uploaders, a history and a preset.
fn seed_install(p: &sx_platform::bundle::Platform) {
    // Each call writes one file of the original install.
    let put = |path: &str, text: &str| {
        p.fs.write_atomic(Path::new(path), text.as_bytes(), false)
            .unwrap()
    };
    put(
        &format!("{SRC}/ApplicationConfig.json"),
        &format!(
            r#"{{"ApplicationVersion":"{VERSION}","ShowTray":false,"CustomScreenshotsPath":"C:\\Users\\me\\Pictures",
            "ProxySettings":{{"Host":"proxy","Password":"hunter2"}},
            "DefaultTaskSettings":{{"ToolsSettings":{{"AIOptions":{{"OpenAIAPIKey":"$DPAPIEncrypted$BLOB"}}}}}}}}"#
        ),
    );
    put(
        &format!("{SRC}/HotkeysConfig.json"),
        &format!(r#"{{"ApplicationVersion":"{VERSION}","Hotkeys":[]}}"#),
    );
    put(
        &format!("{SRC}/UploadersConfig.json"),
        &format!(
            r#"{{"ApplicationVersion":"{VERSION}","ImgurDirectLink":false,"MegaPassword":"mega-pass",
            "CustomUploadersList":[{{"Name":"mine"}}]}}"#
        ),
    );
    put(&format!("{SRC}/History.db"), "sqlite-bytes");
    put(&format!("{SRC}/ImageEffects/Retro.sxie"), "preset");
}

const ALL: [&str; 6] = [
    "settings",
    "workflows",
    "destinations",
    "customUploaders",
    "history",
    "imageEffects",
];

fn rig(dpapi: bool) -> Rig {
    Rig::with(
        Options {
            dpapi,
            ..Options::default()
        },
        seed_install,
    )
}

fn import(r: &mut Rig, items: &[&str]) -> Result<Value, CommandError> {
    r.ui("settings.install.import", json!({"folder": SRC, "items": items}))
}

fn status_of(report: &Value, item: &str) -> String {
    report["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["item"] == item)
        .map(|i| i["status"].as_str().unwrap().to_owned())
        .unwrap()
}

/// Every string of the report, to prove no value travels in it.
fn names(report: &Value, key: &str) -> Vec<String> {
    report[key]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// Covers: [F-SET-20][FS-02-08]
#[test]
fn inspect_finds_an_install_reports_an_empty_folder_and_an_unreadable_one() {
    let mut r = rig(false);
    let found = r.ui("settings.install.inspect", json!({})).unwrap();
    assert_eq!(found["status"], "found");
    assert_eq!(found["folder"], SRC);
    // A folder without an ApplicationConfig is nothing.
    let none = r
        .ui("settings.install.inspect", json!({"folder": "/nowhere"}))
        .unwrap();
    assert_eq!(none["status"], "nothing-found");
    // A file that no fallback can read is unreadable, not an empty install.
    r.put("/bad/ApplicationConfig.json", "{ not json");
    let bad = r
        .ui("settings.install.inspect", json!({"folder": "/bad"}))
        .unwrap();
    assert_eq!(bad["status"], "unreadable");
}

/// Covers: [F-SET-20]
#[test]
fn the_default_candidates_are_searched_in_order_without_duplicates() {
    let options = Options {
        candidates: vec!["/a".into(), "/a".into(), SRC.into(), SRC.into()],
        ..Options::default()
    };
    let mut r = Rig::with(options, seed_install);
    let found = r.ui("settings.install.inspect", json!({})).unwrap();
    assert_eq!(found["folder"], SRC);
}

/// Covers: [F-SET-20] (FR-01): an import that replaces the application document raises its revision, so readers look again.
/// The document is loaded first, so the import's own reload of a missing document cannot be what raises it.
#[test]
fn importing_the_application_document_raises_its_revision() {
    let mut r = rig(false);
    r.load();
    let before = r.docs().revision;
    import(&mut r, &ALL).unwrap();
    // The imported ShowTray is in the document, and the revision moved with it
    assert_eq!(r.app_member("ShowTray"), json!(false));
    assert!(
        r.docs().revision > before,
        "revision {} did not pass {before}",
        r.docs().revision
    );
}

/// Covers: [F-SET-20][FS-02-12]
#[test]
fn importing_everything_reports_each_item_and_moves_plain_secrets_to_the_store() {
    let mut r = rig(false);
    let report = import(&mut r, &ALL).unwrap();
    // Every item must be done.
    for item in ALL {
        assert_eq!(status_of(&report, item), "done", "{item}");
    }
    // The values arrived, the secrets are in the store and in no file.
    assert_eq!(r.app_member("ShowTray"), json!(false));
    assert_eq!(r.secret(PROXY_KEY).as_deref(), Some("hunter2"));
    assert_eq!(r.secret("uploaders.MegaPassword").as_deref(), Some("mega-pass"));
    let saved = r.read(&Rig::at("ApplicationConfig.json")).unwrap();
    let uploaders = r.read(&Rig::at("UploadersConfig.json")).unwrap();
    assert!(!saved.contains("hunter2") && !uploaders.contains("mega-pass"));
    // The report lists names, never values.
    let moved = names(&report, "secretsMoved");
    assert!(
        moved.contains(&"ApplicationConfig.json:ProxySettings.Password".to_owned()),
        "{moved:?}"
    );
    assert!(!report.to_string().contains("hunter2"));
    assert_eq!(report["integrationsToReapply"].as_array().unwrap().len(), 5);
    // History and presets were copied.
    assert!(r.exists(&Rig::at("History.db")));
    assert!(r.exists(&Rig::at("ImageEffects/Retro.sxie")));
}

/// Covers: [F-SET-19][FS-02-12]
#[test]
fn a_dpapi_secret_is_blanked_and_listed_without_a_decryptor() {
    let mut r = rig(false);
    let report = import(&mut r, &["settings"]).unwrap();
    let reenter = names(&report, "secretsToReenter");
    assert_eq!(reenter.len(), 1, "{reenter:?}");
    assert!(reenter[0].ends_with("OpenAIAPIKey"), "{reenter:?}");
    // Nothing of the blob is kept anywhere.
    assert_eq!(r.secret(AI_KEY), None);
    assert!(
        !r.read(&Rig::at("ApplicationConfig.json"))
            .unwrap()
            .contains("BLOB")
    );
}

/// Covers: [F-SET-19][FS-02-12]
#[test]
fn a_dpapi_secret_is_recovered_with_a_decryptor() {
    // The fake decryptor opens the blob in the seed.
    let mut r = rig(true);
    let report = import(&mut r, &["settings"]).unwrap();
    assert!(names(&report, "secretsToReenter").is_empty());
    assert_eq!(r.secret(AI_KEY).as_deref(), Some("plain-from-dpapi"));
    assert!(
        !r.read(&Rig::at("ApplicationConfig.json"))
            .unwrap()
            .contains("plain-from-dpapi")
    );
}

/// Covers: [F-SET-20][FS-02-13]
#[test]
fn a_windows_config_keeps_its_path_values_on_this_os() {
    let mut r = rig(false);
    import(&mut r, &["settings"]).unwrap();
    assert_eq!(
        r.app_member("CustomScreenshotsPath"),
        json!(r"C:\Users\me\Pictures")
    );
}

/// Covers: [F-SET-20]
#[test]
fn unchecked_items_and_missing_files_are_skipped_with_a_reason() {
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(
            Path::new(&format!("{SRC}/ApplicationConfig.json")),
            format!(r#"{{"ApplicationVersion":"{VERSION}"}}"#).as_bytes(),
            false,
        )
        .unwrap();
    });
    let report = import(&mut r, &["settings", "workflows", "history", "imageEffects"]).unwrap();
    assert_eq!(status_of(&report, "settings"), "done");
    // Not selected.
    assert_eq!(status_of(&report, "destinations"), "skipped");
    // Selected but absent from the source.
    for item in ["workflows", "history", "imageEffects"] {
        assert_eq!(status_of(&report, item), "skipped", "{item}");
    }
    assert!(!r.exists(&Rig::at("History.db")));
}

/// Covers: [F-SET-20]
#[test]
fn importing_only_the_custom_uploaders_leaves_the_destinations_alone() {
    let mut r = rig(false);
    r.load();
    import(&mut r, &["customUploaders"]).unwrap();
    let uploaders = serde_json::to_value(r.docs().uploaders.to_plain()).unwrap();
    // The destination settings are the defaults, the list is the imported one.
    assert_eq!(uploaders["ImgurDirectLink"], json!(true));
    assert_eq!(uploaders["CustomUploadersList"].as_array().unwrap().len(), 1);
    assert_eq!(r.secret("uploaders.MegaPassword"), None);
}

/// Covers: [F-SET-20]
#[test]
fn importing_twice_changes_nothing_the_second_time() {
    let mut r = rig(false);
    import(&mut r, &ALL).unwrap();
    // The user changed the history and a preset after the first import.
    r.put(&Rig::at("History.db"), "mine");
    r.put(&Rig::at("ImageEffects/Retro.sxie"), "edited");
    let second = import(&mut r, &ALL).unwrap();
    assert_eq!(status_of(&second, "history"), "skipped");
    assert_eq!(r.read(&Rig::at("History.db")).as_deref(), Some("mine"));
    assert_eq!(
        r.read(&Rig::at("ImageEffects/Retro.sxie")).as_deref(),
        Some("edited")
    );
    assert_eq!(r.app_member("ShowTray"), json!(false));
}

/// Covers: [F-SET-20][FS-02-01]
#[test]
fn a_corrupt_main_file_falls_back_to_the_backup_folder_of_the_source() {
    // The source has a broken main file and a good copy in its Backup folder.
    let mut r = Rig::with(Options::default(), |p| {
        let put = |path: &str, text: &str| {
            p.fs.write_atomic(Path::new(path), text.as_bytes(), false)
                .unwrap()
        };
        put(&format!("{SRC}/ApplicationConfig.json"), "{ broken");
        put(
            &format!("{SRC}/Backup/ApplicationConfig.json"),
            &format!(r#"{{"ApplicationVersion":"{VERSION}","ShowTray":false}}"#),
        );
    });
    let report = import(&mut r, &["settings"]).unwrap();
    assert_eq!(status_of(&report, "settings"), "done");
    assert_eq!(r.app_member("ShowTray"), json!(false));
}

/// Covers: [F-SET-20][FS-02-11]
#[test]
fn an_old_source_config_is_migrated_on_import() {
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(
            Path::new(&format!("{SRC}/ApplicationConfig.json")),
            br#"{"ApplicationVersion":"14.0.0","HotkeyRepeatLimit":50}"#,
            false,
        )
        .unwrap();
    });
    import(&mut r, &["settings"]).unwrap();
    assert_eq!(r.app_member("HotkeyRepeatLimit"), json!(200));
}

/// Covers: [F-SET-20][S-SET-01]
#[test]
fn sandbox_mode_imports_nothing_and_unknown_items_are_refused() {
    let mut r = Rig::with(
        Options {
            sandbox: true,
            ..Options::default()
        },
        seed_install,
    );
    let report = import(&mut r, &ALL).unwrap();
    // Every item is skipped in sandbox mode.
    for item in ALL {
        assert_eq!(status_of(&report, item), "skipped", "{item}");
    }
    assert_eq!(r.secret(PROXY_KEY), None);
    // Unknown items and an empty folder are refused whatever the mode.
    assert!(matches!(
        import(&mut r, &["everything"]),
        Err(CommandError::InvalidParams(_))
    ));
    let empty = r.ui(
        "settings.install.import",
        json!({"folder": " ", "items": ["settings"]}),
    );
    assert!(matches!(empty, Err(CommandError::InvalidParams(_))));
}

/// Covers: [F-SET-20]
#[test]
fn a_legacy_json_history_is_skipped_with_its_reason() {
    // Only a History.json exists in the source.
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(Path::new(&format!("{SRC}/History.json")), b"[]", false)
            .unwrap();
    });
    let report = import(&mut r, &["history"]).unwrap();
    assert_eq!(status_of(&report, "history"), "skipped");
    assert!(report["items"][4]["reason"].as_str().unwrap().contains("legacy"));
}
