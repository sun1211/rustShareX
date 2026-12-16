//! Draws the custom uploader window (S-CU-01): the library on the left, the editor of the selected uploader on the right and the
//! status bar under both. Every `if` and `match` arm below is one `render_*` call; the rules are in `custom_logic`.
//!
//! Original: `CustomUploaderSettingsWindow.axaml`. Ported from: `$TS custom-uploader-settings.tsx` (`CustomUploaderSettings`,
//! `renderLibraryList`, `renderEditor`, `renderEditorHeader`).

use super::custom_logic::{count_text, empty_text, row_label, status_text, wid};
use super::custom_model::{Action, Draw, Local, Section};
use super::custom_overlays::render_overlays;
use super::custom_sections::render_section;
use crate::custom::Summary;
use egui::{Align, Align2, Frame, Layout, Margin, Pos2, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts::{font, weight_family};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, ICON_MD, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, IconButtonSpec, TabSpec, TextFieldSpec, TextKind, badge, button_ex,
    empty_block, icon_button_sized, list_row_surface, measure_badge, status_bar_with, tabs, text_field_icon,
};

/// Width of the library pane, in points.
const LIBRARY_W: f32 = 300.0;

/// Padding of the library pane (`.shell > .nav { padding: 12px }`).
const NAV_PAD: i8 = 12;

/// Space between the blocks of the library pane (`.shell > .nav { gap: 10px }`).
const NAV_GAP: f32 = 10.0;

/// Height kept under the list for the two rows of footer buttons with the gaps before them.
const FOOTER_H: f32 = 2.0 * (NAV_GAP + H_SM);

/// Padding of the editor page (`.shell > .page { padding: 20px 24px 28px }`).
const PAGE_MARGIN: Margin = Margin {
    left: 24,
    right: 24,
    top: 20,
    bottom: 28,
};

/// Space between the header, the tabs and the cards (the window's `.page { gap: 12px }`).
const PAGE_GAP: f32 = 12.0;

/// The line of the editor's title (`.title`).
const TITLE_LINE: f32 = 24.0;
/// The line of the host under it (`.small`).
const HOST_LINE: f32 = 16.0;

/// Height of the status bar (`.statusbar`).
const STATUS_H: f32 = 32.0;

/// Height of a library row: two text lines and the padding (`.li` with a `.s` line).
const ITEM_H: f32 = 48.0;

/// Draws the whole window body and returns what the user did.
pub fn show_custom(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // The screen root of S-CU-01, so a test can tell the window is drawn
    a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, "s-cu-01");
    let mut actions = Vec::new();
    // The status bar goes first: a bottom panel has to exist before the panels that fill what is left
    egui::Panel::bottom("cu-status")
        .exact_size(STATUS_H)
        .frame(Frame::NONE)
        .show_separator_line(false)
        .show(ui, |ui| render_status(ui, draw));
    let side = Frame::new()
        .fill(draw.theme.palette().bg_panel)
        .inner_margin(NAV_PAD);
    egui::Panel::left("cu-library")
        .exact_size(LIBRARY_W)
        .frame(side)
        .show(ui, |ui| actions.extend(render_library(ui, draw, local)));
    egui::CentralPanel::default()
        .frame(Frame::NONE.inner_margin(PAGE_MARGIN))
        .show(ui, |ui| actions.extend(render_editor_area(ui, draw, local)));
    actions.extend(render_overlays(&ui.ctx().clone(), draw, local));
    actions
}

/// The status bar: a green check mark and the line.
fn render_status(ui: &mut Ui, draw: &Draw<'_>) {
    let text = status_text(draw.i18n, draw.status);
    // The check mark is green, the words the bar's secondary text
    status_bar_with(ui, draw.theme, (&wid(&["status"]), &text), |row| {
        let p = draw.theme.palette();
        row.add(Icon::CircleCheck.image(ICON_MD).tint(p.success));
        row.label(RichText::new(&text).size(12.0).color(p.text_secondary));
    });
}

// ---- Library ----

/// The pane: header, search, New and Import, the list and the footer.
fn render_library(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Top to bottom: header, search, New and Import, the list, the footer buttons
    let mut actions = Vec::new();
    ui.spacing_mut().item_spacing.y = NAV_GAP;
    actions.extend(render_library_head(ui, draw));
    render_search(ui, draw, local);
    actions.extend(render_library_tools(ui, draw));
    actions.extend(render_library_list(ui, draw));
    actions.extend(render_library_footer(ui, draw));
    actions
}

