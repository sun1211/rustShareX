//! Drawing of the history windows. Each function draws one part and returns what the user did this frame; the decisions
//! live in `logic`, so every branch here is one `render_*` call.
//!
//! Original: `HistoryForm`, `ImageHistoryForm`. Ported from: `$TS packages/ui-dom/src/history/*.tsx`.

use super::logic::{
    Action, Filters, Selection, apply_pick, date_text, distinct, is_favorite, is_video, name_of,
};
use crate::model::RowDto;
use egui::{Align, Key, Layout, RichText, Sense, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, DialogButton, DialogSpec, MenuEntry, MenuItem, MenuKind, MessageDialogSpec, MessageKind,
    SelectOption, SelectSpec, TextFieldSpec, TextKind, ToggleKind, ToolbarItem, button, context_menu, dialog,
    empty_block, message_dialog, select, text_field, toggle, toolbar,
};

/// Height of one list row in points.
const ROW_HEIGHT: f32 = 26.0;
/// Width of the preview pane in points.
const PREVIEW_WIDTH: f32 = 280.0;
/// Width of the date column in points.
const DATE_WIDTH: f32 = 130.0;
/// Width of the name column in points.
const NAME_WIDTH: f32 = 240.0;

/// What a frame of any part reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// The id of a widget: `s-hist-<parts…>`.
fn wid(parts: &[&str]) -> String {
    let mut all = vec!["hist"];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// What a click on a row or its menu asked for.
#[derive(Default)]
pub struct ListEvents {
    /// `(index, ctrl, shift)` of a click.
    pub clicked: Option<(usize, bool, bool)>,
    /// Index of a row that was right-clicked.
    pub secondary: Option<usize>,
    /// The menu entry that was picked.
    pub menu: Option<Action>,
    /// A double click opened the row.
    pub opened: Option<usize>,
}

/// What the toolbar asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolbarEvent {
    /// Show or hide the advanced filters.
    Advanced,
    /// Flip the favourites filter.
    Favorites,
    /// Open the statistics.
    Statistics,
    /// Open the settings overlay.
    Settings,
}

/// The heading with the item count.
pub fn render_heading(ui: &mut Ui, draw: &Draw<'_>, image: bool, count: usize) {
    // The image history window has its own title
    // The title names the window and the number of rows
    let key = if image {
        "hist.image.heading"
    } else {
        "hist.heading"
    };
    let text = draw.i18n.tr_args(
        key,
        &[("count", MessageArg::Text(super::logic::grouped(count)))],
        None,
    );
    ui.label(
        RichText::new(text)
            .strong()
            .size(15.0)
            .color(draw.theme.palette().text),
    );
}

/// The search box; true when its text changed.
pub fn render_search(ui: &mut Ui, draw: &Draw<'_>, text: &mut String) -> bool {
    let label = draw.i18n.tr("hist.search");
    let spec = TextFieldSpec {
        id: &wid(&["search"]),
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 260.0,
    };
    text_field(ui, draw.theme, &spec, text).changed()
}

/// The toolbar of the plain window.
pub fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, advanced: bool, favorites: bool) -> Option<ToolbarEvent> {
    // The toolbar is a row of switches and buttons, each one reported as an event
    let adv = draw.i18n.tr("hist.tool.advanced");
    let fav = draw.i18n.tr("hist.tool.favorites");
    let stats = draw.i18n.tr("hist.tool.stats");
    let settings = draw.i18n.tr("hist.tool.settings");
    let items = [
        ToolbarItem {
            id: &wid(&["tool", "advanced"]),
            icon: Icon::Filter,
            label: &adv,
            shortcut: None,
            active: advanced,
            enabled: true,
        },
        ToolbarItem {
            id: &wid(&["tool", "favorites"]),
            icon: Icon::Star,
            label: &fav,
            shortcut: None,
            active: favorites,
            enabled: true,
        },
        ToolbarItem {
            id: &wid(&["tool", "stats"]),
            icon: Icon::BarChart3,
            label: &stats,
            shortcut: None,
            active: false,
            enabled: true,
        },
        ToolbarItem {
            id: &wid(&["tool", "settings"]),
            icon: Icon::Settings,
            label: &settings,
            shortcut: None,
            active: false,
            enabled: true,
        },
    ];
    let events = [
        ToolbarEvent::Advanced,
        ToolbarEvent::Favorites,
        ToolbarEvent::Statistics,
        ToolbarEvent::Settings,
    ];
    toolbar(
        ui,
        draw.theme,
        &wid(&["toolbar"]),
        &draw.i18n.tr("hist.toolbar"),
        &items,
    )
    .map(|i| events[i])
}

