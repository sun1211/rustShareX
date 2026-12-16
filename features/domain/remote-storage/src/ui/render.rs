//! Drawing of the browser window. Each function draws one part and returns what the user did this frame; the decisions live
//! in `logic`, so every branch here is one `render_*` call.
//!
//! Original: `RemoteStorageBrowserWindow.axaml`. Ported from: `$TS packages/ui-dom/src/tools/remote-storage/*.tsx`.

use super::logic::{Action, Status, date_text, get_item_icon, is_enabled};
use crate::model::{BrowserColumn, RemoteItem, format_size};
use crate::service::ProviderInfo;
use egui::{Align, Color32, Layout, Margin, Rect, RichText, Sense, Ui, UiBuilder, Vec2};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ConfirmButton, ConfirmSpec, IconButtonSpec, MenuEntry, MenuItem, MenuKind,
    OverlayCardSpec, SelectOption, SelectSpec, TextFieldSpec, TextKind, TileTone, button, button_ex,
    confirm_dialog, context_menu, empty_block, icon_button_sized, overlay_card, select, text_field,
    text_field_icon, text_field_mono,
};

/// The height of a row (`.table td`) without the line under it.
const ROW_HEIGHT: f32 = 32.0;
/// The share of the width where the size column starts.
const SIZE_AT: f32 = 0.303;
/// The share of the width where the date column starts.
const MODIFIED_AT: f32 = 0.535;
/// The padding of a column (`.table th, td`).
const CELL_PAD: f32 = 12.0;
/// The height of a toolbar button (`.btn.sm`).
const TOOL_H: f32 = 28.0;
/// The space between two controls of a toolbar.
const TOOL_GAP: f32 = 4.0;
/// The padding of a toolbar (`.toolbar { padding: 6px 10px }`).
const BAR_PAD: Margin = Margin::symmetric(10, 6);
/// The width of the provider box (`.select.w-md`) and of the search box.
const PROVIDER_W: f32 = 170.0;
/// The width of the search box.
const SEARCH_W: f32 = 240.0;
/// The height of the status bar, the line over it included.
pub const STATUS_H: f32 = 32.0;

/// What a frame of any part reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// The id of a widget: `s-rs-<parts…>`.
fn wid(parts: &[&str]) -> String {
    let mut all = vec!["rs"];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// The folder text of the location row: the root shows a slash.
fn get_location(path: &str) -> &str {
    // An empty path is the server root
    if path.is_empty() { "/" } else { path }
}

/// Up works when there is a parent and no call is running.
fn is_up_enabled(can_up: bool, busy: bool) -> bool {
    can_up && !busy
}

/// A footer button: `(label key, primary)`; true when pressed.
fn press_with(ui: &mut Ui, draw: &Draw<'_>, parts: &[&str], (key, primary): (&str, bool)) -> bool {
    button(
        ui,
        draw.theme,
        &wid(parts),
        &draw.i18n.tr(key),
        ButtonVariant::Default,
        primary,
        true,
    )
    .clicked()
}

/// What the top rows asked for.
#[derive(Default)]
pub struct TopEvents {
    /// The index of the provider picked.
    pub provider: Option<usize>,
    /// Create folder or Upload.
    pub action: Option<Action>,
    /// Up.
    pub up: bool,
    /// Refresh.
    pub refresh: bool,
    /// The search text changed.
    pub searched: bool,
}

/// A band of the toolbar colour with a 1 px line under it (`.toolbar`).
fn bar<R>(ui: &mut Ui, draw: &Draw<'_>, margin: Margin, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = draw.theme.palette();
    // The fill and padding first, the line after the frame
    let inner = egui::Frame::new()
        .fill(p.bg_toolbar)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner;
    render_line(ui, draw);
    inner
}

/// A 1 px line across.
fn render_line(ui: &mut Ui, draw: &Draw<'_>) {
    render_line_in(ui, draw.theme.palette().border);
}

/// A 1 px line across in `color`.
fn render_line_in(ui: &mut Ui, color: Color32) {
    let (line, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(line, 0.0, color);
}

/// A small button with a glyph; true when pressed.
fn press_tool(ui: &mut Ui, draw: &Draw<'_>, (part, key, icon): (&str, &str, Icon), enabled: bool) -> bool {
    let (id, label) = (wid(&[part]), draw.i18n.tr(key));
    let spec = ButtonSpec {
        id: &id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: TOOL_H,
    };
    button_ex(ui, draw.theme, &spec).clicked()
}

/// The provider row: its label over the box, and the two buttons at the right.
pub fn render_provider_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    providers: &[ProviderInfo],
    current: usize,
    busy: bool,
    events: &mut TopEvents,
) {
    bar(ui, draw, BAR_PAD, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TOOL_GAP;
            ui.vertical(|ui| render_provider(ui, draw, providers, (current, busy), events));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // The upload button sits at the right of the toolbar
                if press_tool(ui, draw, ("upload", "rs-upload", Icon::Upload), !busy) {
                    events.action = Some(Action::Upload);
                }
                // Create folder comes next to it
                if press_tool(ui, draw, ("create", "rs-create-folder", Icon::FolderPlus), !busy) {
                    events.action = Some(Action::CreateFolder);
                }
            });
        });
    });
}

