//! Drawing of the OCR language pack manager (S-NEW-09). Every branch is one `render_*` call (convention §8).

use super::packs_model::{PackAction, PackRowView, PacksView};
use egui::{RichText, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, button};

/// Everything the manager is drawn with.
pub struct PacksDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// What to show.
    pub view: &'a PacksView,
}

/// A text node with a stable id.
fn render_text(ui: &mut Ui, draw: &PacksDraw<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(draw.theme.palette().text));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A failure text with a stable id.
fn render_failure(ui: &mut Ui, draw: &PacksDraw<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(draw.theme.palette().error));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The reason of a failed download.
fn render_row_error(ui: &mut Ui, draw: &PacksDraw<'_>, row: &PackRowView) {
    let id = format!("s-ocrp-error-{}", row.code);
    // Only a failed download has a reason to show
    if let Some(message) = row.error.as_deref() {
        render_failure(ui, draw, &id, message);
    }
}

/// The status cell: the status text and, after a failed download, its reason.
fn render_status(ui: &mut Ui, draw: &PacksDraw<'_>, row: &PackRowView) {
    ui.vertical(|ui| {
        let id = format!("s-ocrp-status-{}", row.code);
        render_text(ui, draw, &id, &row.status_text(draw.i18n));
        render_row_error(ui, draw, row);
    });
}

/// The Download or Remove button of a row.
fn render_row_action(ui: &mut Ui, draw: &PacksDraw<'_>, row: &PackRowView, out: &mut Vec<PackAction>) {
    let label = draw.i18n.tr(row.action_key());
    let id = format!("s-ocrp-{}-{}", row.action_id(), row.code);
    let clicked = button(
        ui,
        draw.theme,
        &id,
        &label,
        ButtonVariant::Default,
        false,
        !row.busy,
    )
    .clicked();
    // A click asks for the row's action
    if clicked {
        out.push(row.action());
    }
}

/// One row of the table.
fn render_row(ui: &mut Ui, draw: &PacksDraw<'_>, row: &PackRowView, out: &mut Vec<PackAction>) {
    // A row is its name, code, size, state and the action that fits the state
    render_text(ui, draw, &format!("s-ocrp-row-{}", row.code), &row.name);
    render_text(ui, draw, &format!("s-ocrp-code-{}", row.code), &row.code);
    render_text(ui, draw, &format!("s-ocrp-size-{}", row.code), &row.size);
    render_status(ui, draw, row);
    render_row_action(ui, draw, row, out);
    ui.end_row();
}

/// The header row.
fn render_header(ui: &mut Ui, draw: &PacksDraw<'_>) {
    // One header cell per column
    for (id, key) in [
        ("s-ocrp-head-language", "ocrp-language"),
        ("s-ocrp-head-code", "ocrp-code"),
        ("s-ocrp-head-size", "ocrp-size"),
        ("s-ocrp-head-status", "ocrp-status"),
        ("s-ocrp-head-actions", "ocrp-actions"),
    ] {
        render_text(ui, draw, id, &draw.i18n.tr(key));
    }
    ui.end_row();
}

/// The grid of rows.
fn render_grid(ui: &mut Ui, draw: &PacksDraw<'_>, out: &mut Vec<PackAction>) {
    egui::Grid::new("ocr-packs-grid")
        .striped(true)
        .num_columns(5)
        .show(ui, |ui| {
            render_header(ui, draw);
            // One row per pack
            for row in &draw.view.rows {
                render_row(ui, draw, row, out);
            }
        });
}

/// The scrolling table.
fn render_table(ui: &mut Ui, draw: &PacksDraw<'_>, out: &mut Vec<PackAction>) {
    // The language list's bar stays on screen while it overflows
    sx_ui_kit::widgets::visible_scroll_bars(ui);
    egui::ScrollArea::vertical()
        .auto_shrink([false, true])
        .max_height(320.0)
        .show(ui, |ui| render_grid(ui, draw, out));
}

/// The loading line.
fn render_loading(ui: &mut Ui, draw: &PacksDraw<'_>) {
    render_text(ui, draw, "s-ocrp-loading", &draw.i18n.tr("ocrp-loading"));
}

/// The pack manager. Returns what the user asked for.
pub fn show_packs(ui: &mut Ui, draw: &PacksDraw<'_>) -> Vec<PackAction> {
    // The intro comes first, then the loading note or the table, then the licence
    let mut out = Vec::new();
    render_text(ui, draw, "s-ocrp-intro", &draw.i18n.tr("ocrp-intro"));
    // Listing the packs has not finished: the note stands in for the table
    if draw.view.loading {
        render_loading(ui, draw);
    }
    // The table appears once the pack list is read
    if !draw.view.loading {
        render_table(ui, draw, &mut out);
    }
    render_text(ui, draw, "s-ocrp-licence", &draw.i18n.tr("ocrp-licence"));
    out
}
