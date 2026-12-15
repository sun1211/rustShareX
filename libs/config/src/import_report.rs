//! The text form of an install-import report ("Copy report"): plain sections, names only, never secret values.
//!
//! Ported from: `$TS packages/core/src/features/settings/import-report-text.ts`.

use crate::schema::{Field, Ty};
use sx_sharex_json::Value;

/// A path, device or font member of a document, with its dotted key.
#[derive(Debug, PartialEq, Eq)]
pub struct KindedValue {
    /// The key from the document root (`Hotkeys[0].TaskSettings.CustomScreenshotsPath`); the items of a list share it.
    pub key: String,
    /// `path`, `device` or `font`.
    pub kind: &'static str,
    /// The non-empty text.
    pub value: String,
}

/// Calls `visit(field, key, member)` for every field of `doc` (an instance of the class `class_name`) that is present, at any depth:
/// the nested classes and the items of lists of classes are walked too. `path` is the dotted key of `doc`.
///
/// Ported from: `$TS packages/core/src/services/import-service.ts` `walk`.
fn walk_fields(class_name: &str, doc: &Value, path: &str, visit: &mut impl FnMut(&Field, &str, &Value)) {
    // A class the schema does not know, or a value that is no object, has nothing to visit
    let (Some(class), Some(object)) = (crate::class(class_name), doc.as_object()) else {
        return;
    };
    // Each schema field that is present
    for field in class.fields {
        // An absent member has nothing to visit
        let Some(member) = object.get(field.key) else {
            continue;
        };
        // The dotted key from the document root
        let here = if path.is_empty() {
            field.key.to_owned()
        } else {
            format!("{path}.{}", field.key)
        };
        visit(field, &here, member);
        // Nested classes and lists of classes are walked (one arm per shape)
        match (&field.ty, member) {
            // A nested class
            (Ty::Object(name), nested) => walk_fields(name, nested, &here, visit),
            // Every item of a list of classes
            (Ty::List(Ty::Object(name)), Value::Array(items)) => {
                // Items are indexed in the key
                for (index, item) in items.iter().enumerate() {
                    walk_fields(name, item, &format!("{here}[{index}]"), visit);
                }
            }
            // Everything else is a leaf
            _ => {}
        }
    }
}

/// Every non-empty string that a field tagged `path`, `device` or `font` holds in `doc` (an instance of the class `class_name`).
///
/// Ported from: `$TS import-service.ts` `findInert` (the visiting half).
pub fn kinded_values(class_name: &str, doc: &Value) -> Vec<KindedValue> {
    let mut found = Vec::new();
    walk_fields(class_name, doc, "", &mut |field, key, member| {
        // Only the tagged fields can be unusable on another machine
        let Some(kind) = field.kind else {
            return;
        };
        // A list holds several values, any other member one
        let texts: Vec<&Value> = member
            .as_array()
            .map_or_else(|| vec![member], |items| items.iter().collect());
        // Only non-empty text can be unusable
        for text in texts
            .into_iter()
            .filter_map(Value::as_str)
            .filter(|t| !t.is_empty())
        {
            found.push(KindedValue {
                key: key.to_owned(),
                kind,
                value: text.to_owned(),
            });
        }
    });
    found
}

/// The keys of the OAuth2 members of `doc` that hold a sign-in (an access or a refresh token): the accounts to connect again.
///
/// Ported from: `$TS import-service.ts` `findAccounts` (without the `markNeedsReauth` write).
pub fn oauth_accounts(class_name: &str, doc: &Value) -> Vec<String> {
    let mut accounts = Vec::new();
    walk_fields(class_name, doc, "", &mut |field, key, member| {
        // Only OAuth2Info objects represent accounts
        if field.ty != Ty::Object("OAuth2Info") {
            return;
        }
        // A token of either kind that is not empty means a signed-in account
        let token = member
            .as_object()
            .and_then(|o| o.get("Token"))
            .and_then(Value::as_object);
        let signed_in = ["access_token", "refresh_token"].iter().any(|name| {
            token
                .and_then(|t| t.get(name))
                .and_then(Value::as_str)
                .is_some_and(|text| !text.is_empty())
        });
        // Signed-out accounts have nothing to reconnect
        if signed_in {
            accounts.push(key.to_owned());
        }
    });
    accounts
}

/// Whether `value` is a Windows path: a drive letter (`C:\`, `C:/`) or a UNC share (`\\server`).
///
/// Ported from: `$TS import-service.ts` `looksLikeWindowsPath`.
pub fn looks_like_windows_path(value: &str) -> bool {
    let mut chars = value.chars();
    // `X:` followed by a separator is a drive path
    let drive = matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(letter), Some(':'), Some('\\' | '/')) if letter.is_ascii_alphabetic()
    );
    drive || value.starts_with("\\\\")
}

/// An imported or skipped item with its detail or reason.
pub struct ReportItem {
    /// The item name (`settings`, `workflows`, ...).
    pub item: String,
    /// The detail (imported) or the reason (skipped).
    pub detail: String,
}

/// A value that is kept but has no effect on this machine.
pub struct InertValue {
    /// The settings file.
    pub file: String,
    /// The key.
    pub key: String,
    /// The value kind (`path`, ...).
    pub kind: String,
    /// The value.
    pub value: String,
}

/// What an install import did, as the report shows it.
#[derive(Default)]
pub struct InstallImportReport {
    /// The installation's folder.
    pub source_folder: String,
    /// Imported items.
    pub imported: Vec<ReportItem>,
    /// Skipped items.
    pub skipped: Vec<ReportItem>,
    /// Inert values.
    pub inert: Vec<InertValue>,
    /// Secrets to type again (names).
    pub secrets_to_reenter: Vec<String>,
    /// Accounts to reconnect.
    pub accounts_to_reconnect: Vec<String>,
    /// Integrations to switch on again.
    pub integrations_to_reapply: Vec<String>,
    /// Warnings.
    pub warnings: Vec<String>,
}

/// One section with its lines, or nothing when it is empty.
fn section(title: &str, lines: &[String], out: &mut Vec<String>) {
    // An empty section is left out
    if lines.is_empty() {
        return;
    }
    out.push(format!("{title} ({})", lines.len()));
    // Each line is a bullet
    out.extend(lines.iter().map(|line| format!("  - {line}")));
    out.push(String::new());
}

/// The report as text.
pub fn import_report_text(report: &InstallImportReport) -> String {
    let pairs = |items: &[ReportItem]| -> Vec<String> {
        items
            .iter()
            .map(|i| format!("{}: {}", i.item, i.detail))
            .collect()
    };
    let inert: Vec<String> = report
        .inert
        .iter()
        .map(|i| format!("{} {} ({}): {}", i.file, i.key, i.kind, i.value))
        .collect();
    let mut lines = vec![format!("Import from {}", report.source_folder), String::new()];
    // Sections in the original's order
    section("Imported", &pairs(&report.imported), &mut lines);
    section("Skipped", &pairs(&report.skipped), &mut lines);
    section("Inert on this machine", &inert, &mut lines);
    section("Secrets to re-enter", &report.secrets_to_reenter, &mut lines);
    section("Accounts to reconnect", &report.accounts_to_reconnect, &mut lines);
    section(
        "Integrations to re-apply",
        &report.integrations_to_reapply,
        &mut lines,
    );
    section("Warnings", &report.warnings, &mut lines);
    lines.join("\n").trim_end().to_owned()
}