/// The "Provider" label over the box of the accounts.
fn render_provider(
    ui: &mut Ui,
    draw: &Draw<'_>,
    providers: &[ProviderInfo],
    (current, busy): (usize, bool),
    events: &mut TopEvents,
) {
    // Label and box are one field: 6 px apart, the label on an 18 px line
    ui.spacing_mut().item_spacing.y = 6.0;
    let options: Vec<SelectOption<'_>> = providers
        .iter()
        .map(|p| SelectOption {
            label: &p.label,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("rs-provider");
    ui.label(
        RichText::new(label.clone())
            .font(sx_ui_kit::fonts::font(13.0, 500))
            .color(draw.theme.palette().text)
            .line_height(Some(18.0)),
    );
    let spec = SelectSpec {
        id: &wid(&["provider"]),
        label: &label,
        options: &options,
        placeholder: &label,
        // The combo is disabled while a call runs
        enabled: !busy && !providers.is_empty(),
        width: PROVIDER_W,
    };
    let mut index = Some(current);
    // A pick of another provider is reported by its index
    if select(ui, draw.theme, &spec, &mut index).changed() {
        events.provider = index;
    }
}

/// The location row: the path over Up, Refresh and the search box.
pub fn render_location_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    path: &str,
    can_up: bool,
    busy: bool,
    search: &mut String,
    events: &mut TopEvents,
) {
    bar(ui, draw, BAR_PAD, |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(TOOL_GAP);
        // The path on its own row, the controls under it
        render_location(ui, draw, path);
        ui.horizontal(|ui| {
            events.up = press_icon(
                ui,
                draw,
                ("up", "rs-up", Icon::ArrowUp),
                is_up_enabled(can_up, busy),
            );
            events.refresh = press_icon(ui, draw, ("refresh", "rs-refresh", Icon::RefreshCw), !busy);
            let label = draw.i18n.tr("rs-search");
            let spec = TextFieldSpec {
                id: &wid(&["search"]),
                label: &label,
                hint: &label,
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: SEARCH_W,
            };
            events.searched = text_field_icon(ui, draw.theme, &spec, Icon::Search, search).changed();
        });
    });
}

/// The folder shown, in a box that cannot be edited.
fn render_location(ui: &mut Ui, draw: &Draw<'_>, path: &str) {
    let label = draw.i18n.tr("rs-location");
    // The box edits a copy, and it is disabled: the folder is chosen in the list
    let mut shown = get_location(path).to_owned();
    let spec = TextFieldSpec {
        id: &wid(&["location"]),
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: false,
        width: ui.available_width(),
    };
    text_field_mono(ui, draw.theme, &spec, &mut shown);
}

/// A square button that is a glyph only; true when pressed.
fn press_icon(ui: &mut Ui, draw: &Draw<'_>, (part, key, icon): (&str, &str, Icon), enabled: bool) -> bool {
    let (id, label) = (wid(&[part]), draw.i18n.tr(key));
    let spec = IconButtonSpec {
        id: &id,
        icon,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
    };
    icon_button_sized(ui, draw.theme, &spec, TOOL_H).clicked()
}

/// The column of `row` from `from` to `to` (shares of its width), its padding taken off.
fn get_cell(row: Rect, from: f32, to: f32) -> Rect {
    Rect::from_min_max(
        egui::pos2(row.left() + row.width() * from + CELL_PAD, row.top()),
        egui::pos2(row.left() + row.width() * to, row.bottom()),
    )
}