/// The advanced filter panel; true when any input changed.
pub fn render_advanced(ui: &mut Ui, draw: &Draw<'_>, filters: &mut Filters, rows: &[RowDto]) -> bool {
    let mut changed = false;
    ui.label(RichText::new(draw.i18n.tr("hist.adv.heading")).strong());
    changed |= render_text_filter(
        ui,
        draw,
        "name",
        &draw.i18n.tr("hist.col.name"),
        &mut filters.name,
    );
    changed |= render_text_filter(ui, draw, "url", &draw.i18n.tr("hist.col.url"), &mut filters.url);
    changed |= render_choice_filter(
        ui,
        draw,
        "type",
        &draw.i18n.tr("hist.adv.type"),
        &draw.i18n.tr("hist.all.types"),
        &distinct(rows, |r| &r.item.item_type),
        (&mut filters.type_on, &mut filters.item_type),
    );
    changed |= render_choice_filter(
        ui,
        draw,
        "host",
        &draw.i18n.tr("hist.adv.host"),
        &draw.i18n.tr("hist.all.hosts"),
        &distinct(rows, |r| &r.item.host),
        (&mut filters.host_on, &mut filters.host),
    );
    changed |= render_date_filter(ui, draw, filters);
    // Reset puts every advanced input back
    let reset = button(
        ui,
        draw.theme,
        &wid(&["adv", "reset"]),
        &draw.i18n.tr("hist.adv.reset"),
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked();
    changed | filters.reset_advanced_if(reset)
}

/// One advanced text input.
fn render_text_filter(ui: &mut Ui, draw: &Draw<'_>, part: &str, label: &str, text: &mut String) -> bool {
    let spec = TextFieldSpec {
        id: &wid(&["adv", part]),
        label,
        hint: label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 240.0,
    };
    text_field(ui, draw.theme, &spec, text).changed()
}

/// One advanced filter that is switched on and picks a value from the distinct values of the list.
fn render_choice_filter(
    ui: &mut Ui,
    draw: &Draw<'_>,
    part: &str,
    label: &str,
    all: &str,
    values: &[String],
    state: (&mut bool, &mut String),
) -> bool {
    let (on, chosen) = state;
    let toggled = toggle(
        ui,
        draw.theme,
        &wid(&["adv", part, "on"]),
        label,
        on,
        ToggleKind::Checkbox,
        true,
    )
    .changed();
    let options: Vec<SelectOption<'_>> = values
        .iter()
        .map(|v| SelectOption {
            label: v,
            enabled: true,
        })
        .collect();
    let mut index = values.iter().position(|v| v == chosen);
    let spec = SelectSpec {
        id: &wid(&["adv", part]),
        label,
        options: &options,
        placeholder: all,
        enabled: *on,
        width: 240.0,
    };
    // A pick writes the value back
    let picked = select(ui, draw.theme, &spec, &mut index).changed();
    apply_pick(chosen, index, values, picked) | toggled
}

/// The date range: a switch and two day inputs.
fn render_date_filter(ui: &mut Ui, draw: &Draw<'_>, filters: &mut Filters) -> bool {
    let mut changed = toggle(
        ui,
        draw.theme,
        &wid(&["adv", "date", "on"]),
        &draw.i18n.tr("hist.adv.date"),
        &mut filters.date_on,
        ToggleKind::Checkbox,
        true,
    )
    .changed();
    changed |= render_text_filter(ui, draw, "from", "YYYY-MM-DD", &mut filters.from);
    changed |= render_text_filter(ui, draw, "to", "YYYY-MM-DD", &mut filters.to);
    changed
}

/// Builds the menu of one row: the selection's menu when the row is selected, else the row's own.
pub type MenuFor<'a> = dyn Fn(usize) -> Vec<MenuLabel> + 'a;

/// An action with its translated label and widget id.
pub type MenuLabel = (Action, String, String);

/// The menu entries of the actions and which action each entry stands for (`None` for a divider).
fn menu_of(labels: &[MenuLabel]) -> (Vec<MenuEntry<'_>>, Vec<Option<Action>>) {
    let mut entries = Vec::new();
    let mut map = Vec::new();
    let mut last_group = None;
    // One entry per action, in menu order
    for (action, label, id) in labels {
        // A divider goes between two groups
        if last_group.is_some_and(|g| g != action.group()) {
            entries.push(MenuEntry::Separator);
            map.push(None);
        }
        last_group = Some(action.group());
        entries.push(MenuEntry::Item(MenuItem {
            id,
            label,
            icon: None,
            shortcut: action.shortcut(),
            kind: MenuKind::Normal,
            enabled: true,
        }));
        map.push(Some(*action));
    }
    (entries, map)
}

/// The translated menu labels of the actions for the selected row.
pub fn menu_labels(draw: &Draw<'_>, actions: &[Action], favorite: bool) -> Vec<MenuLabel> {
    actions
        .iter()
        .map(|a| (*a, draw.i18n.tr(a.label_key(favorite)), wid(&["act", a.id()])))
        .collect()
}

/// The header row of the list.
fn render_columns(ui: &mut Ui, draw: &Draw<'_>) {
    // The column titles sit above the rows, one label per column
    let weak = draw.theme.palette().text_secondary;
    ui.horizontal(|ui| {
        ui.add_sized(
            [DATE_WIDTH, ROW_HEIGHT],
            egui::Label::new(RichText::new(draw.i18n.tr("hist.col.date")).color(weak)),
        );
        ui.add_sized(
            [NAME_WIDTH, ROW_HEIGHT],
            egui::Label::new(RichText::new(draw.i18n.tr("hist.col.name")).color(weak)),
        );
        ui.label(RichText::new(draw.i18n.tr("hist.col.url")).color(weak));
    });
}

/// One row of the list.
fn render_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    index: usize,
    row: &RowDto,
    selected: bool,
    menu: &MenuFor<'_>,
    events: &mut ListEvents,
) {
    let p = draw.theme.palette();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::click());
    let id = wid(&["row", &index.to_string()]);
    a11y::annotate(ui.ctx(), &response, &id);
    a11y::set_label(ui.ctx(), &response, &name_of(row));
    a11y::set_selected(ui.ctx(), &response, selected);
    // The selected row is filled with the accent colour
    if selected {
        ui.painter().rect_filled(rect, 3.0, draw.theme.accent.subtle);
    }
    let font = egui::FontId::proportional(13.0);
    // A favourite row starts with a star
    let star = if is_favorite(row) { "★ " } else { "" };
    let columns = [
        (rect.left() + 6.0, date_text(&row.item.date_time)),
        (rect.left() + 6.0 + DATE_WIDTH, format!("{star}{}", name_of(row))),
        (rect.left() + 6.0 + DATE_WIDTH + NAME_WIDTH, row.item.url.clone()),
    ];
    // Each column writes its text at its own offset
    for (x, text) in columns {
        ui.painter().text(
            egui::pos2(x, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            font.clone(),
            p.text,
        );
    }
    record_row_events(ui, &response, index, events);
    // The menu belongs to the row that was right-clicked
    render_item_menu(draw, &response, &menu(index), events);
}

