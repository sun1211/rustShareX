//! Helpers shared by the R2-03 and R2-04 test files.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use sx_sharex_json::{Object, Value, read_json};

/// Reads JSON text that the test wrote.
pub fn json(text: &str) -> Value {
    read_json(text).unwrap()
}

/// The value of a member path (`A.B.C`) of an object tree.
pub fn at<'a>(value: &'a Value, path: &str) -> &'a Value {
    let mut current = value;
    // Walk one member per path segment
    for key in path.split('.') {
        current = current.as_object().unwrap().get(key).unwrap();
    }
    current
}

/// Sets a member path of an object tree.
pub fn set(value: &mut Value, path: &str, new: Value) {
    // A top-level key has no parent path
    let (parent, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut current = value;
    // Descend to the parent object
    for key in parent.split('.').filter(|key| !key.is_empty()) {
        current = current.as_object_mut().unwrap().get_mut(key).unwrap();
    }
    current.as_object_mut().unwrap().insert(last, new);
}

/// An object value from `(key, value)` pairs.
pub fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut object = Object::new();
    // Keep the insertion order of the pairs
    for (key, value) in pairs {
        object.insert(key, value);
    }
    Value::Object(object)
}

/// The text of a member path.
pub fn text_at<'a>(value: &'a Value, path: &str) -> &'a str {
    at(value, path).as_str().unwrap()
}

/// The files of a `fixtures/<set>` folder with the given extension and file-name prefix, sorted by name.
pub fn fixture_files(set: &str, extension: &str, prefix: &str) -> Vec<PathBuf> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(set);
    // Collect the matching files of the folder
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with(prefix) && name.ends_with(extension)
        })
        .collect();
    files.sort();
    files
}