/// "Uploader library" at the left, the guide button at the right and the count pill midway (`.h.between`).
fn render_library_head(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let size = Vec2::new(ui.available_width(), H_SM);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let title = render_library_title(ui, draw, row);
    // The button is laid out from the right, the pill then goes between it and the heading
    let mut end = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    let guide = render_guide(&mut end, draw);
    render_count(ui, draw, row, (title.right(), end.min_rect().left()));
    guide
}

/// The heading of the pane; returns where it was drawn.
fn render_library_title(ui: &mut Ui, draw: &Draw<'_>, row: Rect) -> Rect {
    let mut start = ui.new_child(
        UiBuilder::new()
            .max_rect(row)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // `.heading`: 15 px, 600
    let words = RichText::new(draw.i18n.tr("cu-library"))
        .size(15.0)
        .family(weight_family(600))
        .color(draw.theme.palette().text);
    let title = start.label(words);
    a11y::annotate(start.ctx(), &title, &wid(&["library"]));
    title.rect
}

/// The help button that opens the guide.
fn render_guide(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let spec = IconButtonSpec {
        id: &wid(&["guide"]),
        icon: Icon::CircleHelp,
        label: &draw.i18n.tr("cu-guide"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: true,
    };
    let pressed = icon_button_sized(ui, draw.theme, &spec, H_SM).clicked();
    pressed.then_some(Action::Guide)
}

/// "12 uploaders", or "3 of 12" while the search filters, centred in what the heading and the button leave of the row.
fn render_count(ui: &mut Ui, draw: &Draw<'_>, row: Rect, (from, to): (f32, f32)) {
    let text = count_text(
        draw.i18n,
        draw.library.items.len(),
        draw.shown.len(),
        draw.filtered,
    );
    let width = measure_badge(ui, &text);
    // Centred between the heading and the button, on the row's middle line
    let left = (from + to - width) / 2.0;
    let at = Rect::from_min_size(Pos2::new(left, row.center().y - 11.0), Vec2::new(width, 22.0));
    let mut middle = ui.new_child(UiBuilder::new().max_rect(at));
    badge(&mut middle, draw.theme, &wid(&["count"]), &text);
}

/// The search box with its magnifier.
fn render_search(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) {
    let label = draw.i18n.tr("cu-search");
    text_field_icon(
        ui,
        draw.theme,
        &TextFieldSpec {
            id: &wid(&["search"]),
            label: &label,
            hint: &label,
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        },
        Icon::Search,
        &mut local.search,
    );
}

/// New and Import.
fn render_library_tools(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    render_button_row(ui, 6.0, |ui| {
        // New is the main action of the pane
        let new = render_tool(
            ui,
            draw,
            "new",
            "cu-new",
            (Some(Icon::Plus), ButtonVariant::Primary),
            true,
        );
        let style = (Some(Icon::Download), ButtonVariant::Default);
        let import = render_tool(ui, draw, "import", "cu-import", style, true);
        let mut actions = Vec::new();
        actions.extend(new.then_some(Action::New));
        actions.extend(import.then_some(Action::Import));
        actions
    })
}

/// A row of small buttons, `gap` apart, as high as they are.
fn render_button_row<R>(ui: &mut Ui, gap: f32, add_buttons: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = H_SM;
        ui.spacing_mut().item_spacing.x = gap;
        ui.horizontal(add_buttons).inner
    })
    .inner
}

/// A small button of the pane; true when pressed.
fn render_tool(
    ui: &mut Ui,
    draw: &Draw<'_>,
    name: &str,
    label_key: &str,
    (icon, variant): (Option<Icon>, ButtonVariant),
    enabled: bool,
) -> bool {
    let spec = ButtonSpec {
        id: &wid(&[name]),
        label: &draw.i18n.tr(label_key),
        icon,
        hint: None,
        variant,
        active: false,
        enabled,
        height: H_SM,
    };
    button_ex(ui, draw.theme, &spec).clicked()
}