/// The item menu of a row; a picked entry is written into `events`.
fn render_item_menu(
    draw: &Draw<'_>,
    response: &egui::Response,
    labels: &[MenuLabel],
    events: &mut ListEvents,
) {
    let (entries, map) = menu_of(labels);
    let picked = context_menu(response, draw.theme, &wid(&["menu"]), &entries);
    events.menu = events.menu.or(picked.and_then(|i| map.get(i).copied().flatten()));
}

/// Writes what the pointer did on a row into `events`.
fn record_row_events(ui: &Ui, response: &egui::Response, index: usize, events: &mut ListEvents) {
    let modifiers = ui.input(|i| i.modifiers);
    // A click reports the modifiers it carried
    if response.clicked() {
        events.clicked = Some((index, modifiers.command || modifiers.ctrl, modifiers.shift));
    }
    // A right-click selects the row first so the menu acts on it
    if response.secondary_clicked() {
        events.secondary = Some(index);
    }
    // A double click opens the row
    if response.double_clicked() {
        events.opened = Some(index);
    }
}

/// The list of rows, or the empty text.
pub fn render_list(
    ui: &mut Ui,
    draw: &Draw<'_>,
    rows: &[RowDto],
    selection: &Selection,
    menu: &MenuFor<'_>,
) -> ListEvents {
    // The list scrolls; each visible row is drawn and reports its clicks
    let mut events = ListEvents::default();
    render_columns(ui, draw);
    sx_ui_kit::widgets::virtual_list(
        ui,
        draw.theme,
        &wid(&["list"]),
        &draw.i18n.tr("hist.heading.list"),
        rows.len(),
        ROW_HEIGHT,
        |ui, i| {
            // Draw the row only when the index is inside the list
            if let Some(row) = rows.get(i) {
                render_row(ui, draw, i, row, selection.items.contains(&i), menu, &mut events);
            }
        },
    );
    events
}

