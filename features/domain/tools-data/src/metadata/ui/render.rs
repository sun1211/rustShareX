//! Drawing of the metadata window (S-TOOL-12). Every branch is one `render_*` call (convention §8).

use super::model::{GroupView, MetadataAction, MetadataView, RowView};
use crate::data_tools::ui::kit::{FieldLook, Look, render_field};
use egui::{Align, Layout, RichText, Ui, vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, badge, button_ex, card, confirm_dialog,
    empty_block_hinted, icon_tile, measure_button_ex,
};

/// The window's padding and the gap between its rows (`.p16 .v.g12`).
const PAD: i8 = 16;
const GAP: f32 = 12.0;
/// The side of the file tile and the height of the header row (`--sx-tile`).
const TILE: f32 = 44.0;
/// The space above the name and path, which sit in the middle of the header row.
const TITLE_TOP: f32 = 5.0;
/// The height of a small button (`.btn.sm`) and of the search row.
const BUTTON: f32 = 28.0;
const FIELD: f32 = 34.0;
/// The width of the search box (`.w-lg`).
const SEARCH: f32 = 260.0;
/// The gap in a heading line (`.g8`), and what the rows of a group are further from its heading than from each other.
const HEAD_GAP: f32 = 8.0;
const HEAD_SPACE: f32 = 4.0;
/// The tag column of a row (`.kv`), the gap beside it and between rows.
const TAG_WIDTH: f32 = 180.0;
const KV_GAP: (f32, f32) = (14.0, 6.0);
/// The height of the empty block without and with its hint line.
const EMPTY: (f32, f32) = (118.0, 144.0);

/// A line of text that tests and screen readers find by `id`, cut when too long.
fn render_node(ui: &mut Ui, id: &str, text: &str, words: RichText) {
    let label = ui.add(egui::Label::new(words).truncate());
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A heading (`.heading`, `.card-h`): 15 px semibold on a 20 px line.
fn render_heading(ui: &mut Ui, look: Look<'_>, id: &str, text: &str) {
    let words = RichText::new(text)
        .font(fonts::font(15.0, 600))
        .color(look.theme.palette().text)
        .line_height(Some(20.0));
    let heading = ui.label(words);
    heading.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Heading, true, text));
    a11y::annotate(ui.ctx(), &heading, id);
}

/// The file name over its path.
fn render_title(ui: &mut Ui, look: Look<'_>, view: &MetadataView) {
    // Two lines without a gap, centred on the tile
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(TITLE_TOP);
    let palette = look.theme.palette();
    let name = RichText::new(&view.name)
        .font(fonts::font(13.0, 500))
        .color(palette.text)
        .line_height(Some(18.0));
    render_node(ui, "s-md-name", &view.name, name);
    // 11 px: the old picture draws this line 6.6 px a character
    let path = RichText::new(&view.path)
        .monospace()
        .size(11.0)
        .color(palette.text_secondary)
        .line_height(Some(16.0));
    render_node(ui, "s-md-path", &view.path, path);
}

/// One button of the header: small, with its glyph.
fn get_button<'a>(
    id: &'a str,
    label: &'a str,
    icon: Icon,
    variant: ButtonVariant,
    enabled: bool,
) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon: Some(icon),
        hint: None,
        variant,
        active: false,
        enabled,
        height: BUTTON,
    }
}

/// The file tile and name at the left; Open, Copy all and Strip at the right.
fn render_header(ui: &mut Ui, look: Look<'_>, view: &MetadataView, out: &mut Vec<MetadataAction>) {
    let words = ["metadata-open", "metadata-copy-all", "metadata-strip"].map(|key| look.i18n.tr(key));
    // The three buttons, in reading order
    let open = get_button(
        "s-md-open",
        &words[0],
        Icon::FolderOpen,
        ButtonVariant::Default,
        true,
    );
    let copy = get_button(
        "s-md-copy",
        &words[1],
        Icon::Copy,
        ButtonVariant::Default,
        view.has_rows,
    );
    let strip = get_button(
        "s-md-strip",
        &words[2],
        Icon::Eraser,
        ButtonVariant::Danger,
        view.can_strip,
    );
    let buttons = [
        (open, MetadataAction::Open),
        (copy, MetadataAction::CopyAll),
        (strip, MetadataAction::AskStrip),
    ];
    // The buttons keep the right edge; the file's name takes what is left of it
    let taken: f32 = buttons
        .iter()
        .map(|(spec, _)| measure_button_ex(ui, spec) + GAP)
        .sum();
    let width = ui.available_width();
    let row = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(vec2(width, TILE), row, |ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        icon_tile(ui, look.theme, Icon::FileSearch, TILE);
        let room = (width - TILE - GAP - taken).max(0.0);
        ui.allocate_ui_with_layout(vec2(room, TILE), Layout::top_down(Align::Min), |ui| {
            ui.set_width(room);
            render_title(ui, look, view);
        });
        render_buttons(ui, look, out, buttons);
    });
}

