//! The import report (S-NEW-04): what an import brought over and what is left for the user.
//!
//! Original: none (rebuild screen). Ported from: `$TS packages/ui-dom/src/settings/import-report/import-report.tsx`.

use crate::flows::ReportView;
use egui::Ui;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, button, window_frame};

/// What the user did in the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReportAction {
    /// Open the page of a destination (Reconnect, Open page).
    OpenDestination(String),
    /// Open the Integration page of the settings.
    OpenIntegrations,
    /// Copy the plain-text report.
    Copy,
    /// Close the report.
    Close,
}

/// What one frame reads.
pub struct ReportDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The report.
    pub report: &'a ReportView,
}

/// How a section acts on top of listing its lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extra {
    /// Only the lines.
    Lines,
    /// A Reconnect button per line.
    Accounts,
    /// One button to the page of the first line.
    Secrets,
    /// One button to the Integration page.
    Integrations,
}

/// The key of a section heading and what it adds, by the heading of the text form.
fn section_kind(heading: &str) -> (&'static str, Extra) {
    match heading {
        "Imported" => ("imported", Extra::Lines),
        "Skipped" => ("skipped", Extra::Lines),
        "Inert on this machine" => ("inert", Extra::Lines),
        "Secrets to re-enter" => ("secrets", Extra::Secrets),
        "Accounts to reconnect" => ("accounts", Extra::Accounts),
        "Integrations to re-apply" => ("integrations", Extra::Integrations),
        _ => ("warnings", Extra::Lines),
    }
}

/// Draws the report and returns what the user chose.
pub fn show_report(ui: &mut Ui, draw: &ReportDraw<'_>) -> Option<ReportAction> {
    let id = a11y::make_id(&["report"]);
    let title = draw.i18n.tr("set-report-title");
    let mut action = None;
    // The report is the window's whole content
    window_frame(ui, &id, &title, true, |ui| {
        ui.heading(&title);
        ui.label(&draw.report.source_folder);
        // The footer keeps its room below the list
        let room = (ui.available_height() - 56.0).max(120.0);
        egui::ScrollArea::vertical().max_height(room).show(ui, |ui| {
            // Only the sections with content are drawn
            for (heading, lines) in draw.report.sections() {
                action = action.take().or(render_section(ui, draw, heading, &lines));
            }
        });
        action = action.take().or(render_footer(ui, draw));
    });
    action
}

/// One section: heading with count, its lines and its extra.
fn render_section(
    ui: &mut Ui,
    draw: &ReportDraw<'_>,
    heading: &str,
    lines: &[String],
) -> Option<ReportAction> {
    let (key, extra) = section_kind(heading);
    let title = draw.i18n.tr(&format!("set-report-{key}"));
    ui.strong(format!("{title} ({})", lines.len()));
    // Each line is plain text
    for line in lines {
        ui.label(line);
    }
    // The extra depends on the section
    match extra {
        Extra::Lines => None,
        Extra::Accounts => render_accounts(ui, draw, lines),
        Extra::Secrets => render_page_button(ui, draw, "secrets", lines.first(), "set-report-open-page"),
        Extra::Integrations => render_integrations(ui, draw),
    }
}

/// A Reconnect button per account.
fn render_accounts(ui: &mut Ui, draw: &ReportDraw<'_>, accounts: &[String]) -> Option<ReportAction> {
    let mut action = None;
    // One button per account, named by its position
    for (index, account) in accounts.iter().enumerate() {
        let id = a11y::make_id(&["report", "accounts", "action", &index.to_string()]);
        let label = format!("{} {account}", draw.i18n.tr("set-report-reconnect"));
        let pressed = button(ui, draw.theme, &id, &label, ButtonVariant::Default, false, true);
        action = action.or(pressed
            .clicked()
            .then(|| ReportAction::OpenDestination(account.to_lowercase())));
    }
    action
}

/// The button that opens the page of a destination.
fn render_page_button(
    ui: &mut Ui,
    draw: &ReportDraw<'_>,
    name: &str,
    destination: Option<&String>,
    key: &str,
) -> Option<ReportAction> {
    let id = a11y::make_id(&["report", name, "action"]);
    let pressed = button(
        ui,
        draw.theme,
        &id,
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        false,
        true,
    );
    // Without a destination the button opens nothing
    let target = destination?;
    pressed
        .clicked()
        .then(|| ReportAction::OpenDestination(target.to_lowercase()))
}

/// The button to the Integration page.
fn render_integrations(ui: &mut Ui, draw: &ReportDraw<'_>) -> Option<ReportAction> {
    let id = a11y::make_id(&["report", "integrations", "open"]);
    let pressed = button(
        ui,
        draw.theme,
        &id,
        &draw.i18n.tr("set-report-open-integrations"),
        ButtonVariant::Default,
        false,
        true,
    );
    pressed.clicked().then_some(ReportAction::OpenIntegrations)
}

/// Copy and Close.
fn render_footer(ui: &mut Ui, draw: &ReportDraw<'_>) -> Option<ReportAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        // Copy first, then Close
        for (name, key, result) in [
            ("copy", "set-report-copy", ReportAction::Copy),
            ("close", "set-backup-close", ReportAction::Close),
        ] {
            let id = a11y::make_id(&["report", name]);
            let pressed = button(
                ui,
                draw.theme,
                &id,
                &draw.i18n.tr(key),
                ButtonVariant::Default,
                false,
                true,
            );
            action = action.take().or(pressed.clicked().then_some(result));
        }
    });
    action
}