/// The empty state of a list.
pub fn render_empty(ui: &mut Ui, draw: &Draw<'_>, image: bool, filtered: bool) {
    let key = match (image, filtered) {
        (false, false) => "hist.empty.none",
        (false, true) => "hist.empty.filtered",
        (true, false) => "hist.image.empty.none",
        (true, true) => "hist.image.empty.filtered",
    };
    empty_block(
        ui,
        draw.theme,
        &wid(&["empty"]),
        Icon::Image,
        &draw.i18n.tr(key),
        "",
    );
}

/// The loading text.
pub fn render_loading(ui: &mut Ui, draw: &Draw<'_>) {
    ui.label(RichText::new(draw.i18n.tr("hist.loading")).color(draw.theme.palette().text_secondary));
}

/// The preview pane of the selected row.
pub fn render_preview(ui: &mut Ui, draw: &Draw<'_>, row: Option<&RowDto>) {
    ui.set_width(PREVIEW_WIDTH);
    let p = draw.theme.palette();
    // Nothing selected: the preview stays blank
    let Some(row) = row else {
        ui.label(RichText::new(draw.i18n.tr("hist.preview.none")).color(p.text_secondary));
        // No row, no preview
        return;
    };
    ui.label(RichText::new(name_of(row)).strong().color(p.text));
    ui.label(RichText::new(date_text(&row.item.date_time)).color(p.text_secondary));
    ui.label(RichText::new(&row.item.url).color(p.text_secondary));
    // The picture itself arrives with the thumbnail pipeline; the pane shows the stand-in
    ui.label(RichText::new(draw.i18n.tr("hist.preview.noimage")).color(p.text_secondary));
}

/// The grid of tiles of the image window.
pub fn render_tiles(
    ui: &mut Ui,
    draw: &Draw<'_>,
    rows: &[RowDto],
    selection: &Selection,
    menu: &MenuFor<'_>,
) -> ListEvents {
    // The grid scrolls; each tile is drawn and reports its clicks
    let mut events = ListEvents::default();
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            // One tile per row
            for (i, row) in rows.iter().enumerate() {
                render_tile(ui, draw, i, row, selection.items.contains(&i), menu, &mut events);
            }
        });
    });
    events
}

/// One tile of the grid.
fn render_tile(
    ui: &mut Ui,
    draw: &Draw<'_>,
    index: usize,
    row: &RowDto,
    selected: bool,
    menu: &MenuFor<'_>,
    events: &mut ListEvents,
) {
    // A video gets the play icon, anything else the picture icon
    // A tile shows the kind icon and the file name
    let icon = if is_video(row) { Icon::Play } else { Icon::Image };
    let response = sx_ui_kit::widgets::tile(
        ui,
        draw.theme,
        &wid(&["tile", &index.to_string()]),
        icon,
        &name_of(row),
        selected,
        true,
    );
    record_row_events(ui, &response, index, events);
    render_item_menu(draw, &response, &menu(index), events);
}