/// The column headers as chips; the clicked column, if any.
pub fn render_header(ui: &mut Ui, draw: &Draw<'_>, sort: (BrowserColumn, bool)) -> Option<BrowserColumn> {
    let mut clicked = None;
    let width = ui.available_width();
    let fill = draw.theme.palette().bg_panel;
    egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(0, 8))
        .show(ui, |ui| {
            let (row, _) = ui.allocate_exact_size(Vec2::new(width, TOOL_H), Sense::hover());
            // One chip per column, with the direction arrow on the sorted one
            for (column, part, key, from, to) in [
                (BrowserColumn::Name, "name", "rs-col-name", 0.0, SIZE_AT),
                (BrowserColumn::Size, "size", "rs-col-size", SIZE_AT, MODIFIED_AT),
                (
                    BrowserColumn::Modified,
                    "modified",
                    "rs-col-modified",
                    MODIFIED_AT,
                    1.0,
                ),
            ] {
                let text = format!("{}{}", draw.i18n.tr(key), get_sort_mark(column, sort));
                let mut cell = ui.new_child(
                    UiBuilder::new()
                        .max_rect(get_cell(row, from, to))
                        .layout(Layout::left_to_right(Align::Center)),
                );
                // A click on a header reports the column
                if render_chip(&mut cell, draw, part, &text) {
                    clicked = Some(column);
                }
            }
        });
    render_line(ui, draw);
    clicked
}

/// The arrow after the header of the sorted column (`$TS` `getSortMark`).
fn get_sort_mark(column: BrowserColumn, sort: (BrowserColumn, bool)) -> &'static str {
    // Only the sorted column shows its direction
    match (sort.0 == column, sort.1) {
        (false, _) => "",
        (true, true) => " ▲",
        (true, false) => " ▼",
    }
}

/// One header chip (`.btn.transparent.sm`); true when pressed.
fn render_chip(ui: &mut Ui, draw: &Draw<'_>, part: &str, text: &str) -> bool {
    let id = wid(&["col", part]);
    let spec = ButtonSpec {
        id: &id,
        label: text,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: TOOL_H,
    };
    button_ex(ui, draw.theme, &spec).clicked()
}

/// What the rows asked for.
#[derive(Default)]
pub struct RowEvents {
    /// A click on a row.
    pub clicked: Option<usize>,
    /// A double click.
    pub opened: Option<usize>,
    /// A right click, which selects the row first.
    pub secondary: Option<usize>,
    /// The menu entry that was picked.
    pub menu: Option<Action>,
}

/// One menu entry as the list draws it: the action, its translated text, its widget id and whether it works on the row.
pub type MenuLabel = (Action, String, String, bool);

/// The menu entries with the translated text.
fn menu_entries<'a>(labels: &'a [MenuLabel]) -> (Vec<MenuEntry<'a>>, Vec<Option<Action>>) {
    let mut entries = Vec::new();
    let mut map = Vec::new();
    let mut last = None;
    // A divider goes between two groups
    for (action, label, id, enabled) in labels {
        // A new group starts after a divider
        if last.is_some_and(|g| g != action.group()) {
            entries.push(MenuEntry::Separator);
            map.push(None);
        }
        last = Some(action.group());
        entries.push(MenuEntry::Item(MenuItem {
            id,
            label,
            icon: None,
            shortcut: None,
            kind: MenuKind::Normal,
            // An entry the row cannot use (View on a text file) is listed but greyed out
            enabled: *enabled,
        }));
        map.push(Some(*action));
    }
    (entries, map)
}

/// The translated menu of one row (`None` is the empty area).
pub fn menu_labels(draw: &Draw<'_>, actions: &[Action], item: Option<&RemoteItem>) -> Vec<MenuLabel> {
    actions
        .iter()
        .map(|a| {
            (
                *a,
                draw.i18n.tr(a.label_key()),
                wid(&["act", a.id()]),
                is_enabled(*a, item),
            )
        })
        .collect()
}

