//! Folder variables (`%MyDocuments%`) and absolute paths.
//!
//! Original: `FileHelpers.ExpandFolderVariables`, `GetAbsolutePath`. Ported from: `$TS .../settings/paths.ts`.
use super::path_api::PathApi;
use std::collections::BTreeMap;

/// The values `%Name%` variables expand to.
#[derive(Clone, Debug, Default)]
pub struct VariableContext {
    /// Special folders (`MyDocuments`, `LocalApplicationData`…), looked up first.
    pub special_folders: BTreeMap<String, String>,
    /// Environment variables, looked up second.
    pub env: BTreeMap<String, String>,
}

/// A case-insensitive lookup in a variable table.
fn lookup<'a>(table: &'a BTreeMap<String, String>, name: &str) -> Option<&'a String> {
    table
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

/// Replaces `%Name%` with its value; unknown names stay as written.
pub fn expand_folder_variables(text: &str, context: &VariableContext) -> String {
    let mut result = String::new();
    let mut rest = text;
    // Scan for the next percent sign
    while let Some(start) = rest.find('%') {
        result.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        // A variable is `%` + name characters + `%`
        let name_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        // The name must be non-empty and closed by a percent sign
        if name_len > 0 && after[name_len..].starts_with('%') {
            let name = &after[..name_len];
            let value = lookup(&context.special_folders, name).or_else(|| lookup(&context.env, name));
            // Unknown variables are kept literally
            match value {
                Some(value) => result.push_str(value),
                None => {
                    result.push('%');
                    result.push_str(name);
                    result.push('%');
                }
            }
            rest = &after[name_len + 1..];
        } else {
            // A stray percent sign is ordinary text
            result.push('%');
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

/// The absolute, normalized path of a possibly relative one with variables (relative to `exe_dir`).
pub fn get_absolute_path(path: &str, exe_dir: &str, api: &PathApi, context: &VariableContext) -> String {
    let expanded = expand_folder_variables(path, context);
    // A relative path starts at the executable's folder
    if api.is_absolute(&expanded) {
        return api.normalize(&expanded);
    }
    api.join(&[exe_dir, &expanded])
}
