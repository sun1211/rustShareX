//! Replays the `$TS` settings corpora (`fixtures/oracle/settings/*.json`, generator `oracle-export-settings.test.ts`):
//! the lenient codec over damaged text, the migrations and the version rules.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use serde_json::{Value as J, json};
use sha2::{Digest, Sha256};
use sx_config::migrations::{MigrationContext, migrate_application_config, migrate_hotkeys_config};
use sx_config::versions::{compare_versions, is_upgrade, is_upgrade_from};
use sx_config::{Reason, decode_text, default_value, encode_text};

const CODEC: &str = include_str!("../../../fixtures/oracle/settings/codec.json");
const MIGRATIONS: &str = include_str!("../../../fixtures/oracle/settings/migrations.json");

/// The `$TS` reason name of a reader issue.
fn reason(r: Reason) -> &'static str {
    // One name per variant
    match r {
        Reason::WrongType => "wrong-type",
        Reason::UnknownEnum => "unknown-enum",
        Reason::NotAnObject => "not-an-object",
    }
}

/// The first path where two trees differ, with both values (cut short).
fn tree_diff(got: &J, want: &J, path: &str) -> Option<String> {
    // Compare by shape
    match (got, want) {
        (J::Object(a), J::Object(b)) => {
            // Keys of either side
            for key in a.keys().chain(b.keys()) {
                let here = format!("{path}.{key}");
                // A key on one side only is a difference
                match (a.get(key), b.get(key)) {
                    (Some(x), Some(y)) => {
                        // Recurse into the pair
                        if let Some(d) = tree_diff(x, y, &here) {
                            return Some(d);
                        }
                    }
                    // A key on one side only is a difference
                    (x, y) => {
                        // The report names the key and what each side has
                        return Some(format!("{here}: rust {x:.80?} / ts {y:.80?}"));
                    }
                }
            }
            None
        }
        (J::Array(a), J::Array(b)) if a.len() == b.len() => {
            // Items in order
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| tree_diff(x, y, &format!("{path}[{i}]")))
        }
        _ => (got != want).then(|| {
            format!(
                "{path}: rust {:.100} / ts {:.100}",
                got.to_string(),
                want.to_string()
            )
        }),
    }
}

/// The input value at a dotted issue path (`A.B[2].C`).
fn input_at(input: &J, path: &str) -> J {
    let mut current = input.clone();
    // One step per dot-separated segment, each possibly followed by indexes
    for segment in path.split('.') {
        let (key, rest) = segment.split_once('[').map_or((segment, ""), |(k, r)| (k, r));
        current = current.get(key).cloned().unwrap_or(J::Null);
        // Each `[n]` selects a list item
        for index in rest.split(['[', ']']).filter(|i| !i.is_empty()) {
            current = current
                .get(index.parse::<usize>().unwrap())
                .cloned()
                .unwrap_or(J::Null);
        }
    }
    current
}

/// The issues only one side reports, with the damaged input value.
fn issue_diff(got: &[J], want: &J, input: &J) -> Option<String> {
    let want: Vec<J> = want.as_array().unwrap().clone();
    let describe = |list: &[J], other: &[J]| -> Vec<String> {
        list.iter()
            .filter(|x| !other.contains(x))
            .take(3)
            .map(|x| {
                format!(
                    "{x} (input {:.60})",
                    input_at(input, x[0].as_str().unwrap()).to_string()
                )
            })
            .collect()
    };
    let (only_rust, only_ts) = (describe(got, &want), describe(&want, got));
    // Same issues in another order still count as a difference
    if only_rust.is_empty() && only_ts.is_empty() {
        return (got != want.as_slice()).then(|| "same issues, different order".to_owned());
    }
    Some(format!("only rust {only_rust:?}; only ts {only_ts:?}"))
}

/// Replaces the documented default deviations in a Rust tree with the `$TS` defaults: the shadow defaults follow the
/// original (blur 4, opacity 1, offset 3/3; `xtask/src/gen_config.rs`) and the image effect presets start with the
/// original's default preset instead of an empty list.
fn apply_known_defaults(tree: &mut J, preset: &J) {
    // Walk objects and lists
    match tree {
        J::Object(map) => {
            // Each documented key is swapped only when it still holds the Rust default
            for (key, rust, ts) in [
                ("ShadowBlurRadius", json!(4.0), json!(2.0)),
                ("ShadowOpacity", json!(1.0), json!(0.6)),
                ("ShadowOffsetX", json!(3.0), json!(1.0)),
                ("ShadowOffsetY", json!(3.0), json!(1.0)),
                ("ImageEffectPresets", preset.clone(), json!([])),
            ] {
                // Only a value equal to the Rust default is a default
                if map.get(key) == Some(&rust) {
                    map.insert(key.to_owned(), ts);
                }
            }
            // Nested values
            for value in map.values_mut() {
                apply_known_defaults(value, preset);
            }
        }
        J::Array(items) => {
            // List items
            for item in items {
                apply_known_defaults(item, preset);
            }
        }
        J::Null | J::Bool(_) | J::Number(_) | J::String(_) => {}
    }
}