/// The statistics overlay; true when Close was pressed.
pub fn render_stats(ui: &mut Ui, draw: &Draw<'_>, text: Option<&str>) -> bool {
    let title = draw.i18n.tr("hist.stats.title");
    let spec = DialogSpec {
        id: &wid(&["stats"]),
        title: &title,
        width: 420.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = dialog(ui.ctx(), draw.theme, &spec, |ui| {
        ui.label(RichText::new(&title).strong());
        // The text arrives when the job is done
        ui.label(text.map_or_else(|| draw.i18n.tr("hist.stats.calculating"), str::to_owned));
        button(
            ui,
            draw.theme,
            &wid(&["stats", "close"]),
            &draw.i18n.tr("hist.close"),
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked()
    });
    outcome.inner || outcome.cancelled
}

/// What a text prompt answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptAnswer {
    /// Save with this text.
    Save(String),
    /// Closed without saving.
    Cancel,
}

/// The tag or rename prompt.
pub fn render_text_prompt(
    ui: &mut Ui,
    draw: &Draw<'_>,
    rename: bool,
    text: &mut String,
) -> Option<PromptAnswer> {
    // The rename prompt and the tag prompt share the layout and differ in their keys
    let part = if rename { "rename" } else { "tag" };
    let title = draw.i18n.tr(&format!("hist.prompt.{part}.title"));
    // The confirm button says what the prompt does
    let confirm_key = if rename {
        "hist.prompt.rename.confirm"
    } else {
        "hist.save"
    };
    let confirm = draw.i18n.tr(confirm_key);
    let spec = DialogSpec {
        id: &wid(&["prompt", part]),
        title: &title,
        width: 380.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: true,
    };
    let outcome = dialog(ui.ctx(), draw.theme, &spec, |ui| {
        ui.label(RichText::new(&title).strong());
        ui.label(draw.i18n.tr(&format!("hist.prompt.{part}.message")));
        let field = TextFieldSpec {
            id: &wid(&["prompt", part, "input"]),
            label: &title,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: 340.0,
        };
        let response = text_field(ui, draw.theme, &field, text);
        // The box takes the focus on open
        response.request_focus();
        let entered = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let ok = ui
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                button(
                    ui,
                    draw.theme,
                    &wid(&["prompt", part, "ok"]),
                    &confirm,
                    ButtonVariant::Default,
                    true,
                    true,
                )
                .clicked()
            })
            .inner;
        ok || entered
    });
    // Save wins over a cancel in the same frame
    match (outcome.inner, outcome.cancelled) {
        (true, _) => Some(PromptAnswer::Save(text.clone())),
        (false, true) => Some(PromptAnswer::Cancel),
        (false, false) => None,
    }
}

/// What the delete confirmation answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmAnswer {
    /// Delete.
    Confirm,
    /// Keep.
    Cancel,
}

/// The delete confirmation for `count` rows (and their files when `files`).
pub fn render_delete_prompt(
    ui: &mut Ui,
    draw: &Draw<'_>,
    count: usize,
    files: bool,
) -> Option<ConfirmAnswer> {
    // The prompt asks once and answers yes or no
    // The buttons and the text follow the number of rows and the files switch
    // Deleting the files too has its own title
    let title_key = if files {
        "hist.prompt.delete.files.title"
    } else {
        "hist.prompt.delete.title"
    };
    let title = draw.i18n.tr(title_key);
    // Singular or plural, with or without the files
    let key = match (count == 1, files) {
        (true, false) => "hist.prompt.delete.one",
        (false, false) => "hist.prompt.delete.many",
        (true, true) => "hist.prompt.delete.one.file",
        (false, true) => "hist.prompt.delete.many.files",
    };
    let message = draw
        .i18n
        .tr_args(key, &[("count", MessageArg::Text(count.to_string()))], None);
    let confirm = draw.i18n.tr("hist.prompt.delete.confirm");
    let cancel = draw.i18n.tr("hist.cancel");
    let buttons = [
        DialogButton {
            id: &wid(&["prompt", "delete", "ok"]),
            label: &confirm,
            primary: true,
        },
        DialogButton {
            id: &wid(&["prompt", "delete", "cancel"]),
            label: &cancel,
            primary: false,
        },
    ];
    let spec = MessageDialogSpec {
        id: &wid(&["prompt", "delete"]),
        title: &title,
        message: &message,
        kind: MessageKind::Warning,
        buttons: &buttons,
        default: 1,
        cancel: Some(1),
    };
    message_dialog(ui.ctx(), draw.theme, &spec).map(|i| {
        // The first button confirms, the other cancels
        if i == 0 {
            ConfirmAnswer::Confirm
        } else {
            ConfirmAnswer::Cancel
        }
    })
}

/// The settings overlay: the remember-search switch. Returns `(switch changed, closed)`.
pub fn render_settings(ui: &mut Ui, draw: &Draw<'_>, remember: &mut bool) -> (bool, bool) {
    // The overlay holds one switch and a Done button
    let title = draw.i18n.tr("hist.settings.title");
    let spec = DialogSpec {
        id: &wid(&["settings"]),
        title: &title,
        width: 380.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = dialog(ui.ctx(), draw.theme, &spec, |ui| {
        ui.label(RichText::new(&title).strong());
        let changed = toggle(
            ui,
            draw.theme,
            &wid(&["settings", "remember"]),
            &draw.i18n.tr("hist.settings.remember"),
            remember,
            ToggleKind::Switch,
            true,
        )
        .changed();
        let done = button(
            ui,
            draw.theme,
            &wid(&["settings", "done"]),
            &draw.i18n.tr("hist.close"),
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked();
        (changed, done)
    });
    (outcome.inner.0, outcome.inner.1 || outcome.cancelled)
}