/// Each button reports its own action.
fn render_buttons(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<MetadataAction>,
    buttons: [(ButtonSpec<'_>, MetadataAction); 3],
) {
    // In reading order
    for (spec, action) in buttons {
        let clicked = button_ex(ui, look.theme, &spec).clicked();
        out.extend(clicked.then_some(action));
    }
}

/// The heading, the count and the notice; the search box at the right.
fn render_filter(ui: &mut Ui, look: Look<'_>, view: &MetadataView, out: &mut Vec<MetadataAction>) {
    let width = ui.available_width();
    let row = Layout::left_to_right(Align::Center);
    // The row is as high as the search box, everything centred in it
    ui.allocate_ui_with_layout(vec2(width, FIELD), row, |ui| {
        ui.spacing_mut().item_spacing.x = HEAD_GAP;
        let heading = look.i18n.tr("metadata-heading");
        render_heading(ui, look, "s-md-heading", &heading);
        badge(ui, look.theme, "s-md-count", &view.count);
        let ink = look.theme.palette().text_secondary;
        let notice = RichText::new(&view.notice).size(12.0).color(ink);
        render_node(ui, "s-md-notice", &view.notice, notice);
        let right = Layout::right_to_left(Align::Center);
        ui.with_layout(right, |ui| render_search(ui, look, view, out));
    });
}

/// The search box, off while there is nothing to search.
fn render_search(ui: &mut Ui, look: Look<'_>, view: &MetadataView, out: &mut Vec<MetadataAction>) {
    let hint = look.i18n.tr("metadata-search");
    let field = FieldLook {
        id: "s-md-search",
        label: "metadata-search",
        hint: &hint,
        enabled: view.has_rows,
        width: SEARCH,
    };
    render_field(ui, look, out, &field, &view.search, MetadataAction::Search);
}

/// One value: a link for a URL, text otherwise.
fn render_value(ui: &mut Ui, look: Look<'_>, row: &RowView) {
    let id = format!("s-md-value-{}", row.index);
    // Only a whole URL becomes a link
    match row.is_link {
        true => render_link(ui, &id, &row.value),
        false => render_plain(ui, look, &id, &row.value),
    }
}

/// A value as text, breaking anywhere to fit (`word-break: break-all`).
fn render_plain(ui: &mut Ui, look: Look<'_>, id: &str, text: &str) {
    // A job, so that a long word may break
    let format = egui::TextFormat {
        font_id: egui::FontId::proportional(13.0),
        color: look.theme.palette().text,
        ..egui::TextFormat::default()
    };
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.break_anywhere = true;
    let label = ui.add(egui::Label::new(job).wrap());
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A value that is a link.
fn render_link(ui: &mut Ui, id: &str, url: &str) {
    let link = ui.hyperlink_to(url, url);
    a11y::annotate(ui.ctx(), &link, id);
    a11y::set_label(ui.ctx(), &link, url);
}

/// The tag of a row, in its column.
fn render_tag(ui: &mut Ui, look: Look<'_>, row: &RowView) {
    ui.set_width(TAG_WIDTH);
    let ink = look.theme.palette().text_secondary;
    let words = RichText::new(&row.tag).color(ink);
    render_node(ui, &format!("s-md-row-{}", row.index), &row.tag, words);
}

/// One row: the tag and its value.
fn render_row(ui: &mut Ui, look: Look<'_>, row: &RowView) {
    // The tag column keeps its width, the value starts at its top
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = KV_GAP.0;
        let column = Layout::top_down(Align::Min);
        ui.allocate_ui_with_layout(vec2(TAG_WIDTH, 0.0), column, |ui| render_tag(ui, look, row));
        render_value(ui, look, row);
    });
}

/// The name of a group and how many rows it holds.
fn render_group_head(ui: &mut Ui, look: Look<'_>, id: &str, group: &GroupView) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = HEAD_GAP;
        render_heading(ui, look, id, &group.name);
        badge(ui, look.theme, &format!("{id}-count"), &group.count.to_string());
    });
}

