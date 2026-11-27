//! The page model's rules, on their own.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use sx_settings_model::{document_path, read_path};
use sx_sharex_json::Value;

/// Covers: [S-SET-01] a model path reads the PascalCase document key
#[test]
fn model_paths_read_pascal_case_keys() {
    let doc: Value = sx_sharex_json::to_value(&serde_json::json!({"General": {"UserName": "a"}})).unwrap();
    assert_eq!(document_path("general.username"), "General.UserName");
    assert_eq!(
        read_path(&doc, "general.username"),
        Some(&Value::String("a".into()))
    );
    assert_eq!(read_path(&doc, "general.missing"), None);
}
