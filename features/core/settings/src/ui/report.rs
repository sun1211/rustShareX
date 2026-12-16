//! The import report (S-NEW-04): what an import brought over and what is left for the user.
//!
//! Original: none (rebuild screen). Ported from: `$TS packages/ui-dom/src/settings/import-report/import-report.tsx`.

use crate::flows::ReportView;
use egui::{
    Align, Align2, FontId, Frame, Id, Layout, Pos2, RichText, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo,
    accesskit,
};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::RADIUS_SM;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, DialogWindowSpec, button, dialog_window, footer_buttons,
};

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

/// Rows of a section that start open: `<details open={lines.length <= 5}>` of the old report.
const OPEN_UP_TO: usize = 5;
/// A list row: `.li { min-height: 34px }`, text 10 px from the box's edge.
const ROW_H: f32 = 34.0;
/// Space before a row's text.
const ROW_PAD: f32 = 10.0;
/// The gap between a section's header and its box (`.v.g8`).
const SECTION_GAP: f32 = 8.0;
/// Extra space after a block, so sections are 13 px apart (measured in the old picture `s-new-04`).
const BLOCK_AFTER: f32 = 5.0;

/// Draws the report and returns what the user chose.
pub fn show_report(ui: &mut Ui, draw: &ReportDraw<'_>) -> Option<ReportAction> {
    let id = a11y::make_id(&["report"]);
    let title = draw.i18n.tr("set-report-title");
    let spec = DialogWindowSpec {
        id: &id,
        title: &title,
        head: None,
        dismissable: true,
        footer: true,
    };
    // The report is the window's whole content: the folder and the sections in the body, Copy report and Close in the footer
    let outcome = dialog_window(
        ui,
        draw.theme,
        &spec,
        |ui, _| render_report_body(ui, draw),
        |ui, opened| render_footer(ui, draw, opened),
    );
    // A section's button answers first, then the footer, then Escape
    outcome
        .body
        .or(outcome.foot.flatten())
        .or(outcome.cancelled.then_some(ReportAction::Close))
}

/// The folder the import came from, then each section that has content.
fn render_report_body(ui: &mut Ui, draw: &ReportDraw<'_>) -> Option<ReportAction> {
    let p = draw.theme.palette();
    // The header, its box and the next block are 8 px apart
    ui.spacing_mut().item_spacing.y = SECTION_GAP;
    ui.label(
        RichText::new(&draw.report.source_folder)
            .monospace()
            .size(11.0)
            .color(p.text_tertiary),
    );
    ui.add_space(BLOCK_AFTER);
    let mut action = None;
    // Only the sections with content are drawn
    for (heading, lines) in draw.report.sections() {
        action = action.take().or(render_section(ui, draw, heading, &lines));
        ui.add_space(BLOCK_AFTER);
    }
    action
}

/// Whether a section shows its lines: the user's choice, else open when it has up to five lines.
fn get_section_open(ui: &Ui, key: &str, count: usize) -> bool {
    let id = Id::unique(("report-section-open", key));
    ui.ctx()
        .data(|d| d.get_temp::<bool>(id))
        .unwrap_or(count <= OPEN_UP_TO)
}

/// The three corners of the `<details>` marker around `center`: a triangle pointing down while open, right while folded.
fn get_caret_points(center: Pos2, open: bool) -> Vec<Pos2> {
    // The marker is 9 px wide and 8 px high (the browser's default)
    if open {
        vec![
            center + Vec2::new(-4.5, -3.0),
            center + Vec2::new(4.5, -3.0),
            center + Vec2::new(0.0, 4.0),
        ]
    } else {
        vec![
            center + Vec2::new(-3.0, -4.5),
            center + Vec2::new(-3.0, 4.5),
            center + Vec2::new(4.0, 0.0),
        ]
    }
}

/// The header of a section: caret and `Title (n)`; a click folds or unfolds the lines. Returns whether the section is open.
fn render_section_header(ui: &mut Ui, draw: &ReportDraw<'_>, key: &str, title: &str, open: bool) -> bool {
    let p = draw.theme.palette();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
    ui.painter().add(Shape::convex_polygon(
        get_caret_points(rect.left_center() + Vec2::new(6.0, 0.0), open),
        p.text,
        Stroke::NONE,
    ));
    ui.painter().text(
        rect.left_center() + Vec2::new(22.0, 0.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        p.text,
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, title));
    a11y::annotate(ui.ctx(), &response, &a11y::make_id(&["report", key, "toggle"]));
    // A click flips the choice, which the next frames keep
    let next = open != response.clicked();
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::unique(("report-section-open", key)), next));
    next
}

