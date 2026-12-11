//! Drawing of the history windows. Each function draws one part and returns what the user did this frame; the decisions
//! live in `logic`, so every branch here is one `render_*` call.
//!
//! Original: `HistoryForm`, `ImageHistoryForm`. Ported from: `$TS packages/ui-dom/src/history/*.tsx`.

use super::logic::{
    Action, Filters, MenuPage, Selection, apply_pick, date_text, distinct, is_favorite, is_video, name_of,
    reopen_suggestions,
};
use crate::model::RowDto;
use egui::{Align, Key, Layout, RichText, Sense, Ui, Vec2};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    AutoCompleteSpec, ButtonVariant, DialogButton, DialogSpec, MenuEntry, MenuItem, MenuKind,
    MessageDialogSpec, MessageKind, SelectOption, SelectSpec, TextFieldSpec, TextKind, ToggleKind,
    ToolbarItem, autocomplete, button, dialog, empty_block, message_dialog, select, text_field, toggle,
    toolbar,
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
    /// Drawing the image history window (its menu and toolbar differ).
    pub image: bool,
}

/// The id of a widget: `s-hist-<parts…>`.
pub(super) fn wid(parts: &[&str]) -> String {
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
    /// The grid was scrolled to within one tile of its end (or does not fill its window).
    pub near_end: bool,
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
    /// Open the import overlay.
    Import,
    /// Open the settings overlay.
    Settings,
}

/// The root marker of the window: `s-hist-01` for the history, `s-hist-02` for the image history (the root ids of the design).
pub fn render_root_id(ui: &Ui, image: bool) {
    // The two windows have their own root ids
    let id = if image { "s-hist-02" } else { "s-hist-01" };
    a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, id);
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

/// The search box with its suggestions (`options`: the names and tag values the typed text starts); true when its text changed.
pub fn render_search(ui: &mut Ui, draw: &Draw<'_>, text: &mut String, options: &[String]) -> bool {
    let label = draw.i18n.tr("hist.search");
    let spec = AutoCompleteSpec {
        id: &wid(&["search"]),
        label: &label,
        hint: &label,
        options,
        limit: 8,
        enabled: true,
        width: 260.0,
    };
    // A picked suggestion rewrites the text, so a changed text is told by comparing
    let before = text.clone();
    let response = autocomplete(ui, draw.theme, &spec, text);
    // The rows behind the suggestions arrive after the typing: the list follows them while the field has the focus
    let pool_key = response.id.with("pool");
    let last: Option<Vec<String>> = ui.data(|d| d.get_temp(pool_key));
    ui.data_mut(|d| d.insert_temp(pool_key, options.to_vec()));
    // One call per arm: the list opens again when the candidates changed under a focused field
    if reopen_suggestions(last.as_deref(), options, text, response.has_focus()) {
        render_open_suggestions(ui, &response);
    }
    *text != before
}

/// Opens the suggestion list of the search box.
fn render_open_suggestions(ui: &Ui, response: &egui::Response) {
    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(response));
}

