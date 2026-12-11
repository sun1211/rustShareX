//! Ported from: `$TS packages/core/test/settings/secrets.test.ts`, describes "secret split" (5 cases) and "uploaders
//! config file name" (3 cases) → 8 tests, plus Rust-only edge cases.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{at, set, text_at};
use std::collections::BTreeMap;
use sx_config::generated::CLASSES;
use sx_config::platform::Platform;
use sx_config::uploaders::{
    UploadersFileRequest, join_secrets, list_secret_paths, resolve_uploaders_config_file, sanitize_file_name,
    split_secrets,
};
use sx_config::{decode_class, decode_text, default_value, encode_text};
use sx_sharex_json::Value;

/// Resolves a file name with a fixed set of existing files.
fn resolve(machine: bool, name: &str, platform: Platform, existing: &[&str]) -> (String, bool) {
    let exists = |file: &str| existing.contains(&file);
    let result = resolve_uploaders_config_file(&UploadersFileRequest {
        use_machine_specific: machine,
        machine_name: name,
        platform,
        exists: &exists,
    });
    (result.file_name, result.copy_from_shared)
}

/// Covers: [FS-02-12] [F-SET-19]
#[test]
fn covers_every_secret_field_of_the_reference_rooted_at_the_three_files() {
    // Ported: $TS secrets.test.ts "covers every secret field of the reference (rooted at the three files)"
    // Original: docs/review/sharex-settings-reference.md Secret (rebuild) column
    let all: usize = CLASSES
        .iter()
        .map(|class| class.fields.iter().filter(|field| field.secret).count())
        .sum();
    assert_eq!(all, 60);
    let reachable: usize = ["ApplicationConfig", "HotkeysConfig", "UploadersConfig"]
        .iter()
        .map(|root| list_secret_paths(root).unwrap().len())
        .sum();
    assert!(reachable > 40, "{reachable}");
}

/// Covers: [FS-02-12] [F-SET-19]
#[test]
fn moves_ai_keys_out_of_the_task_settings_and_back() {
    // Ported: $TS secrets.test.ts "moves AI keys out of the task settings and back"
    let mut ai = default_value("AIOptions").unwrap();
    set(&mut ai, "OpenAIAPIKey", Value::from("sk-test-123"));
    set(&mut ai, "GeminiAPIKey", Value::from("g-1"));
    set(&mut ai, "OpenRouterAPIKey", Value::from(""));
    let split = split_secrets("AIOptions", &ai, "task.default.ai").unwrap();
    assert_eq!(text_at(&split.public, "OpenAIAPIKey"), "");
    // Only the non-empty secrets are stored
    let keys: Vec<&str> = split.secrets.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["task.default.ai.GeminiAPIKey", "task.default.ai.OpenAIAPIKey"]
    );
    let joined = join_secrets("AIOptions", &split.public, "task.default.ai", &split.secrets).unwrap();
    assert_eq!(joined, ai);
}

/// Covers: [FS-02-12]
#[test]
fn never_writes_secrets_into_the_encoded_json() {
    // Ported: $TS secrets.test.ts "never writes secrets into the encoded JSON"
    let mut app = default_value("ApplicationConfig").unwrap();
    set(
        &mut app,
        "DefaultTaskSettings.ToolsSettings.AIOptions.OpenAIAPIKey",
        Value::from("sk-secret-value"),
    );
    let split = split_secrets("ApplicationConfig", &app, "app").unwrap();
    assert!(!encode_text(&split.public).unwrap().contains("sk-secret-value"));
    assert!(!split.secrets.is_empty());
    assert_eq!(
        join_secrets("ApplicationConfig", &split.public, "app", &split.secrets).unwrap(),
        app
    );
}