/// The bordered box of a section's rows (`ul.list`): the inset colour, a 1 px border, rows 1 px apart.
fn render_row_box<R>(ui: &mut Ui, draw: &ReportDraw<'_>, rows: impl FnOnce(&mut Ui) -> R) -> R {
    let p = draw.theme.palette();
    // The frame spans the section's width and its rows are a pixel apart
    Frame::new()
        .fill(p.bg_inset)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_SM)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 1.0;
            rows(ui)
        })
        .inner
}

/// One row: the line's text 10 px from the left; `button` draws what sits at the right edge.
fn render_row<R>(
    ui: &mut Ui,
    draw: &ReportDraw<'_>,
    line: &str,
    button: impl FnOnce(&mut Ui) -> Option<R>,
) -> Option<R> {
    let p = draw.theme.palette();
    // A fixed-height row: the text at the left, the button (when there is one) at the right edge
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), ROW_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(ROW_PAD);
            ui.label(RichText::new(line).size(13.0).color(p.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(ROW_PAD - 4.0);
                button(ui)
            })
            .inner
        },
    )
    .inner
}

/// One section: its header and, while open, its lines and its extra.
fn render_section(
    ui: &mut Ui,
    draw: &ReportDraw<'_>,
    heading: &str,
    lines: &[String],
) -> Option<ReportAction> {
    let (key, extra) = section_kind(heading);
    let title = format!("{} ({})", draw.i18n.tr(&format!("set-report-{key}")), lines.len());
    let open = get_section_open(ui, key, lines.len());
    let open = render_section_header(ui, draw, key, &title, open);
    // A folded section shows its header only
    if !open {
        return None;
    }
    // The rows in their box; the accounts carry a Reconnect button each
    let mut action = render_row_box(ui, draw, |ui| render_rows(ui, draw, extra, lines));
    let below = render_below_box(ui, draw, extra, lines);
    action = action.or(below);
    action
}

/// What stands below a section's box: a button to the page for the secrets and the integrations, nothing for the others.
fn render_below_box(
    ui: &mut Ui,
    draw: &ReportDraw<'_>,
    extra: Extra,
    lines: &[String],
) -> Option<ReportAction> {
    // The extra depends on the section
    match extra {
        Extra::Lines | Extra::Accounts => None,
        Extra::Secrets => render_page_button(ui, draw, "secrets", lines.first(), "set-report-open-page"),
        Extra::Integrations => render_integrations(ui, draw),
    }
}

/// The rows of a section; the accounts' rows end with their Reconnect button.
fn render_rows(ui: &mut Ui, draw: &ReportDraw<'_>, extra: Extra, lines: &[String]) -> Option<ReportAction> {
    let mut action = None;
    // One row per line, named by its position
    for (index, line) in lines.iter().enumerate() {
        let pressed = render_row(ui, draw, line, |ui| {
            render_reconnect(ui, draw, extra, index, line)
        });
        action = action.take().or(pressed);
    }
    action
}

/// The Reconnect button of an account's row; the other sections' rows have none.
fn render_reconnect(
    ui: &mut Ui,
    draw: &ReportDraw<'_>,
    extra: Extra,
    index: usize,
    account: &str,
) -> Option<ReportAction> {
    // Only the accounts carry a button
    if extra != Extra::Accounts {
        return None;
    }
    let id = a11y::make_id(&["report", "accounts", "action", &index.to_string()]);
    let label = draw.i18n.tr("set-report-reconnect");
    let pressed = button(ui, draw.theme, &id, &label, ButtonVariant::Default, false, true);
    pressed
        .clicked()
        .then(|| ReportAction::OpenDestination(account.to_lowercase()))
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

/// Copy report and Close in the footer band; Close is the primary answer.
fn render_footer(ui: &mut Ui, draw: &ReportDraw<'_>, opened: bool) -> Option<ReportAction> {
    let copy = draw.i18n.tr("set-report-copy");
    let close = draw.i18n.tr("set-backup-close");
    let buttons = [
        ConfirmButton {
            id: &a11y::make_id(&["report", "copy"]),
            label: &copy,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: &a11y::make_id(&["report", "close"]),
            label: &close,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    // The buttons are listed left to right: Copy report, then Close
    footer_buttons(ui, draw.theme, &buttons, None, opened)
        .map(|index| [ReportAction::Copy, ReportAction::Close][index].clone())
}