/// The toolbar: Advanced (history window only), Favorites, Statistics, Import and Settings.
pub fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, advanced: bool, favorites: bool) -> Option<ToolbarEvent> {
    // The toolbar is a row of switches and buttons, each one reported as an event
    let labels = [
        draw.i18n.tr("hist.tool.advanced"),
        draw.i18n.tr("hist.tool.favorites"),
        draw.i18n.tr("hist.tool.stats"),
        draw.i18n.tr("hist.tool.import"),
        draw.i18n.tr("hist.tool.settings"),
    ];
    let ids = [
        wid(&["tool", "advanced"]),
        wid(&["tool", "favorites"]),
        wid(&["tool", "stats"]),
        wid(&["tool", "import"]),
        wid(&["tool", "settings"]),
    ];
    // (event, icon, active) of each button, in toolbar order
    let kinds = [
        (ToolbarEvent::Advanced, Icon::Filter, advanced),
        (ToolbarEvent::Favorites, Icon::Star, favorites),
        (ToolbarEvent::Statistics, Icon::BarChart3, false),
        (ToolbarEvent::Import, Icon::Download, false),
        (ToolbarEvent::Settings, Icon::Settings, false),
    ];
    // The image history window has no advanced filter, so its button is left out
    let shown: Vec<usize> = (0..kinds.len())
        .filter(|i| !(draw.image && kinds[*i].0 == ToolbarEvent::Advanced))
        .collect();
    let items: Vec<ToolbarItem<'_>> = shown
        .iter()
        .map(|&i| ToolbarItem {
            id: &ids[i],
            icon: kinds[i].1,
            label: &labels[i],
            shortcut: None,
            active: kinds[i].2,
            enabled: true,
        })
        .collect();
    toolbar(
        ui,
        draw.theme,
        &wid(&["toolbar"]),
        &draw.i18n.tr("hist.toolbar"),
        &items,
    )
    .map(|i| kinds[shown[i]].0)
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
        true,
    );
    changed |= render_text_filter(
        ui,
        draw,
        "url",
        &draw.i18n.tr("hist.col.url"),
        &mut filters.url,
        true,
    );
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
fn render_text_filter(
    ui: &mut Ui,
    draw: &Draw<'_>,
    part: &str,
    label: &str,
    text: &mut String,
    enabled: bool,
) -> bool {
    let spec = TextFieldSpec {
        id: &wid(&["adv", part]),
        label,
        hint: label,
        kind: TextKind::Single,
        invalid: false,
        enabled,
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
    // The two days only take input while the date range is on
    let on = filters.date_on;
    changed |= render_text_filter(ui, draw, "from", "YYYY-MM-DD", &mut filters.from, on);
    changed |= render_text_filter(ui, draw, "to", "YYYY-MM-DD", &mut filters.to, on);
    changed
}

/// Builds the menu of one row: the selection's menu when the row is selected, else the row's own.
pub type MenuFor<'a> = dyn Fn(usize) -> Vec<MenuLabel> + 'a;

/// An action with its translated label and widget id.
pub type MenuLabel = (Action, String, String);

/// What an entry of the item menu stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// Run this action.
    Act(Action),
    /// Show this list instead of the top level.
    Page(MenuPage),
}

/// The group an action has on `page`: the Open and Copy entries of the top level count as one group, so only the item's
/// own groups are told apart by dividers.
fn page_group(action: Action, page: MenuPage, image: bool) -> u8 {
    // On the top level the Open and Copy parents sit together at the head
    if page == MenuPage::Top && action.page() != MenuPage::Top {
        0
    } else {
        action.group(image)
    }
}

/// The label of the entry that opens `list`: the translated Open or Copy.
fn parent_label<'a>(list: MenuPage, text: (&'a str, &'a str)) -> &'a str {
    // Open comes first in the pair, Copy second
    match list {
        MenuPage::Open => text.0,
        MenuPage::Top | MenuPage::Copy => text.1,
    }
}

/// The menu entries of `page` and what each stands for (`None` for a divider).
fn menu_of<'a>(
    labels: &'a [MenuLabel],
    image: bool,
    page: MenuPage,
    parents_text: (&'a str, &'a str),
) -> (Vec<MenuEntry<'a>>, Vec<Option<Pick>>) {
    let mut entries = Vec::new();
    let mut map = Vec::new();
    let mut last_group = None;
    let mut parents: Vec<MenuPage> = Vec::new();
    // One entry per action of the page, in menu order; the top level gets one parent per list that has an action
    for (action, label, id) in labels {
        let own = action.page();
        // Another list's action shows on the top level as its list's parent entry, once
        if own != page && (page != MenuPage::Top || own == MenuPage::Top || parents.contains(&own)) {
            continue;
        }
        // A divider goes between two groups
        if last_group.is_some_and(|g| g != page_group(*action, page, image)) {
            entries.push(MenuEntry::Separator);
            map.push(None);
        }
        last_group = Some(page_group(*action, page, image));
        // A parent entry opens its list; a plain one runs its action
        let (item_id, item_label, pick) = if own == page {
            (id.as_str(), label.as_str(), Pick::Act(*action))
        } else {
            parents.push(own);
            (own.entry_id(), parent_label(own, parents_text), Pick::Page(own))
        };
        entries.push(MenuEntry::Item(MenuItem {
            id: item_id,
            label: item_label,
            icon: (own != page).then_some(Icon::ChevronRight),
            shortcut: (own == page).then(|| action.shortcut()).flatten(),
            kind: MenuKind::Normal,
            enabled: true,
        }));
        map.push(Some(pick));
    }
    (entries, map)
}