/// Covers: [F-SET-03] [F-SET-19]
#[test]
fn handles_secrets_inside_lists_and_secret_objects_in_uploaders_config() {
    // Ported: $TS secrets.test.ts "handles secrets inside lists and secret objects in UploadersConfig"
    let mut edited = default_value("UploadersConfig").unwrap();
    let mut oauth = default_value("OAuth2Info").unwrap();
    set(&mut oauth, "Client_Secret", Value::from("client-secret-1"));
    // The token has no default (null), so the test builds it
    set(&mut oauth, "Token", default_value("OAuth2Token").unwrap());
    set(&mut oauth, "Token.access_token", Value::from("tok-abc"));
    set(&mut edited, "ImgurOAuth2Info", oauth);
    let mut account = default_value("FTPAccount").unwrap();
    set(&mut account, "Username", Value::from("bob"));
    set(&mut account, "Password", Value::from("pw-1"));
    set(&mut edited, "FTPAccountList", Value::Array(vec![account]));
    let split = split_secrets("UploadersConfig", &edited, "uploaders").unwrap();
    let text = encode_text(&split.public).unwrap();
    // None of the secrets may appear in the written text
    for needle in ["client-secret-1", "tok-abc", "pw-1"] {
        assert!(!text.contains(needle), "{needle}");
    }
    assert!(split.secrets.keys().any(|key| key.contains("FTPAccountList[0]")));
    // The user name is not secret and stays public
    let public_account = &split
        .public
        .as_object()
        .unwrap()
        .get("FTPAccountList")
        .unwrap()
        .as_array()
        .unwrap()[0];
    assert_eq!(text_at(public_account, "Username"), "bob");
    assert_eq!(text_at(public_account, "Password"), "");
    // Joining restores the original, including the secret token object
    let joined = join_secrets("UploadersConfig", &split.public, "uploaders", &split.secrets).unwrap();
    assert_eq!(joined, edited);
    assert_eq!(text_at(&joined, "ImgurOAuth2Info.Token.access_token"), "tok-abc");
}

/// Covers: [FS-02-12]
#[test]
fn leaves_the_public_value_alone_when_there_is_nothing_secret() {
    // Ported: $TS secrets.test.ts "leaves the public value alone when there is nothing secret"
    let app = default_value("ApplicationConfig").unwrap();
    let split = split_secrets("ApplicationConfig", &app, "app").unwrap();
    assert!(split.secrets.is_empty());
    assert_eq!(split.public, app);
}

/// Covers: [F-SET-03]
#[test]
fn uses_the_shared_file_unless_machine_specific_is_on() {
    // Ported: $TS secrets.test.ts "uses the shared file unless machine-specific is on"
    // Original: SettingManager.GetUploadersConfigFileName
    assert_eq!(
        resolve(false, "PC", Platform::Windows, &[]),
        ("UploadersConfig.json".to_owned(), false)
    );
}

/// Covers: [F-SET-03] [FS-02-05]
#[test]
fn lower_cases_and_sanitizes_the_machine_name_and_copies_the_shared_file_once() {
    // Ported: $TS secrets.test.ts "lower-cases and sanitizes the machine name and copies the shared file once"
    let first = resolve(true, "My:PC/1", Platform::Windows, &["UploadersConfig.json"]);
    assert_eq!(first, ("UploadersConfig-mypc1.json".to_owned(), true));
    // The machine file already exists: no second copy
    assert!(
        !resolve(
            true,
            "pc",
            Platform::Linux,
            &["UploadersConfig-pc.json", "UploadersConfig.json"]
        )
        .1
    );
    // No shared file to copy from: no copy either
    assert!(!resolve(true, "pc", Platform::Linux, &[]).1);
}

/// Covers: [F-SET-03]
#[test]
fn falls_back_to_the_shared_file_for_an_unusable_machine_name() {
    // Ported: $TS secrets.test.ts "falls back to the shared file for an unusable machine name"
    assert_eq!(
        resolve(true, "***", Platform::Windows, &[]).0,
        "UploadersConfig.json"
    );
}

// Edge cases required by convention §17.2.

