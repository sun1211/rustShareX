//! Round-trips every JSON fixture under `fixtures/` (convention §14): read → write → read is equal and unknown
//! keys survive. Real file I/O, in an integration test as the convention allows.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use sx_sharex_json::{Value, WriteOptions, read_json, write_json};

/// Collects the files under `dir` with one of the given extensions, sorted for a stable order.
fn collect(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
    // A missing directory (the git-ignored sxcu corpus was not fetched) simply has no fixtures
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    // Visit every readable directory entry
    for entry in entries.flatten() {
        let path = entry.path();
        // Recurse into folders, keep matching files
        if path.is_dir() {
            collect(&path, extensions, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| extensions.contains(&e))
        {
            out.push(path);
        }
    }
    out.sort();
}

#[test]
fn every_json_and_sxcu_fixture_round_trips() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut files = Vec::new();
    collect(&root, &["json", "sxcu"], &mut files);
    // The oracle and display-layout JSON files are tracked, so at least those are present
    assert!(!files.is_empty(), "no fixtures found under {}", root.display());
    let mut byte_equal = 0usize;
    // Round-trip each fixture file
    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        let first = read_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let written = write_json(&first, WriteOptions::default()).unwrap();
        let second = read_json(&written).unwrap();
        // Lossless: the rewritten text reads back to the same tree (keys, order, nulls, literals)
        assert_eq!(first, second, "{}", path.display());
        // The writer's output is a fixed point
        assert_eq!(write_json(&second, WriteOptions::default()).unwrap(), written);
        // Count files whose original formatting was already canonical (informational)
        if text.trim_end() == written {
            byte_equal += 1;
        }
    }
    assert!(byte_equal <= files.len());
}

#[test]
fn an_sxcu_file_keeps_unknown_keys_after_a_rewrite() {
    // Unknown keys and their order must survive a read → write → read
    let source = r#"{ "Version": "13.2.1", "FutureKey": {"a": [1, 2.50]}, "Name": "x" }"#;
    let value = read_json(source).unwrap();
    let again = read_json(&write_json(&value, WriteOptions::default()).unwrap()).unwrap();
    let keys: Vec<&str> = again.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["Version", "FutureKey", "Name"]);
    assert!(matches!(
        again.as_object().unwrap().get("FutureKey"),
        Some(Value::Object(_))
    ));
}