/// The translated menu labels of the actions for the selected row.
pub fn menu_labels(draw: &Draw<'_>, actions: &[Action], favorite: bool) -> Vec<MenuLabel> {
    actions
        .iter()
        .map(|a| {
            (
                *a,
                draw.i18n.tr(a.label_key(favorite, draw.image)),
                wid(&["act", a.id()]),
            )
        })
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
    // The row says what it shows: the date, the name (starred for a favourite) and the URL
    let star = if is_favorite(row) { "★ " } else { "" };
    let shown = format!(
        "{} | {star}{} | {}",
        date_text(&row.item.date_time),
        name_of(row),
        row.item.url
    );
    a11y::set_value(ui.ctx(), &response, &shown);
    // The selected row is filled with the accent colour
    if selected {
        ui.painter().rect_filled(rect, 3.0, draw.theme.accent.subtle);
    }
    let font = egui::FontId::proportional(13.0);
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

/// The item menu of a row; a picked entry is written into `events`. Open and Copy are lists one click below the top level.
fn render_item_menu(
    draw: &Draw<'_>,
    response: &egui::Response,
    labels: &[MenuLabel],
    events: &mut ListEvents,
) {
    let ctx = &response.ctx;
    let popup = egui::Popup::default_response_id(response);
    let key = popup.with("hist-menu-page");
    // A menu that is not open starts on the top level
    if !egui::Popup::is_id_open(ctx, popup) {
        ctx.data_mut(|d| d.insert_temp(key, MenuPage::Top));
    }
    let page: MenuPage = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    let (open, copy) = (draw.i18n.tr("hist.menu.open"), draw.i18n.tr("hist.menu.copy"));
    let (entries, map) = menu_of(labels, draw.image, page, (&open, &copy));
    // A click inside the menu keeps it open (a list entry only switches the list); an action closes it below
    let shown = egui::Popup::context_menu(response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| render_menu_list(ui, draw.theme, page.menu_id(), &entries));
    let picked = shown
        .and_then(|r| r.inner)
        .and_then(|i| map.get(i).copied().flatten());
    // A list entry opens its list and keeps the menu; an action closes it
    match picked {
        Some(Pick::Page(next)) => {
            ctx.data_mut(|d| d.insert_temp(key, next));
        }
        Some(Pick::Act(action)) => {
            events.menu = events.menu.or(Some(action));
            egui::Popup::close_id(ctx, popup);
        }
        None => {}
    }
}

/// The entries of a menu page, packed without gaps so the longest list (Copy, 20 entries) fits the 700 point window.
fn render_menu_list(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    entries: &[sx_ui_kit::widgets::MenuEntry<'_>],
) -> Option<usize> {
    // The entries are 28 points high: without the gap between them 20 of them are 560 points
    ui.spacing_mut().item_spacing.y = 0.0;
    sx_ui_kit::widgets::menu_list(ui, theme, id, entries)
}

/// The modifiers the newest pointer or key event carried: they win over the frame's keyboard state, which an event
/// injected by the control channel does not change.
#[allow(clippy::wildcard_enum_match_arm)] // only button and key events carry the held modifiers; egui's other events are ignored
pub fn event_modifiers(ui: &Ui) -> egui::Modifiers {
    ui.input(|i| {
        i.events
            .iter()
            .rev()
            // The newest button or key event tells what was held
            .find_map(|e| match e {
                egui::Event::PointerButton { modifiers, .. } | egui::Event::Key { modifiers, .. } => {
                    Some(*modifiers)
                }
                _ => None,
            })
            .unwrap_or(i.modifiers)
    })
}

/// Writes what the pointer did on a row into `events`.
fn record_row_events(ui: &Ui, response: &egui::Response, index: usize, events: &mut ListEvents) {
    let modifiers = event_modifiers(ui);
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

/// The list (or grid) container while it has no rows: it still exists, and holds the loading text or the empty state.
pub fn render_placeholder(ui: &mut Ui, draw: &Draw<'_>, loading: bool, filtered: bool) {
    a11y::describe_ui(
        ui,
        egui::accesskit::Role::List,
        &draw.i18n.tr("hist.heading.list"),
        &container_id(draw.image),
    );
    // While the first answer is on its way the container says so
    if loading {
        render_loading(ui, draw);
    } else {
        render_empty(ui, draw, draw.image, filtered);
    }
}

/// The id of the list container of the history window or the grid of the image window.
fn container_id(image: bool) -> String {
    // The two windows name their container differently
    wid(&[if image { "grid" } else { "list" }])
}

/// The loading text.
pub fn render_loading(ui: &mut Ui, draw: &Draw<'_>) {
    ui.label(RichText::new(draw.i18n.tr("hist.loading")).color(draw.theme.palette().text_secondary));
}

/// What the preview pane shows of the selected row.
pub struct PreviewSpec<'a> {
    /// The selected row; none shows the "select an item" text.
    pub row: Option<&'a RowDto>,
    /// The row's file is a picture that exists (so it has a preview).
    pub picture: bool,
}

/// The preview pane of the selected row; true when its picture was clicked.
pub fn render_preview(ui: &mut Ui, draw: &Draw<'_>, preview: &PreviewSpec<'_>) -> bool {
    ui.set_width(PREVIEW_WIDTH);
    // The pane exists with or without a selection
    a11y::describe_ui(
        ui,
        egui::accesskit::Role::Group,
        &draw.i18n.tr("hist.preview.pane"),
        &wid(&["preview"]),
    );
    let p = draw.theme.palette();
    // Nothing selected: the preview stays blank
    let Some(row) = preview.row else {
        ui.label(RichText::new(draw.i18n.tr("hist.preview.none")).color(p.text_secondary));
        // No row, no preview
        return false;
    };
    ui.label(RichText::new(name_of(row)).strong().color(p.text));
    ui.label(RichText::new(date_text(&row.item.date_time)).color(p.text_secondary));
    ui.label(RichText::new(&row.item.url).color(p.text_secondary));
    // A picture that exists shows as a frame that opens the viewer; anything else says it has no preview
    if preview.picture {
        render_preview_picture(ui, draw)
    } else {
        render_preview_none(ui, draw)
    }
}

/// The text of a row that has no picture to preview; never clicked.
fn render_preview_none(ui: &mut Ui, draw: &Draw<'_>) -> bool {
    ui.label(RichText::new(draw.i18n.tr("hist.preview.noimage")).color(draw.theme.palette().text_secondary));
    false
}

/// The picture frame of the preview; true when it was clicked.
fn render_preview_picture(ui: &mut Ui, draw: &Draw<'_>) -> bool {
    let size = Vec2::new(PREVIEW_WIDTH, PREVIEW_WIDTH * 0.6);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let label = draw.i18n.tr("hist.preview.image");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &label));
    a11y::annotate(ui.ctx(), &response, &wid(&["preview", "image"]));
    // The frame carries the picture icon until the decoded thumbnail arrives with the image library
    paint_frame(ui, draw, rect, false);
    Icon::Image
        .image(32.0)
        .tint(draw.theme.palette().text_secondary)
        .paint_at(ui, egui::Rect::from_center_size(rect.center(), Vec2::splat(32.0)));
    response.clicked()
}