/// Covers: [F-SET-19] [FS-02-12]
#[test]
fn every_settings_fixture_splits_without_leaking_and_joins_back_losslessly() {
    // (file prefix, class, scope) for the two fixture kinds
    for (prefix, class, scope) in [
        ("uploaders-", "UploadersConfig", "uploaders"),
        ("application-", "ApplicationConfig", "app"),
    ] {
        let files = common::fixture_files("settings", ".json", prefix);
        assert!(!files.is_empty(), "no {prefix} fixture");
        // Every fixture of the kind, so a new file is tested without editing this test
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            let decoded = decode_text(class, &text).unwrap();
            assert!(decoded.issues.is_empty(), "{path:?}: {:?}", decoded.issues);
            let split = split_secrets(class, &decoded.value, scope).unwrap();
            // No PLACEHOLDER secret may survive in the public text
            assert!(
                !encode_text(&split.public).unwrap().contains("PLACEHOLDER_"),
                "{path:?}"
            );
            assert!(!split.secrets.is_empty(), "{path:?}");
            assert_eq!(
                join_secrets(class, &split.public, scope, &split.secrets).unwrap(),
                decoded.value,
                "{path:?}"
            );
        }
    }
}

/// Covers: [F-SET-19]
#[test]
fn a_missing_secret_leaves_the_empty_public_value_and_empty_dict_and_object_secrets_are_not_stored() {
    // Joining without any stored secret keeps the public (empty) values
    let mut oauth = default_value("OAuth2Info").unwrap();
    set(&mut oauth, "Client_Secret", Value::from("abc"));
    let split = split_secrets("OAuth2Info", &oauth, "o").unwrap();
    let nothing = BTreeMap::new();
    let joined = join_secrets("OAuth2Info", &split.public, "o", &nothing).unwrap();
    assert_eq!(text_at(&joined, "Client_Secret"), "");
    // A default (empty) secret object and an empty string are not stored
    let plain = split_secrets("OAuth2Info", &default_value("OAuth2Info").unwrap(), "o").unwrap();
    assert!(plain.secrets.is_empty());
    // A secret dictionary is stored as JSON text and leaves {} in the public copy
    let mut sxcu = default_value("CustomUploaderItem").unwrap();
    let mut headers = sx_sharex_json::Object::new();
    headers.insert("Authorization", Value::from("Bearer secret-x"));
    set(&mut sxcu, "Headers", Value::Object(headers));
    let split = split_secrets("CustomUploaderItem", &sxcu, "s").unwrap();
    assert!(!encode_text(&split.public).unwrap().contains("secret-x"));
    assert!(split.secrets.contains_key("s.Headers"));
    assert_eq!(
        join_secrets("CustomUploaderItem", &split.public, "s", &split.secrets).unwrap(),
        sxcu
    );
}

/// The `(name, value)` entries of a dictionary member of the first custom uploader, by name.
fn custom_entries(config: &Value, group: &str) -> BTreeMap<String, String> {
    let item = &at(config, "CustomUploadersList").as_array().unwrap()[0];
    // Text values only: the test dictionaries hold nothing else
    at(item, group)
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.to_owned(), value.as_str().unwrap().to_owned()))
        .collect()
}

