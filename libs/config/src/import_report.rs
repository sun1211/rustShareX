//! The text form of an install-import report ("Copy report"): plain sections, names only, never secret values.
//!
//! Ported from: `$TS packages/core/src/features/settings/import-report-text.ts`.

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