/// A rounded frame behind a tile or a preview.
fn paint_frame(ui: &Ui, draw: &Draw<'_>, rect: egui::Rect, selected: bool) {
    let p = draw.theme.palette();
    ui.painter().rect(
        rect,
        6.0,
        p.bg_card,
        frame_stroke(draw.theme.palette(), selected),
        egui::StrokeKind::Inside,
    );
}

/// The border of a frame: the accent and thicker while selected.
fn frame_stroke(p: &sx_ui_kit::theme::Palette, selected: bool) -> egui::Stroke {
    // The selected tile has the accent border
    if selected {
        egui::Stroke::new(2.0, p.text_link)
    } else {
        egui::Stroke::new(1.0, p.border)
    }
}

/// How the tiles look: the settings of the image window.
pub struct TileLook<'a> {
    /// Picture width and height in points.
    pub size: Vec2,
    /// `None`, `Top` or `Bottom`: where the file name sits.
    pub header: &'a str,
    /// Whether to check the grid for its end (auto-load on and more rows left).
    pub watch_end: bool,
    /// Per row: whether its file is missing (`None` while it is still being checked).
    pub missing: &'a dyn Fn(&RowDto) -> Option<bool>,
}

/// Height of a tile's header in points.
const HEADER_HEIGHT: f32 = 24.0;