/// The framed list of uploaders, filling the pane down to the footer; the empty hint when nothing is listed.
fn render_library_list(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let p = draw.theme.palette();
    let height = (ui.available_height() - FOOTER_H).max(120.0);
    let frame = Frame::new()
        .fill(p.bg_inset)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_SM)
        .inner_margin(4);
    frame
        .show(ui, |ui| {
            // The frame's own height: the given one less its padding and border
            let inner = height - 10.0;
            egui::ScrollArea::vertical()
                .max_height(inner)
                .auto_shrink(false)
                .show(ui, |ui| render_items_or_hint(ui, draw))
                .inner
        })
        .inner
}

/// The rows, or the reason there are none.
fn render_items_or_hint(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    // Nothing to list: say why
    if draw.shown.is_empty() {
        return render_empty(ui, draw);
    }
    render_items(ui, draw)
}

/// "Create a custom uploader or import an .sxcu file." / "No uploaders match this search."
fn render_empty(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    empty_block(
        ui,
        draw.theme,
        &wid(&["empty"]),
        Icon::Braces,
        &empty_text(draw.i18n, !draw.library.items.is_empty()),
        "",
    );
    None
}

/// One row per uploader the search lets through; returns the pick.
fn render_items(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    ui.scope(|ui| {
        // Rows are 1 px apart (`.list { gap: 1px }`)
        ui.spacing_mut().item_spacing.y = 1.0;
        // Every row is drawn; at most one of them is clicked in a frame
        let picks: Vec<Action> = draw
            .shown
            .iter()
            .filter_map(|summary| render_item(ui, draw, summary))
            .collect();
        picks.into_iter().next()
    })
    .inner
}

/// One uploader: the braces glyph, its name over its host, and the accent bar while it is on show.
fn render_item(ui: &mut Ui, draw: &Draw<'_>, summary: &Summary) -> Option<Action> {
    let p = draw.theme.palette();
    let id = wid(&["item", &summary.index.to_string()]);
    let selected = Some(summary.index) == draw.effective;
    let label = row_label(summary);
    let (row, rect) = list_row_surface(ui, draw.theme, (&id, &label), selected, ITEM_H);
    // The braces glyph on the row's middle line
    let glyph = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(ICON_MD),
    );
    Icon::Braces
        .image(ICON_MD)
        .tint(p.text_tertiary)
        .paint_at(ui, glyph);
    // The two lines are painted, cut at the row's edge
    let painter = ui
        .painter()
        .with_clip_rect(rect.shrink(4.0).intersect(ui.clip_rect()));
    let left = rect.left() + 36.0;
    let at = Align2::LEFT_CENTER;
    let name = Pos2::new(left, rect.top() + 15.0);
    painter.text(name, at, &summary.title, font(13.0, 400), p.text);
    let host = Pos2::new(left, rect.top() + 33.0);
    painter.text(host, at, &summary.host, font(12.0, 400), p.text_secondary);
    row.clicked().then_some(Action::Select(summary.index))
}

/// Duplicate, Export and Remove of the selected uploader, then Export all and Clear all.
fn render_library_footer(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    actions.extend(render_selection_tools(ui, draw));
    actions.extend(render_bulk_tools(ui, draw));
    actions
}

/// The three icon buttons that work on the selected uploader.
fn render_selection_tools(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    render_button_row(ui, 4.0, |ui| {
        let has_pick = draw.effective.is_some();
        let duplicate = render_icon_tool(ui, draw, "duplicate", Icon::Copy, "cu-duplicate", has_pick);
        // Export always works: it says why when nothing is selected
        let export = render_icon_tool(ui, draw, "export", Icon::Upload, "cu-export", true);
        let remove = render_icon_tool(ui, draw, "remove", Icon::Trash2, "cu-remove", has_pick);
        let mut actions = Vec::new();
        actions.extend(duplicate.then_some(Action::Duplicate));
        actions.extend(export.then_some(Action::ExportSelected));
        actions.extend(remove.then_some(Action::Remove));
        actions
    })
}

/// An icon button of the footer; true when pressed.
fn render_icon_tool(
    ui: &mut Ui,
    draw: &Draw<'_>,
    name: &str,
    icon: Icon,
    label_key: &str,
    enabled: bool,
) -> bool {
    let spec = IconButtonSpec {
        id: &wid(&[name]),
        icon,
        label: &draw.i18n.tr(label_key),
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
    };
    icon_button_sized(ui, draw.theme, &spec, H_SM).clicked()
}