/// One group: its card with the heading and the rows.
fn render_group(ui: &mut Ui, look: Look<'_>, group: &GroupView) {
    let id = format!("s-md-group-{}", group.slug);
    card(ui, look.theme, |ui| {
        // The card is as wide as the window, its rows as high as their text
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = KV_GAP.1;
        ui.spacing_mut().interact_size.y = 0.0;
        render_group_head(ui, look, &id, group);
        ui.add_space(HEAD_SPACE);
        // Every row of the group
        for row in &group.rows {
            render_row(ui, look, row);
        }
    });
}

/// The group cards, scrolling.
fn render_groups(ui: &mut Ui, look: Look<'_>, view: &MetadataView) {
    let area = egui::ScrollArea::vertical().auto_shrink(false);
    area.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        // One card per group
        for group in &view.groups {
            render_group(ui, look, group);
        }
    });
}

/// Why there are no rows, in the middle of the space they would take.
fn render_empty(ui: &mut Ui, look: Look<'_>, view: &MetadataView) {
    // The block is lower without its second line
    let height = match view.hint.is_empty() {
        true => EMPTY.0,
        false => EMPTY.1,
    };
    ui.add_space((ui.available_height() - height).max(0.0) / 2.0);
    let ids = ("s-md-message", "s-md-message-hint");
    let text = (view.message.as_str(), view.hint.as_str());
    empty_block_hinted(ui, look.theme, ids, Icon::FileSearch, text);
}

/// The rows, or the block that replaces them.
fn render_body(ui: &mut Ui, look: Look<'_>, view: &MetadataView) {
    // A message means there are no rows to draw
    match view.message.is_empty() {
        true => render_groups(ui, look, view),
        false => render_empty(ui, look, view),
    }
}

/// The question before stripping.
fn render_confirm(ui: &Ui, look: Look<'_>, out: &mut Vec<MetadataAction>) {
    // The steps below run in order in `render_confirm`
    let cancel = look.i18n.tr("metadata-cancel");
    let strip = look.i18n.tr("metadata-strip-button");
    // `metadata-window.tsx:145`: 480 wide, a warning tile, Cancel then the **danger** Strip, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: "s-md-confirm-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "s-md-confirm-strip",
            label: &strip,
            variant: ButtonVariant::Danger,
            icon: None,
        },
    ];
    let title = look.i18n.tr("metadata-confirm-title");
    let message = look.i18n.tr("metadata-confirm-text");
    let spec = ConfirmSpec {
        id: "s-md-confirm",
        title: &title,
        message: &message,
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 480.0,
        size: 13.0,
        muted: false,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    let answer = confirm_dialog(ui.ctx(), look.theme, &spec);
    out.extend(answer.map(answer_action));
}

/// The action of a dialog button (1 is Strip).
fn answer_action(button: usize) -> MetadataAction {
    // Only the Strip button strips
    match button {
        1 => MetadataAction::ConfirmStrip,
        _ => MetadataAction::CancelStrip,
    }
}

/// Draws the whole window and returns what the user asked for.
pub fn show_metadata(ui: &mut Ui, look: Look<'_>, view: &MetadataView) -> Vec<MetadataAction> {
    let mut out = Vec::new();
    egui::Frame::new().inner_margin(PAD).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        render_header(ui, look, view, &mut out);
        render_filter(ui, look, view, &mut out);
        render_body(ui, look, view);
    });
    // The question floats above the window while it is open
    if view.confirm {
        render_confirm(ui, look, &mut out);
    }
    out
}