/// The grid of tiles of the image window.
pub fn render_tiles(
    ui: &mut Ui,
    draw: &Draw<'_>,
    rows: &[RowDto],
    selection: &Selection,
    menu: &MenuFor<'_>,
    look: &TileLook<'_>,
) -> ListEvents {
    // The grid scrolls; each tile is drawn and reports its clicks
    let mut events = ListEvents::default();
    let area = egui::ScrollArea::vertical().id_salt("hist-grid").show(ui, |ui| {
        // The grid has its own id for the scroll wheel and the load check
        let grid = ui.horizontal_wrapped(|ui| {
            // One tile per row
            for (i, row) in rows.iter().enumerate() {
                render_tile(
                    ui,
                    draw,
                    i,
                    row,
                    selection.items.contains(&i),
                    menu,
                    &mut events,
                    look,
                );
            }
        });
        grid.response
    });
    // The grid's node covers the visible part, where the control channel scrolls it
    publish_grid(ui, area.inner_rect, &draw.i18n.tr("hist.heading.grid"));
    // Within one tile (at least 120 points) of the end the next batch is due
    let rest = area.content_size.y - (area.state.clamped_offset().y + area.inner_rect.height());
    events.near_end = look.watch_end && rest <= look.size.y.max(120.0);
    events
}

/// The height of a tile: the picture and, unless the header is off, the header band.
fn tile_height(header: &str, picture: Vec2) -> f32 {
    // No header leaves the picture alone
    if header == "None" {
        picture.y
    } else {
        picture.y + HEADER_HEIGHT
    }
}

/// Publishes the grid's node over its visible rectangle.
fn publish_grid(ui: &Ui, rect: egui::Rect, label: &str) {
    let response = ui.interact(rect, egui::Id::unique("hist-grid-node"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Grid, true, label));
    a11y::annotate(ui.ctx(), &response, &container_id(true));
}

/// The rectangles of a tile: its header (when it has one) and its picture.
fn tile_parts(rect: egui::Rect, header: &str, picture: Vec2) -> (Option<egui::Rect>, egui::Rect) {
    let band = Vec2::new(rect.width(), HEADER_HEIGHT);
    let pic = |top: f32| egui::Rect::from_min_size(egui::pos2(rect.left(), top), picture);
    // The header sits above or below the picture, or is left out
    match header {
        "None" => (None, pic(rect.top())),
        "Bottom" => (
            Some(egui::Rect::from_min_size(
                egui::pos2(rect.left(), rect.top() + picture.y),
                band,
            )),
            pic(rect.top()),
        ),
        _ => (
            Some(egui::Rect::from_min_size(rect.min, band)),
            pic(rect.top() + HEADER_HEIGHT),
        ),
    }
}

