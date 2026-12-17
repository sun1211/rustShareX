//! Draws the checklist: the heading with its Refresh button, the intro and one row per item.
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/checklist/checklist-list.tsx` and `checklist-page.tsx`. Every
//! `if` and `match` arm below is one `render_*` call or a `get_*` helper; the rules are in [`super::model`].

use super::model::{Row, Tone, status_key, tone_of};
use crate::rules::{ChecklistKind, ChecklistStatus, PermissionName};
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Ui, UiBuilder, Vec2, WidgetText, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, make_id, set_label, set_role};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_SM, ICON_MD, RADIUS_LG, RADIUS_MD, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, TileTone, badge, button, button_ex, icon_button_glyph,
    measure_badge, measure_button_ex, status_pill, status_tile,
};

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
    /// What a row looks like.
    pub look: RowLook,
}

/// The look of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowLook {
    /// One card per row.
    Card,
    /// A line of one framed list with dividers: a tile, the texts, a status pill, a small button (the Checklist page).
    List,
    /// A line of one framed list whose rows touch: an accent glyph, the texts, a grey pill, a small button (`ChecklistRows`).
    Plain,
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
    look: RowLook::List,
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

/// The extra line of a row (FFmpeg: path and version), when it has one.
fn render_row_detail(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) {
    let p = cx.theme.palette();
    // Most rows have no extra text
    if let Some(detail) = &row.detail {
        render_text(ui, RichText::new(detail).color(p.text_secondary).size(12.0));
    }
}

/// The name and the reason of a row.
fn render_row_text(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) {
    let p = cx.theme.palette();
    // Name, reason and the extra line, one under the other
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
        render_row_detail(ui, cx, row);
    });
}

/// The glyph of a row in the colour of its status; its name is the status text.
fn render_row_icon(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) {
    let color = get_tone_color(cx.theme, tone_of(row.status));
    let response = icons::show(ui, get_row_icon(row), ROW_ICON, color);
    annotate(ui.ctx(), &response, &id_of(cx.style, "icon", &row.slug));
    set_label(ui.ctx(), &response, &cx.i18n.tr(status_key(row.status)));
}

/// The height of a row without an extra line.
const ROW_HEIGHT: f32 = 64.0;
/// What the extra line of a row adds: the line (12 px text) and the gap above it.
const DETAIL_HEIGHT: f32 = 16.0;
/// The space between a row's border and its content.
const ROW_PAD: f32 = 12.0;

/// The height of a row: it grows by the extra line when it has one.
fn get_row_height(row: &Row) -> f32 {
    // A row with a detail line is taller
    if row.detail.is_some() {
        ROW_HEIGHT + DETAIL_HEIGHT
    } else {
        ROW_HEIGHT
    }
}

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

/// One row of the list or of the window, by the look the style asks for.
pub fn render_row(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    // A list row is a line of the framed list, a card row stands on its own
    match cx.style.look {
        RowLook::List => render_list_row(ui, cx, row),
        RowLook::Plain => render_plain_row(ui, cx, row),
        RowLook::Card => render_card_row(ui, cx, row),
    }
}

/// One row as a card, plus the click of the row itself for the rows that open a pane.
fn render_card_row(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    let sense = get_row_sense(cx.style, row);
    // The row is allocated first so the button inside it is above it and takes its own clicks
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), get_row_height(row)), sense);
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

/// The padding of a list row (`.chk-item { padding: 10px 12px }`): above and below, and at the sides.
const LIST_PAD: Vec2 = Vec2::new(12.0, 10.0);
/// The least height of a list row (`min-height: 52px`).
const LIST_MIN_HEIGHT: f32 = 52.0;
/// The side of the tile (`.tile.sm`).
const LIST_TILE: f32 = 32.0;
/// The gap between the tile, the texts and the actions (`gap: 12px`).
const LIST_GAP: f32 = 12.0;
/// The width of the status slot (`.chk-badge-slot`), the gap to the button slot (`.chk-act { gap: 8px }`) and the button slot's width.
const BADGE_SLOT: f32 = 130.0;
/// The gap between the status slot and the button slot.
const ACTION_GAP: f32 = 8.0;
/// The width of the button slot (`.chk-btn-slot`).
const BUTTON_SLOT: f32 = 170.0;
/// The gap between the lines of the text column (`.chk-txt { gap: 2px }`).
const TEXT_GAP: f32 = 2.0;

/// The tile tone of a status tone.
fn get_tile_tone(tone: Tone) -> TileTone {
    // The same four families
    match tone {
        Tone::Success => TileTone::Success,
        Tone::Warning => TileTone::Warning,
        Tone::Error => TileTone::Error,
        Tone::Neutral => TileTone::Neutral,
    }
}

/// The glyph of a status pill (`LOOK` of `checklist-list.tsx`).
fn get_status_icon(status: ChecklistStatus) -> Icon {
    // One glyph per status
    match status {
        ChecklistStatus::Granted => Icon::CircleCheck,
        ChecklistStatus::Warning => Icon::TriangleAlert,
        ChecklistStatus::Missing => Icon::CircleX,
        ChecklistStatus::NotNeeded => Icon::Minus,
    }
}

/// The three texts of a list row: the name (13 px, 600, a 18 px line), the reason (12 px, secondary, 16 px) and the extra line.
fn get_list_texts(cx: &RowCx<'_>, row: &Row) -> (RichText, RichText, Option<RichText>) {
    let p = cx.theme.palette();
    // The reason and the extra line share one look
    let small = |text: &str| {
        RichText::new(text)
            .size(12.0)
            .color(p.text_secondary)
            .line_height(Some(16.0))
    };
    let name = RichText::new(cx.i18n.tr(&format!("perm-row-{}-name", row.slug)))
        .family(sx_ui_kit::fonts::weight_family(600))
        .color(p.text)
        .line_height(Some(18.0));
    let why = small(&cx.i18n.tr(&format!("perm-row-{}-why", row.slug)));
    (name, why, row.detail.as_deref().map(small))
}

/// The three texts of a plain row: as [`get_list_texts`] (the name is a `<strong>`, the reason and the extra line `.small.muted`).
fn get_plain_texts(cx: &RowCx<'_>, row: &Row) -> (RichText, RichText, Option<RichText>) {
    get_list_texts(cx, row)
}

/// The height of a text laid out in `width`.
fn get_text_height(ui: &Ui, text: &RichText, width: f32) -> f32 {
    WidgetText::from(text.clone())
        .into_galley(ui, Some(egui::TextWrapMode::Wrap), width, egui::TextStyle::Body)
        .size()
        .y
}

/// The width the text column has in a row of `width`: what is left of the padding, the tile and the two slots.
fn get_text_width(width: f32) -> f32 {
    let actions = BADGE_SLOT + ACTION_GAP + BUTTON_SLOT;
    (width - 2.0 * LIST_PAD.x - LIST_TILE - 2.0 * LIST_GAP - actions).max(0.0)
}

/// The height of a list row: its texts and the padding, at least the minimum.
fn get_list_row_height(ui: &Ui, texts: &(RichText, RichText, Option<RichText>), text_width: f32) -> f32 {
    let height = |t: &RichText| get_text_height(ui, t, text_width);
    // The name, the reason and the extra line, a gap above each of the last two
    let text = height(&texts.0)
        + TEXT_GAP
        + height(&texts.1)
        + texts.2.iter().map(|t| TEXT_GAP + height(t)).sum::<f32>();
    (text + 2.0 * LIST_PAD.y).max(LIST_MIN_HEIGHT)
}

/// A child ui over `rect`, laid out right to left and centred on the row (the status slot and the button slot).
fn slot_ui(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::right_to_left(Align::Center)),
    )
}

/// The tile of a row, named by the status.
fn render_list_tile(ui: &mut Ui, cx: &RowCx<'_>, row: &Row, rect: Rect) {
    let mut body = ui.new_child(UiBuilder::new().max_rect(rect));
    let label = cx.i18n.tr(status_key(row.status));
    let response = status_tile(
        &mut body,
        cx.theme,
        get_row_icon(row),
        get_tile_tone(tone_of(row.status)),
        &label,
    );
    annotate(ui.ctx(), &response, &id_of(cx.style, "icon", &row.slug));
}

/// The name, the reason and the extra line of a list row, in the column `rect`, `gap` px apart.
fn render_list_text(ui: &mut Ui, texts: (RichText, RichText, Option<RichText>), (rect, gap): (Rect, f32)) {
    let mut body = ui.new_child(UiBuilder::new().max_rect(rect));
    // The lines are a gap apart
    body.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = gap;
        render_text(ui, texts.0);
        render_text(ui, texts.1);
        texts.2.into_iter().for_each(|text| {
            render_text(ui, text);
        });
    });
}

/// The status pill of a row in its slot; its id and name let tests and screen readers find it.
fn render_list_status(ui: &mut Ui, cx: &RowCx<'_>, row: &Row, rect: Rect) {
    let mut slot = slot_ui(ui, rect);
    // The pill shows the status text; the same text names it
    let text = cx.i18n.tr(status_key(row.status));
    let tone = get_tile_tone(tone_of(row.status));
    let response = status_pill(&mut slot, cx.theme, get_status_icon(row.status), tone, &text);
    annotate(ui.ctx(), &response, &id_of(cx.style, "status", &row.slug));
    set_label(ui.ctx(), &response, &text);
}

/// The small "Open System Settings" button of a row in its slot (the empty slot keeps the pills in line); reports the pane it opens.
fn render_list_button(ui: &mut Ui, cx: &RowCx<'_>, row: &Row, rect: Rect) -> Option<ChecklistAction> {
    let mut slot = slot_ui(ui, rect);
    let id = id_of(cx.style, "open", &row.slug);
    let label = cx.i18n.tr("perm-open-settings");
    let spec = ButtonSpec {
        id: &id,
        label: &label,
        icon: Some(Icon::ExternalLink),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    };
    // Only rows with a pane to open have the button
    let clicked = row
        .has_button
        .then(|| button_ex(&mut slot, cx.theme, &spec).clicked());
    row.pane
        .filter(|_| clicked == Some(true))
        .map(ChecklistAction::OpenPane)
}

/// The ring a list row with the keyboard focus gets: the strong border inside the row.
fn render_list_focus(ui: &mut Ui, cx: &RowCx<'_>, rect: Rect, response: &egui::Response) {
    let stroke = egui::Stroke::new(1.0, cx.theme.palette().border_strong);
    // Only the focused row shows the ring
    response.has_focus().then(|| {
        ui.painter()
            .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside)
    });
}

/// One line of the list: tile, texts, status pill and button over the row's own click.
fn render_list_row(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    let width = ui.available_width();
    let text_width = get_text_width(width);
    let texts = get_list_texts(cx, row);
    let height = get_list_row_height(ui, &texts, text_width);
    // The row is allocated first so the button inside it is above it and takes its own clicks
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), get_row_sense(cx.style, row));
    let inner = rect.shrink2(LIST_PAD);
    let tile = Rect::from_center_size(
        egui::pos2(inner.left() + LIST_TILE / 2.0, rect.center().y),
        Vec2::splat(LIST_TILE),
    );
    // The slots hold the actions at the right end: the button slot last, the status slot 8 px before it
    let button_slot = Rect::from_min_max(
        egui::pos2(inner.right() - BUTTON_SLOT, rect.top()),
        egui::pos2(inner.right(), rect.bottom()),
    );
    let status_slot = Rect::from_min_max(
        egui::pos2(button_slot.left() - ACTION_GAP - BADGE_SLOT, rect.top()),
        egui::pos2(button_slot.left() - ACTION_GAP, rect.bottom()),
    );
    let text_left = tile.right() + LIST_GAP;
    let column = Rect::from_min_size(
        egui::pos2(text_left, inner.top()),
        Vec2::new(text_width, inner.height()),
    );
    render_list_tile(ui, cx, row, tile);
    render_list_text(ui, texts, (column, TEXT_GAP));
    render_list_status(ui, cx, row, status_slot);
    let pressed = render_list_button(ui, cx, row, button_slot);
    render_list_focus(ui, cx, rect, &response);
    // A clickable row is a button for screen readers, named by its text and status
    annotate(ui.ctx(), &response, &id_of(cx.style, "row", &row.slug));
    render_row_role(ui, &response, cx, row);
    pressed.or(get_row_click(cx.style, row, response.clicked()))
}

/// The padding of a plain row (`.li { padding: 6px 10px }`), the gap between its parts (`gap: 10px`) and the least it is high.
const PLAIN_PAD: Vec2 = Vec2::new(10.0, 6.0);
const PLAIN_GAP: f32 = 10.0;
const PLAIN_MIN_HEIGHT: f32 = 34.0;
/// The gap between the name and the reason of a plain row (`.v.g4`).
const PLAIN_TEXT_GAP: f32 = 4.0;
/// The gap between two rows of a plain list (`.list { gap: 1px }`).
const PLAIN_ROW_GAP: f32 = 1.0;

/// The spec of the "Open System Settings" button of a plain row: a small button without a glyph.
fn get_plain_button<'a>(id: &'a str, label: &'a str) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_SM,
    }
}

/// The width of what a plain row keeps at its right end: the pill and, for rows with one, the button after a gap.
fn measure_plain_end(ui: &Ui, cx: &RowCx<'_>, row: &Row) -> f32 {
    let pill = measure_badge(ui, &cx.i18n.tr(status_key(row.status)));
    let label = cx.i18n.tr("perm-open-settings");
    let id = id_of(cx.style, "open", &row.slug);
    // A row without a pane has no button
    let button = row
        .has_button
        .then(|| PLAIN_GAP + measure_button_ex(ui, &get_plain_button(&id, &label)));
    pill + button.unwrap_or(0.0)
}

/// The glyph of a plain row, in the accent colour (`<Icon size={20} tone="accent">`).
fn render_plain_icon(ui: &mut Ui, cx: &RowCx<'_>, row: &Row, rect: Rect) {
    let mut body = ui.new_child(UiBuilder::new().max_rect(rect));
    let response = icons::show(&mut body, get_row_icon(row), ROW_ICON, cx.theme.accent.start);
    annotate(ui.ctx(), &response, &id_of(cx.style, "icon", &row.slug));
    set_label(ui.ctx(), &response, &cx.i18n.tr(status_key(row.status)));
}

/// The grey pill and the button of a plain row at the row's right end (the button last, the pill 10 px before it); reports the pane the
/// button opens.
fn render_plain_end(ui: &mut Ui, cx: &RowCx<'_>, row: &Row, rect: Rect) -> Option<ChecklistAction> {
    let mut slot = slot_ui(ui, rect);
    let id = id_of(cx.style, "open", &row.slug);
    let label = cx.i18n.tr("perm-open-settings");
    slot.spacing_mut().item_spacing.x = PLAIN_GAP;
    // Only rows with a pane to open have the button
    let clicked = row
        .has_button
        .then(|| button_ex(&mut slot, cx.theme, &get_plain_button(&id, &label)).clicked());
    let text = cx.i18n.tr(status_key(row.status));
    let pill = badge(&mut slot, cx.theme, &id_of(cx.style, "status", &row.slug), &text);
    set_label(ui.ctx(), &pill, &text);
    row.pane
        .filter(|_| clicked == Some(true))
        .map(ChecklistAction::OpenPane)
}

/// One line of the plain list: glyph, the texts in the column the pill and the button leave, the pill and the button.
fn render_plain_row(ui: &mut Ui, cx: &RowCx<'_>, row: &Row) -> Option<ChecklistAction> {
    let width = ui.available_width();
    // The texts wrap in what the padding, the glyph, the two gaps and the right end leave
    let end = measure_plain_end(ui, cx, row);
    let text_width = (width - 2.0 * PLAIN_PAD.x - ROW_ICON - 2.0 * PLAIN_GAP - end).max(0.0);
    let texts = get_plain_texts(cx, row);
    let text = get_text_height(ui, &texts.0, text_width)
        + PLAIN_TEXT_GAP
        + get_text_height(ui, &texts.1, text_width)
        + texts
            .2
            .iter()
            .map(|t| PLAIN_TEXT_GAP + get_text_height(ui, t, text_width))
            .sum::<f32>();
    let height = (text + 2.0 * PLAIN_PAD.y).max(PLAIN_MIN_HEIGHT);
    // The row is allocated first so the button inside it is above it and takes its own clicks
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), get_row_sense(cx.style, row));
    let inner = rect.shrink2(PLAIN_PAD);
    let icon = Rect::from_center_size(
        egui::pos2(inner.left() + ROW_ICON / 2.0, rect.center().y),
        Vec2::splat(ROW_ICON),
    );
    let column = Rect::from_min_size(
        egui::pos2(icon.right() + PLAIN_GAP, inner.top()),
        Vec2::new(text_width, inner.height()),
    );
    let right = Rect::from_min_max(
        egui::pos2(column.right() + PLAIN_GAP, rect.top()),
        egui::pos2(inner.right(), rect.bottom()),
    );
    render_plain_icon(ui, cx, row, icon);
    render_list_text(ui, texts, (column, PLAIN_TEXT_GAP));
    let pressed = render_plain_end(ui, cx, row, right);
    render_list_focus(ui, cx, rect, &response);
    // A clickable row is a button for screen readers, named by its text and status
    annotate(ui.ctx(), &response, &id_of(cx.style, "row", &row.slug));
    render_row_role(ui, &response, cx, row);
    pressed.or(get_row_click(cx.style, row, response.clicked()))
}

/// The framed list whose rows touch (`.list` with its padding taken off): the inset fill, a 1 px border, the small radius, the rows
/// 1 px apart. Returns what the rows reported.
pub fn show_plain_list(
    ui: &mut Ui,
    theme: &Theme,
    i18n: &I18n,
    (style, rows): (RowStyle, &[Row]),
) -> Vec<ChecklistAction> {
    let p = theme.palette();
    let cx = RowCx { theme, i18n, style };
    egui::Frame::new()
        .fill(p.bg_inset)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_SM)
        .show(ui, |ui| {
            // The frame spans the width it is given and its rows are a pixel apart
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = PLAIN_ROW_GAP;
            rows.iter().filter_map(|row| render_row(ui, &cx, row)).collect()
        })
        .inner
}

/// The divider above every row but the first (`.chk-item + .chk-item { border-top: 1px }`).
fn render_divider(ui: &mut Ui, cx: &RowCx<'_>) {
    let rect = ui.max_rect();
    let y = ui.cursor().top() + 0.5;
    ui.painter().hline(
        rect.x_range(),
        y,
        egui::Stroke::new(1.0, cx.theme.palette().border),
    );
    ui.add_space(1.0);
}

/// The framed list of rows (`.chk-list`: the inset fill, a 1 px border, the medium radius).
fn render_list(ui: &mut Ui, cx: &RowCx<'_>, rows: &[Row]) -> Vec<ChecklistAction> {
    let p = cx.theme.palette();
    egui::Frame::new()
        .fill(p.bg_inset)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_MD)
        .show(ui, |ui| {
            // The rows touch each other: their paddings and the dividers make the space
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_width(ui.available_width());
            let mut actions = Vec::new();
            // A divider before every row but the first, then the row
            for (index, row) in rows.iter().enumerate() {
                (index > 0).then(|| render_divider(ui, cx));
                actions.extend(render_row(ui, cx, row));
            }
            actions
        })
        .inner
}

/// The line under the heading (`<p className="small muted">`: 12 px, secondary, a 16 px line).
fn render_intro(ui: &mut Ui, draw: &ChecklistDraw<'_>) {
    let p = draw.theme.palette();
    render_text(
        ui,
        RichText::new(draw.i18n.tr("perm-intro"))
            .size(12.0)
            .color(p.text_secondary)
            .line_height(Some(16.0)),
    );
}

/// The Refresh button of the heading; reports a press.
fn render_refresh(ui: &mut Ui, draw: &ChecklistDraw<'_>) -> Option<ChecklistAction> {
    let label = draw.i18n.tr("perm-refresh");
    // `<IconButton variant="ghost" size="sm">`: a 28 px square with a 16 px glyph, no border until hovered
    let spec = IconButtonSpec {
        id: "s-checklist-refresh",
        icon: Icon::RefreshCw,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: draw.spinning,
        enabled: true,
    };
    icon_button_glyph(ui, draw.theme, &spec, (H_SM, ICON_MD))
        .clicked()
        .then_some(ChecklistAction::Refresh)
}

/// Draws the Refresh button into the card heading's action slot (`CardAction` of `checklist-page.tsx`); reports a press.
pub fn show_checklist_action(ui: &mut Ui, draw: &ChecklistDraw<'_>) -> Vec<ChecklistAction> {
    render_refresh(ui, draw).into_iter().collect()
}

/// Draws the checklist (the intro and the list of rows, 12 px apart) and returns what the user did. The heading and its Refresh
/// button belong to the card around it.
pub fn show_checklist(ui: &mut Ui, draw: &ChecklistDraw<'_>) -> Vec<ChecklistAction> {
    let cx = RowCx {
        theme: draw.theme,
        i18n: draw.i18n,
        style: CHECKLIST_STYLE,
    };
    ui.scope(|ui| {
        // `.v g12`: the intro and the list are 12 px apart
        ui.spacing_mut().item_spacing.y = 12.0;
        render_intro(ui, draw);
        render_list(ui, &cx, draw.rows)
    })
    .inner
}