/// Covers: [F-SET-001]
#[test]
fn damaged_text_reads_and_writes_like_ts() {
    let doc: J = serde_json::from_str(CODEC).unwrap();
    let mut bad = Vec::new();
    let preset: J =
        serde_json::from_str(&encode_text(&default_value("TaskSettingsImage").unwrap()).unwrap()).unwrap();
    let preset = preset["ImageEffectPresets"].clone();
    // Every class with every damaged input
    for (i, row) in doc["rows"].as_array().unwrap().iter().enumerate() {
        let (cls, text) = (row["cls"].as_str().unwrap(), row["text"].as_str().unwrap());
        let got = decode_text(cls, text);
        // The reader refuses text `$TS` refuses
        if row.get("throws").is_some() {
            assert!(got.is_err(), "row {i} {cls}: {text:?} should fail");
            continue;
        }
        let decoded = got.unwrap_or_else(|e| panic!("row {i} {cls}: {e} for {text:?}"));
        let issues: Vec<J> = decoded
            .issues
            .iter()
            .map(|x| json!([x.path, reason(x.reason)]))
            .collect();
        let written = encode_text(&decoded.value).unwrap();
        let mut tree: J = serde_json::from_str(&written).unwrap();
        // Only the application settings have keys that `$TS` does not know
        if cls == "ApplicationConfig" {
            tree.as_object_mut()
                .unwrap()
                .retain(|key, _| !STUDIO_KEYS.contains(&key.as_str()));
        }
        apply_known_defaults(&mut tree, &preset);
        let want: J = serde_json::from_str(row["output"].as_str().unwrap()).unwrap();
        // Collect the first divergences with enough context to fix them
        let why = issue_diff(
            &issues,
            &row["issues"],
            &serde_json::from_str(text).unwrap_or(J::Null),
        )
        .or_else(|| tree_diff(&tree, &want, ""));
        // A difference is kept for the report
        if let Some(why) = why {
            bad.push(format!("row {i} {cls}: {why}"));
        }
    }
    assert!(
        bad.is_empty(),
        "{} divergent rows, first: {:#?}",
        bad.len(),
        bad.iter().take(12).collect::<Vec<_>>()
    );
}

/// The migration context of a row.
fn context(row: &J) -> MigrationContext {
    MigrationContext {
        current_version: row["ctx"]["currentVersion"].as_str().unwrap().to_owned(),
        disable_upload: row["ctx"]["disableUpload"].as_bool().unwrap(),
        is_64_bit: row["ctx"]["is64Bit"].as_bool().unwrap(),
    }
}

/// The encoded default of a class as editable JSON, with the documented Rust default deviations replaced by the `$TS`
/// defaults so the migrated files are comparable.
fn base(cls: &str) -> J {
    // The encoded default of any class
    let raw = |name: &str| -> J {
        serde_json::from_str(&encode_text(&default_value(name).unwrap()).unwrap()).unwrap()
    };
    // The Rust default preset list is what `apply_known_defaults` swaps out
    let preset = raw("TaskSettingsImage")["ImageEffectPresets"].clone();
    let mut tree = raw(cls);
    // Documented deviations become the `$TS` defaults
    apply_known_defaults(&mut tree, &preset);
    tree
}

/// A task-settings object built from a corpus spec.
fn task_of(spec: &J) -> J {
    let mut task = base("TaskSettings");
    task["AfterCaptureJob"] = spec["job"].clone();
    // A workflow may have no capture settings of its own
    task["CaptureSettings"] = match spec.get("capture") {
        None => J::Null,
        Some(c) => {
            let mut cap = base("TaskSettingsCapture");
            cap["FFmpegOptions"]["VideoSource"] = c["video"].clone();
            cap["FFmpegOptions"]["AudioSource"] = c["audio"].clone();
            cap["FFmpegOptions"]["CLIPath"] = c["cli"].clone();
            cap["FFmpegOptions"]["OverrideCLIPath"] = c["override"].clone();
            cap["ScrollingCaptureOptions"]["StartDelay"] = json!(5000);
            cap
        }
    };
    task
}

/// The migrated fields the corpus records.
fn view(task: &J) -> J {
    let cap = &task["CaptureSettings"];
    let ff = &cap["FFmpegOptions"];
    json!([
        task["AfterCaptureJob"],
        if cap.is_null() {
            J::Null
        } else {
            json!([ff["VideoSource"], ff["AudioSource"], ff["OverrideCLIPath"]])
        },
        if cap.is_null() {
            J::Null
        } else {
            cap["ScrollingCaptureOptions"]["StartDelay"].clone()
        },
    ])
}

