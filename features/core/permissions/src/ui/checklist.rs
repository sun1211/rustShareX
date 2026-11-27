//! Draws the checklist: the heading with its Refresh button, the intro, the legend and one row per item.
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/checklist/checklist-list.tsx` and `checklist-page.tsx`. Every
//! `if` and `match` arm below is one `render_*` call or a `get_*` helper; the rules are in [`super::model`].

use super::model::{Row, Tone, status_key, tone_of};
use crate::rules::{ChecklistKind, ChecklistStatus, PermissionName};
use egui::{Align, Color32, Layout, RichText, Sense, Ui, UiBuilder, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, make_id, set_label, set_role};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::RADIUS_LG;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, button, icon_button, panel_head};

/// What the user did in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChecklistAction {
    /// The Refresh button: read the rows again.
    Refresh,
    /// A row or its button asked for the OS page of a permission.
    OpenPane(PermissionName),
}

/// What one frame of the checklist reads.
pub struct ChecklistDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The rows, in the design's order.
    pub rows: &'a [Row],
    /// The Refresh icon turns.
    pub spinning: bool,
}

/// How a list names its widgets and reacts to a click on a row.
#[derive(Clone, Copy)]
pub struct RowStyle {
    /// The first word of every id of the list (`checklist`, `onboarding`).
    pub prefix: &'static str,
    /// A click on the row itself (not only its button) opens the pane.
    pub row_click: bool,
}

/// What a row draws with.
#[derive(Clone, Copy)]
pub struct RowCx<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// Ids and click behaviour.
    pub style: RowStyle,
}

/// The ids of the checklist list.
pub const CHECKLIST_STYLE: RowStyle = RowStyle {
    prefix: "checklist",
    row_click: true,
};

/// The id of a widget of a row: `s-checklist-open-screen-recording`.
fn id_of(style: RowStyle, part: &str, slug: &str) -> String {
    let mut parts = vec![style.prefix, part];
    // The slug keeps its hyphens as separate words
    parts.extend(slug.split('-'));
    make_id(&parts)
}

/// The size of the glyph of a row.
const ROW_ICON: f32 = 20.0;

/// The colour of a tone.
fn get_tone_color(theme: &Theme, tone: Tone) -> Color32 {
    let p = theme.palette();
    // One palette colour per tone
    match tone {
        Tone::Success => p.success,
        Tone::Warning => p.warning,
        Tone::Error => p.error,
        Tone::Neutral => p.text_secondary,
    }
}

/// The icon of a row by what it is about.
fn get_row_icon(row: &Row) -> Icon {
    // Permissions have their own glyph; FFmpeg and the hotkeys too
    match (row.kind, row.pane) {
        (ChecklistKind::Ffmpeg, _) => Icon::Film,
        (ChecklistKind::Hotkeys, _) => Icon::Keyboard,
        (ChecklistKind::Permission, Some(PermissionName::ScreenRecording)) => Icon::Monitor,
        (ChecklistKind::Permission, Some(PermissionName::Accessibility)) => Icon::ScanEye,
        (ChecklistKind::Permission, Some(PermissionName::InputMonitoring)) => Icon::MousePointerClick,
        (ChecklistKind::Permission, Some(PermissionName::Microphone)) => Icon::Mic,
        (ChecklistKind::Permission, Some(PermissionName::Camera)) => Icon::Camera,
        (ChecklistKind::Permission, None) => Icon::Circle,
    }
}

/// What the row senses: a click for rows that open a pane (when the list asks for it), nothing otherwise.
fn get_row_sense(style: RowStyle, row: &Row) -> Sense {
    // Only permission rows have a pane to open
    if style.row_click && row.pane.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    }
}

/// The pane a click on the row opens, when the row was clicked.
fn get_row_click(style: RowStyle, row: &Row, clicked: bool) -> Option<ChecklistAction> {
    let wanted = style.row_click && clicked;
    row.pane.filter(|_| wanted).map(ChecklistAction::OpenPane)
}

/// The accessible name of a row: its name and status.
fn get_row_label(i18n: &I18n, row: &Row) -> String {
    format!(
        "{}, {}",
        i18n.tr(&format!("perm-row-{}-name", row.slug)),
        i18n.tr(status_key(row.status))
    )
}

/// The statuses of the legend, in the design's order.
const LEGEND: [ChecklistStatus; 4] = [
    ChecklistStatus::Granted,
    ChecklistStatus::Warning,
    ChecklistStatus::Missing,
    ChecklistStatus::NotNeeded,
];

/// The accessible text of the legend.
fn get_legend_label(i18n: &I18n) -> String {
    let words: Vec<String> = LEGEND.iter().map(|s| i18n.tr(status_key(*s))).collect();
    format!("{} {}", i18n.tr("perm-legend"), words.join(", "))
}

/// A text that does not take clicks, so a click on it reaches its row.
fn render_text(ui: &mut Ui, text: RichText) -> egui::Response {
    ui.add(egui::Label::new(text).selectable(false))
}

/// The status text of a row in the colour of its tone.
fn render_status_text(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) {
    let text = cx.i18n.tr(status_key(row.status));
    let color = get_tone_color(cx.theme, tone_of(row.status));
    let response = render_text(ui, RichText::new(&text).color(color).strong());
    // The id and the name let tests and screen readers find the text
    annotate(ui.ctx(), &response, &id_of(cx.style, "status", &row.slug));
    set_label(ui.ctx(), &response, &text);
}

/// The "Open System Settings" button of a row; reports the pane it opens.
fn render_open_button(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    let id = id_of(cx.style, "open", &row.slug);
    let clicked = button(
        ui,
        cx.theme,
        &id,
        &cx.i18n.tr("perm-open-settings"),
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked();
    row.pane.filter(|_| clicked).map(ChecklistAction::OpenPane)
}

/// The right side of a row: the status text and, for rows with one, the button.
fn render_row_end(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let action = row.has_button.then(|| render_open_button(ui, cx, row)).flatten();
        render_status_text(ui, cx, row);
        action
    })
    .inner
}

/// The name and the reason of a row.
fn render_row_text(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) {
    let p = cx.theme.palette();
    ui.vertical(|ui| {
        render_text(
            ui,
            RichText::new(cx.i18n.tr(&format!("perm-row-{}-name", row.slug))).strong(),
        );
        render_text(
            ui,
            RichText::new(cx.i18n.tr(&format!("perm-row-{}-why", row.slug)))
                .color(p.text_secondary)
                .size(12.0),
        );
    });
}

/// The glyph of a row in the colour of its status; its name is the status text.
fn render_row_icon(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) {
    let color = get_tone_color(cx.theme, tone_of(row.status));
    let response = icons::show(ui, get_row_icon(row), ROW_ICON, color);
    annotate(ui.ctx(), &response, &id_of(cx.style, "icon", &row.slug));
    set_label(ui.ctx(), &response, &cx.i18n.tr(status_key(row.status)));
}

/// The height of a row.
const ROW_HEIGHT: f32 = 64.0;
/// The space between a row's border and its content.
const ROW_PAD: f32 = 12.0;

/// The border colour of a row: the strong one while it has the keyboard focus.
fn get_row_border(theme: &Theme, focused: bool) -> Color32 {
    let p = theme.palette();
    // The focus ring is the strong border
    if focused { p.border_strong } else { p.border }
}

/// The card behind a row.
fn render_row_frame(ui: &mut Ui, cx: &RowCx<'_>, rect: egui::Rect, response: &egui::Response) {
    let p = cx.theme.palette();
    let stroke = egui::Stroke::new(1.0, get_row_border(cx.theme, response.has_focus()));
    ui.painter()
        .rect(rect, RADIUS_LG, p.bg_card, stroke, egui::StrokeKind::Inside);
}

/// The content of a row card, drawn over the card.
fn render_row_body(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    ui.horizontal_centered(|ui| {
        render_row_icon(ui, cx, row);
        render_row_text(ui, cx, row);
        render_row_end(ui, cx, row)
    })
    .inner
}

/// One row: the card, plus the click of the row itself for the rows that open a pane.
pub fn render_row(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    let sense = get_row_sense(cx.style, row);
    // The row is allocated first so the button inside it is above it and takes its own clicks
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), sense);
    render_row_frame(ui, cx, rect, &response);
    let mut body = ui.new_child(UiBuilder::new().max_rect(rect.shrink(ROW_PAD)));
    let inner = render_row_body(&mut body, cx, row);
    // A clickable row is a button for screen readers, named by its text and status
    annotate(ui.ctx(), &response, &id_of(cx.style, "row", &row.slug));
    render_row_role(ui, &response, cx, row);
    let opened = get_row_click(cx.style, row, response.clicked());
    inner.or(opened)
}

/// Publishes the role and name of a row.
fn render_row_role(ui: &mut Ui, response: &egui::Response, cx: &RowCx<'_>, row: &Row) {
    // Rows that open a pane are buttons; the others are plain groups
    let role = get_row_role(cx.style, row);
    set_role(ui.ctx(), response, role);
    set_label(ui.ctx(), response, &get_row_label(cx.i18n, row));
}

/// The accessibility role of a row.
fn get_row_role(style: RowStyle, row: &Row) -> accesskit::Role {
    // A row is a button when it takes clicks
    if get_row_sense(style, row).senses_click() {
        accesskit::Role::Button
    } else {
        accesskit::Role::Group
    }
}

/// The Refresh button of the heading; reports a press.
fn render_refresh(ui: &mut Ui, draw: &ChecklistDraw<'_>) -> Option<ChecklistAction> {
    let label = draw.i18n.tr("perm-refresh");
    let spec = IconButtonSpec {
        id: "s-checklist-refresh",
        icon: Icon::RefreshCw,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: draw.spinning,
        enabled: true,
    };
    icon_button(ui, draw.theme, &spec)
        .clicked()
        .then_some(ChecklistAction::Refresh)
}

/// The legend of the statuses.
fn render_legend(ui: &mut Ui, draw: &ChecklistDraw<'_>) {
    ui.scope_builder(UiBuilder::new().sense(Sense::hover()), |ui| {
        describe_ui(
            ui,
            accesskit::Role::Group,
            &get_legend_label(draw.i18n),
            "s-checklist-legend",
        );
        ui.horizontal(|ui| {
            ui.weak(draw.i18n.tr("perm-legend"));
            // One coloured word per status
            for status in LEGEND {
                let color = get_tone_color(draw.theme, tone_of(status));
                ui.label(RichText::new(draw.i18n.tr(status_key(status))).color(color));
            }
        });
    });
}

/// Draws the checklist and returns what the user did.
pub fn show_checklist(ui: &mut Ui, draw: &ChecklistDraw<'_>) -> Vec<ChecklistAction> {
    let mut actions = Vec::new();
    // The heading holds the Refresh button at its right
    let title = draw.i18n.tr("perm-card-title");
    actions.extend(
        panel_head(ui, draw.theme, "s-checklist-title", &title, |ui| {
            render_refresh(ui, draw)
        })
        .inner,
    );
    ui.weak(draw.i18n.tr("perm-intro"));
    render_legend(ui, draw);
    let cx = RowCx {
        theme: draw.theme,
        i18n: draw.i18n,
        style: CHECKLIST_STYLE,
    };
    // One card per row, in the design's order
    for row in draw.rows {
        actions.extend(render_row(ui, &cx, row));
    }
    actions
}