/// One tile of the grid: header, picture frame and the badges.
#[allow(clippy::too_many_arguments)]
fn render_tile(
    ui: &mut Ui,
    draw: &Draw<'_>,
    index: usize,
    row: &RowDto,
    selected: bool,
    menu: &MenuFor<'_>,
    events: &mut ListEvents,
    look: &TileLook<'_>,
) {
    let id = wid(&["tile", &index.to_string()]);
    let name = name_of(row);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(look.size.x, tile_height(look.header, look.size)),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::GridCell, true, &name));
    a11y::annotate(ui.ctx(), &response, &id);
    // The selection is published as `selected`, like the rows of the list window
    a11y::set_selected(ui.ctx(), &response, selected);
    let (title, picture) = tile_parts(rect, look.header, look.size);
    paint_frame(ui, draw, rect, selected);
    // The header shows the file name
    if let Some(title) = title {
        render_tile_title(ui, draw, &format!("{id}-title"), title, &name);
    }
    // The picture frame is always there
    render_tile_picture(
        ui,
        draw,
        &format!("{id}-picture"),
        picture,
        &name,
        picture_icon(row),
    );
    render_tile_badges(ui, draw, &id, picture, row, (look.missing)(row));
    record_row_events(ui, &response, index, events);
    render_item_menu(draw, &response, &menu(index), events);
}

/// The icon a tile's picture frame shows until the decoded thumbnail arrives.
fn picture_icon(row: &RowDto) -> Icon {
    // A video gets the play icon, anything else the picture icon
    if is_video(row) { Icon::Play } else { Icon::Image }
}

/// Publishes a named node with a stable id over `rect`.
fn publish_part(ui: &Ui, id: &str, rect: egui::Rect, name: &str) {
    let response = ui.interact(rect, egui::Id::unique(id), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    a11y::annotate(ui.ctx(), &response, id);
}

/// The header of a tile: the file name as text.
fn render_tile_title(ui: &mut Ui, draw: &Draw<'_>, id: &str, rect: egui::Rect, name: &str) {
    publish_part(ui, id, rect, name);
    ui.painter().text(
        rect.left_center() + Vec2::new(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(12.0),
        draw.theme.palette().text,
    );
}

/// The picture frame of a tile: its icon until the decoded thumbnail arrives with the image library.
fn render_tile_picture(ui: &mut Ui, draw: &Draw<'_>, id: &str, rect: egui::Rect, name: &str, icon: Icon) {
    publish_part(ui, id, rect, name);
    icon.image(32.0)
        .tint(draw.theme.palette().text_secondary)
        .paint_at(ui, egui::Rect::from_center_size(rect.center(), Vec2::splat(32.0)));
}

/// The badges of a tile: a play badge on videos, a star on favourites, a placeholder when the file is missing.
fn render_tile_badges(
    ui: &mut Ui,
    draw: &Draw<'_>,
    id: &str,
    picture: egui::Rect,
    row: &RowDto,
    missing: Option<bool>,
) {
    let corner = |slot: f32| {
        egui::Rect::from_min_size(
            picture.left_top() + Vec2::new(4.0 + slot * 22.0, 4.0),
            Vec2::splat(18.0),
        )
    };
    // A video says so
    if is_video(row) {
        render_badge(ui, draw, &format!("{id}-play"), corner(0.0), Icon::Play);
    }
    // A favourite carries a star
    if is_favorite(row) {
        render_badge(ui, draw, &format!("{id}-star"), corner(1.0), Icon::Star);
    }
    // A file that is gone shows the placeholder
    if missing == Some(true) {
        render_badge(
            ui,
            draw,
            &format!("{id}-missing"),
            egui::Rect::from_center_size(picture.center(), Vec2::splat(36.0)),
            Icon::ImageOff,
        );
    }
}

/// One badge: an icon with a node of its own.
fn render_badge(ui: &mut Ui, draw: &Draw<'_>, id: &str, rect: egui::Rect, icon: Icon) {
    let response = ui.interact(rect, egui::Id::unique(id), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, id));
    a11y::annotate(ui.ctx(), &response, id);
    icon.image(rect.width())
        .tint(draw.theme.palette().text)
        .paint_at(ui, rect);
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
        // Enter ends the line edit and takes its focus; this is read before the focus request below, which would give the
        // focus back at once and hide that the box lost it
        let entered = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        // The box takes the focus on open
        response.request_focus();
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