/// The keys of the Studio (deviation X19), which `$TS` does not have. Every other difference still fails.
const STUDIO_KEYS: [&str; 7] = [
    "StudioHideHud",
    "StudioHudPosition",
    "StudioWebcamPreview",
    "StudioWebcamPreviewShape",
    "StudioWebcamPreviewDocked",
    "StudioWebcamPreviewPosition",
    "StudioAutoZoom",
];

/// A written file without the lines of [`STUDIO_KEYS`]; the two places are written only once the user moved a window.
fn without_studio(text: &str) -> String {
    // One line per key
    let is_studio = |line: &str| {
        STUDIO_KEYS
            .iter()
            .any(|key| line.trim_start().starts_with(&format!("\"{key}\":")))
    };
    let (studio, others): (Vec<&str>, Vec<&str>) =
        text.split_inclusive('\n').partition(|line| is_studio(line));
    assert_eq!(studio.len(), STUDIO_KEYS.len() - 2, "{studio:?}");
    others.concat()
}

/// The hex SHA-256 of a text.
fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Covers: [F-SET-002]
#[test]
fn application_migrations_match_ts() {
    let doc: J = serde_json::from_str(MIGRATIONS).unwrap();
    // Every version, task shape and context
    for (i, row) in doc["app"].as_array().unwrap().iter().enumerate() {
        let mut config = base("ApplicationConfig");
        let input = &row["input"];
        // The corpus input replaces the version, workflow, update and repeat-limit keys
        config["ApplicationVersion"] = input["version"].clone();
        config["DefaultTaskSettings"] = task_of(&input["task"]);
        config["CheckPreReleaseUpdates"] = input["preRelease"].clone();
        config["UpdateChannel"] = input["channel"].clone();
        config["HotkeyRepeatLimit"] = input["limit"].clone();
        // Read, migrate and write like the app does
        let mut decoded = decode_text("ApplicationConfig", &config.to_string())
            .unwrap()
            .value;
        migrate_application_config(&mut decoded, &context(row));
        let written = encode_text(&decoded).unwrap();
        let written = without_studio(&written);
        // The recorded view of the migrated text
        let tree: J = serde_json::from_str(&written).unwrap();
        let got = json!([
            view(&tree["DefaultTaskSettings"]),
            tree["UpdateChannel"],
            tree["HotkeyRepeatLimit"]
        ]);
        assert_eq!(got, row["view"], "row {i} {input}");
        assert_eq!(
            sha(&written),
            row["sha"],
            "row {i} {input} (full text differs outside the viewed fields)"
        );
    }
}

/// Covers: [F-SET-002]
#[test]
fn hotkey_migrations_match_ts() {
    let doc: J = serde_json::from_str(MIGRATIONS).unwrap();
    // Every version against three workflows
    for (i, row) in doc["hot"].as_array().unwrap().iter().enumerate() {
        let mut config = base("HotkeysConfig");
        let input = &row["input"];
        // The version and one workflow per recorded task spec
        config["ApplicationVersion"] = input["version"].clone();
        config["Hotkeys"] = J::Array(
            input["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|spec| {
                    let mut item = base("HotkeySettings");
                    item["TaskSettings"] = task_of(spec);
                    item
                })
                .collect(),
        );
        // Read, migrate and write like the app does
        let mut decoded = decode_text("HotkeysConfig", &config.to_string()).unwrap().value;
        migrate_hotkeys_config(&mut decoded, &context(row));
        let written = encode_text(&decoded).unwrap();
        // The recorded view of every workflow
        let tree: J = serde_json::from_str(&written).unwrap();
        let got: Vec<J> = tree["Hotkeys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| view(&h["TaskSettings"]))
            .collect();
        assert_eq!(json!(got), row["view"], "row {i} {input}");
        assert_eq!(
            sha(&written),
            row["sha"],
            "row {i} {input} (full text differs outside the viewed fields)"
        );
    }
}

/// Covers: [F-SET-002]
#[test]
fn version_rules_match_ts() {
    let doc: J = serde_json::from_str(MIGRATIONS).unwrap();
    // Every pair of versions
    for row in doc["pairs"].as_array().unwrap() {
        let (a, b) = (row["a"].as_str().unwrap(), row["b"].as_str().unwrap());
        // An empty version is a first run (no stored version)
        let stored = if a.is_empty() { None } else { Some(a) };
        assert_eq!(
            json!(compare_versions(a, b)),
            row["compare"],
            "compare {a:?} {b:?}"
        );
        assert_eq!(
            json!(is_upgrade(stored, b)),
            row["upgrade"],
            "upgrade {a:?} {b:?}"
        );
        assert_eq!(
            json!(is_upgrade_from(stored, "21.0.0", b)),
            row["from"],
            "from {a:?} {b:?}"
        );
    }
}