/// The list of entries; `menu` gives the entries of a row (`None` is the empty area).
pub fn render_rows(
    ui: &mut Ui,
    draw: &Draw<'_>,
    items: &[RemoteItem],
    selected: Option<usize>,
    menu: &dyn Fn(Option<usize>) -> Vec<MenuLabel>,
) -> RowEvents {
    let mut events = RowEvents::default();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // One row per item, a line under each
            for (index, item) in items.iter().enumerate() {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
                let id = wid(&["row", &index.to_string()]);
                a11y::annotate(ui.ctx(), &response, &id);
                render_row(ui, draw, item, rect, selected == Some(index));
                // The line under a row is fainter than the one under the headers (`border 60 %`)
                render_line_in(ui, draw.theme.palette().border.gamma_multiply(0.6));
                // A click selects the row
                if response.clicked() {
                    events.clicked = Some(index);
                }
                // A double click opens a folder
                if response.double_clicked() {
                    events.opened = Some(index);
                }
                // A right click selects the row and opens its menu
                if response.secondary_clicked() {
                    events.secondary = Some(index);
                }
                let labels = menu(Some(index));
                let (entries, map) = menu_entries(&labels);
                let picked = context_menu(&response, draw.theme, &wid(&["menu"]), &entries);
                events.menu = events.menu.or(picked.and_then(|i| map.get(i).copied().flatten()));
            }
            // The empty area below the rows offers its own menu
            let rest = ui.allocate_response(
                Vec2::new(ui.available_width(), ui.available_height().max(1.0)),
                Sense::click(),
            );
            let labels = menu(None);
            let (entries, map) = menu_entries(&labels);
            let picked = context_menu(&rest, draw.theme, &wid(&["menu", "area"]), &entries);
            events.menu = events.menu.or(picked.and_then(|i| map.get(i).copied().flatten()));
        });
    events
}

/// The glyph, the name, the size and the date of one row.
fn render_row(ui: &mut Ui, draw: &Draw<'_>, item: &RemoteItem, rect: Rect, selected: bool) {
    let p = draw.theme.palette();
    // The selected row has its own background
    if selected {
        ui.painter().rect_filled(rect, 0.0, p.control_pressed);
    }
    let icon = get_item_icon(item);
    // Folders are in the accent colour, files muted
    let tint = match item.is_directory {
        true => draw.theme.accent.start,
        false => p.text_secondary,
    };
    let glyph = Rect::from_center_size(
        egui::pos2(rect.left() + CELL_PAD + 7.0, rect.center().y),
        Vec2::splat(14.0),
    );
    icon.image(14.0).tint(tint).paint_at(ui, glyph);
    let size = item.size.map(format_size).unwrap_or_default();
    // A folder has no size of its own
    let size = match item.is_directory {
        true => String::new(),
        false => size,
    };
    // The name starts after the glyph, the other two at their columns
    let mut name = get_cell(rect, 0.0, SIZE_AT);
    name.min.x += 20.0;
    render_cell(ui, name, &item.name);
    render_cell(ui, get_cell(rect, SIZE_AT, MODIFIED_AT), &size);
    render_cell(ui, get_cell(rect, MODIFIED_AT, 1.0), &date_text(item.modified_ms));
}

/// A text at the left of a cell, centred on the row. A selectable label would take the clicks meant for the row.
fn render_cell(ui: &mut Ui, cell: Rect, text: &str) {
    let mut inner = ui.new_child(
        UiBuilder::new()
            .max_rect(cell)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // Nothing is drawn for an empty text, so it is not in the accessibility tree either
    if !text.is_empty() {
        inner.add(egui::Label::new(text).selectable(false).truncate());
    }
}

/// The empty text of a folder with no entries, or no match.
pub fn render_empty(ui: &mut Ui, draw: &Draw<'_>, filtered: bool, no_providers: bool) {
    // Three texts: nothing set up, nothing matches, nothing inside
    let key = if no_providers {
        "rs-no-providers"
    } else if filtered {
        "rs-no-match"
    } else {
        "rs-empty"
    };
    empty_block(
        ui,
        draw.theme,
        &wid(&["empty"]),
        Icon::Folder,
        &draw.i18n.tr(key),
        "",
    );
}

/// The drop overlay while files hover over the window.
pub fn render_drop(ui: &mut Ui, draw: &Draw<'_>) {
    let rect = ui.max_rect();
    ui.painter()
        .rect_filled(rect, 4.0, draw.theme.palette().scrim_soft);
    ui.put(
        rect,
        egui::Label::new(RichText::new(draw.i18n.tr("rs-drop")).strong().size(16.0)),
    );
}

/// The status bar.
pub fn render_status(ui: &mut Ui, draw: &Draw<'_>, status: &Status) {
    // One text per status
    let text = match status {
        Status::Loading => draw.i18n.tr("rs-loading"),
        Status::Error(text) | Status::Note(text) => text.clone(),
        Status::Summary {
            files,
            folders,
            total,
        } => draw.i18n.tr_args(
            "rs-summary",
            &[
                ("files", MessageArg::Int(i64::try_from(*files).unwrap_or(0))),
                ("folders", MessageArg::Int(i64::try_from(*folders).unwrap_or(0))),
                ("total", MessageArg::Text(total.clone())),
            ],
            None,
        ),
    };
    // A failure is drawn in the error colour
    let color = if matches!(status, Status::Error(_)) {
        draw.theme.palette().error
    } else {
        draw.theme.palette().text_secondary
    };
    render_line(ui, draw);
    let fill = draw.theme.palette().bg_toolbar;
    egui::Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(14, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(text)
                    .size(12.0)
                    .color(color)
                    .line_height(Some(17.0)),
            );
        });
}

