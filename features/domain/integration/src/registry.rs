//! Windows shell integration through the per-user registry (Original: `IntegrationHelpers`).
//!
//! Ported from: `$TS packages/core/src/features/integration/windows-registry.ts`. The `reg.exe` argument lists are
//! built here and run without a shell; every key lives under HKCU so no elevation is needed.

use std::collections::BTreeMap;

/// One registry value; `name: None` is the key's default value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegValue {
    /// The value name, or the default value.
    pub name: Option<String>,
    /// The text.
    pub value: String,
}

/// A key and its values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegKey {
    /// The full key path.
    pub path: String,
    /// The values to write.
    pub values: Vec<RegValue>,
}

/// `reg add` for one value; `/f` overwrites silently.
pub fn reg_add_args(key: &str, value: &RegValue) -> Vec<String> {
    let mut args = vec!["add".to_owned(), key.to_owned()];
    // The default value is `/ve`, a named one `/v <name>`.
    match &value.name {
        None => args.push("/ve".to_owned()),
        Some(name) => {
            args.push("/v".to_owned());
            args.push(name.clone());
        }
    }
    args.extend(["/t", "REG_SZ", "/d"].map(str::to_owned));
    args.push(value.value.clone());
    args.push("/f".to_owned());
    args
}

/// `reg delete` of a key and everything below it.
pub fn reg_delete_args(key: &str) -> Vec<String> {
    vec!["delete".to_owned(), key.to_owned(), "/f".to_owned()]
}

/// `reg query`: exit code 0 when the key exists.
pub fn reg_query_args(key: &str) -> Vec<String> {
    vec!["query".to_owned(), key.to_owned()]
}

/// A path in double quotes (the open command needs it for paths with spaces).
fn quote(path: &str) -> String {
    format!("\"{path}\"")
}

/// A default-value entry.
fn default_value(value: impl Into<String>) -> RegValue {
    RegValue {
        name: None,
        value: value.into(),
    }
}

/// A key with a default value and an icon.
fn verb_key(path: &str, label: &str, exe: &str) -> RegKey {
    RegKey {
        path: path.to_owned(),
        values: vec![
            default_value(label),
            RegValue {
                name: Some("Icon".to_owned()),
                value: exe.to_owned(),
            },
        ],
    }
}

/// A key with only a default value.
fn plain_key(path: &str, value: impl Into<String>) -> RegKey {
    RegKey {
        path: path.to_owned(),
        values: vec![default_value(value)],
    }
}

/// The keys of each Windows integration for an executable (`%1` is the clicked file), by integration id.
pub fn windows_keys(
    exe: &str,
    chrome_manifest: &str,
    firefox_manifest: &str,
) -> BTreeMap<&'static str, Vec<RegKey>> {
    let q = quote(exe);
    let mut keys = BTreeMap::new();
    // Upload verb for files and folders.
    keys.insert(
        "shellUpload",
        vec![
            verb_key(
                "HKCU\\Software\\Classes\\*\\shell\\ShareX",
                "Upload with ShareX",
                exe,
            ),
            plain_key(
                "HKCU\\Software\\Classes\\*\\shell\\ShareX\\command",
                format!("{q} \"%1\""),
            ),
            verb_key(
                "HKCU\\Software\\Classes\\Directory\\shell\\ShareX",
                "Upload with ShareX",
                exe,
            ),
            plain_key(
                "HKCU\\Software\\Classes\\Directory\\shell\\ShareX\\command",
                format!("{q} \"%1\""),
            ),
        ],
    );
    // Edit verb for images.
    keys.insert(
        "shellEdit",
        vec![
            verb_key(
                "HKCU\\Software\\Classes\\SystemFileAssociations\\image\\shell\\ShareXImageEditor",
                "Edit with ShareX",
                exe,
            ),
            plain_key(
                "HKCU\\Software\\Classes\\SystemFileAssociations\\image\\shell\\ShareXImageEditor\\command",
                format!("{q} -ImageEditor \"%1\""),
            ),
        ],
    );
    // The two file types.
    for (id, ext, label, flag) in [
        (
            "fileTypeSxcu",
            "sxcu",
            "ShareX custom uploader",
            "-CustomUploader",
        ),
        ("fileTypeSxie", "sxie", "ShareX image effect", "-ImageEffect"),
    ] {
        keys.insert(
            id,
            vec![
                plain_key(
                    &format!("HKCU\\Software\\Classes\\.{ext}"),
                    format!("ShareX.{ext}"),
                ),
                plain_key(&format!("HKCU\\Software\\Classes\\ShareX.{ext}"), label),
                plain_key(
                    &format!("HKCU\\Software\\Classes\\ShareX.{ext}\\DefaultIcon"),
                    exe,
                ),
                plain_key(
                    &format!("HKCU\\Software\\Classes\\ShareX.{ext}\\shell\\open\\command"),
                    format!("{q} {flag} \"%1\""),
                ),
            ],
        );
    }
    // Native messaging keys point to the manifest files.
    keys.insert(
        "chrome",
        vec![plain_key(
            "HKCU\\SOFTWARE\\Google\\Chrome\\NativeMessagingHosts\\com.getsharex.sharex",
            chrome_manifest,
        )],
    );
    keys.insert(
        "firefox",
        vec![plain_key(
            "HKCU\\SOFTWARE\\Mozilla\\NativeMessagingHosts\\ShareX",
            firefox_manifest,
        )],
    );
    keys
}

/// The keys to delete for an integration: the roots only (`reg delete` is recursive).
pub fn root_keys(keys: &[RegKey]) -> Vec<String> {
    keys.iter()
        .map(|k| k.path.clone())
        // A key whose parent is also listed goes away with the parent.
        .filter(|p| {
            !keys
                .iter()
                .any(|other| other.path != *p && p.starts_with(&format!("{}\\", other.path)))
        })
        .collect()
}