/// Export all and Clear all (Clear all needs something to clear).
fn render_bulk_tools(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // Clear all needs something to clear; Export all always asks (an empty export writes nothing)
    render_button_row(ui, 6.0, |ui| {
        let has_any = !draw.library.items.is_empty();
        let plain = (None, ButtonVariant::Default);
        let export_all = render_tool(ui, draw, "export-all", "cu-export-all", plain, true);
        let danger = (None, ButtonVariant::Danger);
        let clear = render_tool(ui, draw, "clear", "cu-clear-all", danger, has_any);
        let mut actions = Vec::new();
        actions.extend(export_all.then_some(Action::ExportAll));
        actions.extend(clear.then_some(Action::ClearAsk));
        actions
    })
}

// ---- Editor ----

/// The editor of the selected uploader, or the hint to select one.
fn render_editor_area(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Nothing to edit: the original's hint
    if draw.item.is_none() {
        return render_select_hint(ui, draw);
    }
    render_editor(ui, draw, local)
}

/// "Select an uploader to edit".
fn render_select_hint(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    empty_block(
        ui,
        draw.theme,
        &wid(&["select", "hint"]),
        Icon::Braces,
        &draw.i18n.tr("cu-select-to-edit"),
        "",
    );
    Vec::new()
}

/// The header, the tabs and the tab on show.
fn render_editor(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Header and tabs stay put, the tab on show scrolls
    let mut actions = Vec::new();
    ui.spacing_mut().item_spacing.y = PAGE_GAP;
    render_editor_header(ui, draw);
    actions.extend(render_tabs(ui, draw, local.section));
    let section = local.section;
    actions.extend(
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| render_section(ui, draw, local, section))
            .inner,
    );
    actions
}

/// The braces glyph, then the title over the host of the uploader on show (`.h.g10`).
fn render_editor_header(ui: &mut Ui, draw: &Draw<'_>) {
    let (title, host) = header_texts(draw);
    let size = Vec2::new(ui.available_width(), TITLE_LINE + HOST_LINE);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    // The 20 px glyph on the middle line of the two lines
    let glyph = Rect::from_center_size(Pos2::new(rect.left() + 10.0, rect.center().y), Vec2::splat(20.0));
    Icon::Braces
        .image(20.0)
        .tint(draw.theme.accent.start)
        .paint_at(ui, glyph);
    // The texts start a 10 px gap after the glyph, with no space between the lines
    let texts = Rect::from_min_max(Pos2::new(rect.left() + 30.0, rect.top()), rect.max);
    let mut column = ui.new_child(UiBuilder::new().max_rect(texts));
    column.spacing_mut().item_spacing.y = 0.0;
    let p = draw.theme.palette();
    let line = column.label(
        RichText::new(title)
            .size(18.0)
            .family(weight_family(600))
            .line_height(Some(TITLE_LINE))
            .color(p.text),
    );
    a11y::annotate(column.ctx(), &line, &wid(&["editor", "title"]));
    let small = RichText::new(host)
        .size(12.0)
        .line_height(Some(HOST_LINE))
        .color(p.text_secondary);
    let host_line = column.label(small);
    a11y::annotate(column.ctx(), &host_line, &wid(&["editor", "host"]));
}

/// The title and the host of the uploader on show.
fn header_texts(draw: &Draw<'_>) -> (String, String) {
    draw.summary
        .map(|s| (s.title.clone(), s.host.clone()))
        .unwrap_or_default()
}

/// The Overview / Request / Body / Response / Test tabs; returns the tab the user chose.
fn render_tabs(ui: &mut Ui, draw: &Draw<'_>, section: Section) -> Option<Action> {
    // One tab per section; the response names the one the user chose
    let ids: Vec<String> = Section::ALL.iter().map(|s| wid(&["tab", s.key()])).collect();
    let labels: Vec<String> = Section::ALL.iter().map(|s| draw.i18n.tr(s.label())).collect();
    let specs: Vec<TabSpec<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| TabSpec {
            id,
            label,
            enabled: true,
        })
        .collect();
    let mut at = section.index();
    let changed = tabs(
        ui,
        draw.theme,
        &wid(&["tab"]),
        &draw.i18n.tr("cu-sections"),
        &specs,
        &mut at,
    );
    tab_action(changed, at)
}

/// The action of a tab choice, when the tabs changed.
fn tab_action(changed: bool, at: usize) -> Option<Action> {
    // Nothing changed: the tab stays
    if !changed {
        return None;
    }
    Section::ALL.get(at).map(|s| Action::Section(*s))
}