/// A prompt with one text box (`history/modals.tsx` `PromptModal`): 460 wide, the accent `pencil` tile with the title, the box, and
/// Cancel then the primary OK; `Some(true)` is OK, `Some(false)` cancel (Escape, a scrim press and the Cancel button too).
pub fn render_text_prompt(
    ui: &mut Ui,
    draw: &Draw<'_>,
    part: &str,
    title_key: &str,
    text: &mut String,
) -> Option<bool> {
    let title = draw.i18n.tr(title_key);
    let spec = OverlayCardSpec {
        id: &wid(&["prompt", part]),
        title: &title,
        width: 460.0,
        icon: Icon::Pencil,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: true,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_prompt_input(ui, draw, (part, &title), text),
        |ui, _| render_prompt_footer(ui, draw, part),
    );
    // Enter in the box confirms; otherwise the footer answers; dismissing the card cancels
    if outcome.body {
        Some(true)
    } else if outcome.foot.is_some() {
        outcome.foot
    } else {
        outcome.cancelled.then_some(false)
    }
}

/// The text box of the prompt; true when Enter ended the line edit.
fn render_prompt_input(ui: &mut Ui, draw: &Draw<'_>, (part, title): (&str, &str), text: &mut String) -> bool {
    let field = TextFieldSpec {
        id: &wid(&["prompt", part, "input"]),
        label: title,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: ui.available_width(),
    };
    let response = text_field(ui, draw.theme, &field, text);
    // Enter ends the line edit and takes its focus; this is read before the focus request below, which would give the
    // focus back at once and hide that the box lost it
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    // The box takes the focus on open
    response.request_focus();
    entered
}

/// The footer of the prompt: Cancel then the primary OK, laid out right to left; `Some(true)` for OK, `Some(false)` for Cancel.
fn render_prompt_footer(ui: &mut Ui, draw: &Draw<'_>, part: &str) -> Option<bool> {
    let mut answer = None;
    // The right-most button is added first
    if press_with(ui, draw, &["prompt", part, "ok"], ("rs-ok", true)) {
        answer = Some(true);
    }
    // Cancel keeps the folder as it was
    if press_with(ui, draw, &["prompt", part, "cancel"], ("rs-cancel", false)) {
        answer = Some(false);
    }
    answer
}

/// The delete question; `Some(true)` confirms.
pub fn render_delete_prompt(ui: &mut Ui, draw: &Draw<'_>, key: &str, name: &str) -> Option<bool> {
    // The question has a title, a message and two buttons
    let title = draw.i18n.tr("rs-delete-title");
    let message = draw
        .i18n
        .tr_args(key, &[("name", MessageArg::Text(name.to_owned()))], None);
    let confirm = draw.i18n.tr("rs-delete-confirm");
    let cancel = draw.i18n.tr("rs-cancel");
    // `PromptModal` without a text box (`history/modals.tsx`): 460 wide, the accent `pencil` tile, a muted message, Cancel then the
    // primary confirm button, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: &wid(&["prompt", "delete", "cancel"]),
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: &wid(&["prompt", "delete", "ok"]),
            label: &confirm,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: &wid(&["prompt", "delete"]),
        title: &title,
        message: &message,
        icon: Icon::Pencil,
        tone: TileTone::Accent,
        width: 460.0,
        size: 13.0,
        muted: true,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    // The second button confirms
    confirm_dialog(ui.ctx(), draw.theme, &spec).map(|i| i == 1)
}
