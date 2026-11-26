//! The machine-specific `UploadersConfig` file name and the file-name sanitizer it uses.
//!
//! Original: `SettingManager.GetUploadersConfigFileName`. Ported from:
//! `$TS packages/core/src/features/uploaders/config/file-name.ts` and `domain/rules/file-names.ts`.
use crate::platform::Platform;

/// The shared file every machine uses unless machine-specific files are on.
const SHARED_FILE: &str = "UploadersConfig.json";

/// What decides the file name.
pub struct UploadersFileRequest<'a> {
    /// `UseMachineSpecificUploadersConfig`.
    pub use_machine_specific: bool,
    /// The machine (host) name.
    pub machine_name: &'a str,
    /// The OS whose file-name rules apply.
    pub platform: Platform,
    /// Whether a file exists in the personal folder.
    pub exists: &'a dyn Fn(&str) -> bool,
}

/// The chosen file and whether the shared file must be copied to it first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadersFile {
    /// The file name inside the personal folder.
    pub file_name: String,
    /// The machine file does not exist yet but the shared one does.
    pub copy_from_shared: bool,
}

/// The names Windows reserves for devices.
fn is_reserved_windows_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    // CON, PRN, AUX and NUL, or COM1-9 and LPT1-9
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            upper
                .strip_prefix(prefix)
                .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
        })
}

/// Whether a character cannot be part of a file name on the platform.
fn is_invalid_char(c: char, platform: Platform) -> bool {
    match platform {
        // Windows: the reserved printable characters and every control character
        Platform::Windows => "<>:\"/\\|?*".contains(c) || (c as u32) < 0x20,
        // macOS: the separator and the legacy volume separator
        Platform::Macos => c == ':' || c == '/' || c == '\0',
        // Linux: the separator only
        Platform::Linux => c == '/' || c == '\0',
    }
}

/// A file name that is valid on the platform: invalid characters replaced, trimmed, reserved names prefixed, cut to
/// `max_length` characters. An empty result becomes `replacement`.
pub fn sanitize_file_name(name: &str, platform: Platform, replacement: &str, max_length: usize) -> String {
    // Replace every invalid character
    let mut result: String = name
        .chars()
        .map(|c| {
            // Invalid characters become the replacement
            if is_invalid_char(c, platform) {
                replacement.to_owned()
            } else {
                c.to_string()
            }
        })
        .collect();
    result = result.trim().to_owned();
    // Windows also drops trailing dots and spaces
    if platform == Platform::Windows {
        result = result.trim_end_matches(['.', ' ']).to_owned();
        // A reserved device name (with or without an extension) is prefixed
        let stem = result.split('.').next().unwrap_or("");
        // Prefix so the name is no longer a device
        if is_reserved_windows_name(stem) {
            result = format!("{replacement}{result}");
        }
    }
    // Cut to the limit by characters
    if result.chars().count() > max_length {
        result = result.chars().take(max_length).collect();
    }
    // Never empty
    if result.is_empty() {
        // The replacement stands in for an empty name
        return replacement.to_owned();
    }
    result
}

/// The file `UploadersConfig` is read from and written to.
pub fn resolve_uploaders_config_file(request: &UploadersFileRequest<'_>) -> UploadersFile {
    let shared = UploadersFile {
        file_name: SHARED_FILE.to_owned(),
        copy_from_shared: false,
    };
    // Machine-specific files are opt-in
    if !request.use_machine_specific {
        return shared;
    }
    let name = sanitize_file_name(&request.machine_name.to_lowercase(), request.platform, "", 255);
    // A name that sanitizes to nothing cannot name a file
    if name.is_empty() {
        return shared;
    }
    let file_name = format!("UploadersConfig-{name}.json");
    // The first run on a machine seeds its file from the shared one
    let copy_from_shared = !(request.exists)(&file_name) && (request.exists)(SHARED_FILE);
    UploadersFile {
        file_name,
        copy_from_shared,
    }
}