/// Covers: [FS-09-08] [F-SET-19]
#[test]
fn custom_uploader_dictionaries_keep_ordinary_entries_in_the_json_and_move_only_credential_names() {
    // Ported: $TS custom-uploader/secrets.ts `isSecretName` = /authorization|token|key|secret|password/i, non-empty only
    // Flow: docs/flow/09-custom-uploader.md "Secrets in .sxcu": all other values stay in the JSON
    let mut item = default_value("CustomUploaderItem").unwrap();
    let mut headers = sx_sharex_json::Object::new();
    headers.insert("Authorization", Value::from("Bearer a"));
    headers.insert("X-Client", Value::from("c"));
    // A credential name with an empty value is not secret (nothing to protect)
    headers.insert("X-Api-Key", Value::from(""));
    set(&mut item, "Headers", Value::Object(headers));
    let mut parameters = sx_sharex_json::Object::new();
    parameters.insert("my_token", Value::from("t"));
    parameters.insert("album", Value::from("e2e"));
    set(&mut item, "Parameters", Value::Object(parameters));
    let mut config = default_value("UploadersConfig").unwrap();
    set(&mut config, "CustomUploadersList", Value::Array(vec![item]));

    let split = split_secrets("UploadersConfig", &config, "uploaders").unwrap();

    // The public JSON keeps the ordinary and the empty entries, and holds neither credential value
    let text = encode_text(&split.public).unwrap();
    assert!(!text.contains("Bearer a"), "{text}");
    assert!(!text.contains("\"t\""), "{text}");
    assert_eq!(
        custom_entries(&split.public, "Headers"),
        BTreeMap::from([
            ("X-Api-Key".to_owned(), String::new()),
            ("X-Client".to_owned(), "c".to_owned()),
        ])
    );
    assert_eq!(
        custom_entries(&split.public, "Parameters"),
        BTreeMap::from([("album".to_owned(), "e2e".to_owned())])
    );
    // Only the credential entries are stored, one JSON text per dictionary
    assert_eq!(
        split.secrets.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "uploaders.CustomUploadersList[0].Headers",
            "uploaders.CustomUploadersList[0].Parameters",
        ]
    );
    // The stored header text holds the credential and nothing ordinary
    let stored_headers = &split.secrets["uploaders.CustomUploadersList[0].Headers"];
    assert!(
        stored_headers.contains("Authorization") && stored_headers.contains("Bearer a"),
        "{stored_headers}"
    );
    assert!(!stored_headers.contains("X-Client"), "{stored_headers}");

    // Joining restores all five entries with their values
    let joined = join_secrets("UploadersConfig", &split.public, "uploaders", &split.secrets).unwrap();
    assert_eq!(
        custom_entries(&joined, "Headers"),
        BTreeMap::from([
            ("Authorization".to_owned(), "Bearer a".to_owned()),
            ("X-Api-Key".to_owned(), String::new()),
            ("X-Client".to_owned(), "c".to_owned()),
        ])
    );
    assert_eq!(
        custom_entries(&joined, "Parameters"),
        BTreeMap::from([
            ("album".to_owned(), "e2e".to_owned()),
            ("my_token".to_owned(), "t".to_owned()),
        ])
    );
}

/// Covers: [F-SET-19]
#[test]
fn an_unknown_class_is_an_error_and_a_split_value_still_decodes_cleanly() {
    assert!(split_secrets("Nope", &Value::Null, "x").is_err());
    assert!(list_secret_paths("Nope").is_err());
    // The public copy is a valid UploadersConfig
    let split = split_secrets("UploadersConfig", &default_value("UploadersConfig").unwrap(), "u").unwrap();
    let decoded = decode_class("UploadersConfig", &split.public).unwrap();
    assert!(decoded.issues.is_empty(), "{:?}", decoded.issues);
    assert!(at(&decoded.value, "FTPAccountList").as_array().is_some());
}

/// Covers: [F-SET-03] [FS-02-05]
#[test]
fn sanitizing_follows_each_platform_and_never_returns_an_empty_name() {
    // Windows: invalid characters are dropped, reserved device names are prefixed, trailing dots go
    assert_eq!(sanitize_file_name("a<b>:c", Platform::Windows, "", 255), "abc");
    assert_eq!(sanitize_file_name("CON", Platform::Windows, "_", 255), "_CON");
    assert_eq!(sanitize_file_name("name. .", Platform::Windows, "", 255), "name");
    // macOS and Linux only forbid the separator (and ":" on macOS)
    assert_eq!(sanitize_file_name("a:b/c", Platform::Macos, "", 255), "abc");
    assert_eq!(sanitize_file_name("a:b/c", Platform::Linux, "", 255), "a:bc");
    // Length limit and the never-empty rule (an empty result becomes the replacement)
    assert_eq!(sanitize_file_name("abcdef", Platform::Linux, "", 3), "abc");
    assert_eq!(sanitize_file_name("///", Platform::Linux, "_", 255), "___");
    assert_eq!(sanitize_file_name("...", Platform::Windows, "_", 255), "_");
}
