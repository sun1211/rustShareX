//! Drawing of the history windows. Each function draws one part and returns what the user did this frame; the decisions
//! live in `logic`, so every branch here is one `render_*` call.
//!
//! The geometry is the one of the Electron windows (`target/parity/electron/s-hist-0*.png`, read with a pixel scan) drawn with
//! the CSS of `docs/design/v2/sharex-design.html`: `.toolbar` 6 / 10 px with a 4 px gap, `.btn.sm` 28 px, `.input` 34 px, `.table`
//! th 8 / 12 and td 7 / 12, the 300 px side column with `.p16`, `.preview.noimg`, `.hist-cell` and `.badge`.
//!
//! Original: `HistoryForm`, `ImageHistoryForm`. Ported from: `$TS packages/ui-dom/src/history/*.tsx`.

use super::logic::{
    Action, Filters, HeaderAt, MenuPage, RowKind, Selection, apply_pick, date_text, distinct, is_favorite,
    is_video, name_of, reopen_suggestions, row_kind,
};
use crate::model::RowDto;
use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_SM, ICON_MD, RADIUS_MD, RADIUS_SM};
use sx_ui_kit::widgets::{
    AutoCompleteSpec, ButtonSpec, ButtonVariant, IconButtonSpec, MenuEntry, MenuItem, MenuKind,
    OverlayCardSpec, SelectOption, SelectSpec, TextFieldSpec, TextKind, TileTone, ToggleKind,
    autocomplete_icon, button, button_ex, icon_button_sized, measure_button_ex, overlay_card, select,
    skeleton_at, text_field, toggle,
};

/// Height of the toolbar band: 46 px of toolbar colour and the 1 px line under it (`.toolbar`: 6 px padding, a 34 px box).
const TOOLBAR_HEIGHT: f32 = 47.0;
/// Space between the window's edge and the search box, and between the last button and the edge (`.toolbar` 6 / 10).
const TOOLBAR_PAD_X: f32 = 10.0;
/// Space above the search box.
const TOOLBAR_PAD_Y: f32 = 6.0;
/// Gap between the controls of the toolbar (`.toolbar { gap: 4px }`).
const TOOLBAR_GAP: f32 = 4.0;
/// Height of the search box (`.input`).
const SEARCH_HEIGHT: f32 = 34.0;
/// The narrowest the search box may get when the window is small.
const SEARCH_MIN: f32 = 120.0;
/// Height of the column header: 34 px of panel colour and the 1 px line under it.
const COLUMNS_HEIGHT: f32 = 35.0;
/// Height of one list row (`.table td` 7 px padding, a 18 px line and the 1 px separator).
const ROW_HEIGHT: f32 = 33.0;
/// Width of the icon column (the type glyph and the favourite star).
const ICON_COLUMN: f32 = 52.0;
/// Width of the date column.
const DATE_COLUMN: f32 = 272.0;
/// Width of the file name column.
const NAME_COLUMN: f32 = 244.0;
/// Side padding of a cell (`.table td { padding: 7px 12px }`).
const CELL_PAD: f32 = 12.0;
/// Width of the side column with its 1 px line (`.sx-history-side`).
pub(super) const SIDE_WIDTH: f32 = 300.0;
/// Padding of the side column (`.p16`) and the gap between its blocks.
const SIDE_PAD: f32 = 16.0;
/// Gap between the blocks of the side column (`.sx-history-side { gap: 12px }`).
const SIDE_GAP: f32 = 12.0;
/// Height of the preview beside the open filter panel (`getPreviewStyle`: the design's 150 px).
const PREVIEW_BESIDE_FILTERS: f32 = 150.0;
/// Size of the glyph of an empty block (`.empty .ic`).
const EMPTY_GLYPH: f32 = 36.0;
/// Space around an empty block's content (`.empty { padding: 32px 16px; gap: 8px }`).
const EMPTY_PAD: f32 = 32.0;
/// Gap between the glyph and the text of an empty block.
const EMPTY_GAP: f32 = 8.0;
/// Padding of the tile grid (the Electron picture has 8 px where the design's `.p16` would give 16 px).
const GRID_PAD: i8 = 8;
/// Gap between two tiles.
const GRID_GAP: f32 = 12.0;
/// Height of a tile's header band (`.hist-cell` caption) and the border that surrounds a tile.
const HEADER_HEIGHT: f32 = 32.0;
/// The border of a tile.
const TILE_BORDER: f32 = 1.0;
/// Size of the star pill of a favourite (`.badge`: 22 px high, 9 px of padding around a 14 px star).
const STAR_PILL: Vec2 = Vec2::new(32.0, 22.0);
/// Size of the play circle of a video.
const PLAY_CIRCLE: f32 = 32.0;
/// Distance of a badge from the corner of the picture (`.badge-tr { top: 6px; right: 6px }`).
const BADGE_INSET: f32 = 6.0;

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

/// The root marker of the window: `s-hist-01` for the history, `s-hist-02` for the image history (the root ids of the
/// design). The window draws no heading of its own (the Electron window has none); the count lives in the OS window title and
/// is published here as the root's accessible name.
pub fn render_root_id(ui: &Ui, image: bool, heading: &str) {
    // The two windows have their own root ids
    let id = if image { "s-hist-02" } else { "s-hist-01" };
    a11y::describe_ui(ui, egui::accesskit::Role::Group, heading, id);
}

/// The heading with the item count (`History (12 items)`): the window's title and the root's accessible name.
pub fn get_heading(draw: &Draw<'_>, count: usize) -> String {
    // The image history window has its own title
    let key = if draw.image {
        "hist.image.heading"
    } else {
        "hist.heading"
    };
    // The title names the window and the number of rows
    draw.i18n.tr_args(
        key,
        &[("count", MessageArg::Text(super::logic::grouped(count)))],
        None,
    )
}

/// What the toolbar shows and edits.
pub struct ToolbarState<'a> {
    /// The text of the search box.
    pub search: &'a mut String,
    /// The suggestions for it: the names and tag values the typed text starts.
    pub options: &'a [String],
    /// The advanced filters are open.
    pub advanced: bool,
    /// The favourites filter is on.
    pub favorites: bool,
}

/// What the toolbar reported this frame.
pub struct ToolbarOutcome {
    /// The search text changed.
    pub search_changed: bool,
    /// The button that was pressed.
    pub event: Option<ToolbarEvent>,
}

/// The width of the search box: what the buttons and their gaps leave of the row (`.toolbar` is a flex row whose search box
/// grows).
fn get_search_width(row: f32, buttons: f32, count: usize) -> f32 {
    // One gap before every button; a tiny window keeps a usable box instead of a negative one
    (row - buttons - TOOLBAR_GAP * count as f32).max(SEARCH_MIN)
}

/// The row of the controls inside the band: 10 px from the sides, 6 px from the top, 34 px high.
fn get_toolbar_row(band: Rect) -> Rect {
    Rect::from_min_size(
        band.min + Vec2::new(TOOLBAR_PAD_X, TOOLBAR_PAD_Y),
        Vec2::new(band.width() - 2.0 * TOOLBAR_PAD_X, SEARCH_HEIGHT),
    )
}

/// The buttons the toolbar has, left to right: the event, the glyph and whether it is on. The image history window has no
/// advanced filter, so its button is left out.
fn get_tool_kinds(image: bool, advanced: bool, favorites: bool) -> Vec<(ToolbarEvent, Icon, bool)> {
    let all = [
        (ToolbarEvent::Advanced, Icon::Filter, advanced),
        (ToolbarEvent::Favorites, Icon::Star, favorites),
        (ToolbarEvent::Statistics, Icon::BarChart3, false),
        (ToolbarEvent::Import, Icon::Download, false),
        (ToolbarEvent::Settings, Icon::Settings, false),
    ];
    // Advanced is the only one the image window lacks
    all.into_iter()
        .filter(|(event, ..)| !(image && *event == ToolbarEvent::Advanced))
        .collect()
}

/// The toolbar band: the search box and the buttons Advanced (history window only), Favorites, Statistics, Import and
/// Settings, each with its glyph and its label (`.btn.sm`).
pub fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, state: ToolbarState<'_>) -> ToolbarOutcome {
    // The band: toolbar colour, 46 px high, with the 1 px line along its bottom edge
    let (band, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), TOOLBAR_HEIGHT), Sense::hover());
    render_toolbar_band(ui, draw, band);
    // The controls are a left-to-right row, centred on the 34 px of the search box
    let mut row = ui.new_child(
        UiBuilder::new()
            .id_salt("hist-toolbar")
            .max_rect(get_toolbar_row(band))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = TOOLBAR_GAP;
    a11y::describe_ui(
        &row,
        egui::accesskit::Role::Toolbar,
        &draw.i18n.tr("hist.toolbar"),
        &wid(&["toolbar"]),
    );
    render_toolbar_controls(&mut row, draw, state)
}

/// Paints the band and its bottom line.
fn render_toolbar_band(ui: &Ui, draw: &Draw<'_>, band: Rect) {
    let p = draw.theme.palette();
    // The fill covers the band less its last pixel row, which is the border line
    let body = Rect::from_min_size(band.min, Vec2::new(band.width(), TOOLBAR_HEIGHT - 1.0));
    ui.painter().rect_filled(body, 0.0, p.bg_toolbar);
    let line = Rect::from_min_size(
        Pos2::new(band.left(), band.bottom() - 1.0),
        Vec2::new(band.width(), 1.0),
    );
    ui.painter().rect_filled(line, 0.0, p.border);
}

/// The search box, then the buttons: the box grows to fill what the buttons leave.
fn render_toolbar_controls(ui: &mut Ui, draw: &Draw<'_>, state: ToolbarState<'_>) -> ToolbarOutcome {
    // The toolbar is a row of buttons, each one reported as an event
    let kinds = get_tool_kinds(draw.image, state.advanced, state.favorites);
    let labels: Vec<String> = kinds
        .iter()
        .map(|(event, ..)| draw.i18n.tr(get_tool_label_key(*event)))
        .collect();
    let ids: Vec<String> = kinds
        .iter()
        .map(|(event, ..)| wid(&["tool", get_tool_part(*event)]))
        .collect();
    let specs: Vec<ButtonSpec<'_>> = kinds
        .iter()
        .enumerate()
        .map(|(i, (_, icon, active))| ButtonSpec {
            id: &ids[i],
            label: &labels[i],
            icon: Some(*icon),
            hint: None,
            variant: ButtonVariant::Default,
            active: *active,
            enabled: true,
            height: H_SM,
        })
        .collect();
    // The box takes the row less every button and the gap in front of it
    let buttons: f32 = specs.iter().map(|spec| measure_button_ex(ui, spec)).sum();
    let width = get_search_width(ui.available_width(), buttons, specs.len());
    let search_changed = render_search(ui, draw, state.search, state.options, width);
    let clicked = render_tool_buttons(ui, draw, &specs);
    ToolbarOutcome {
        search_changed,
        event: clicked.map(|i| kinds[i].0),
    }
}

/// The i18n key of a toolbar button's label.
fn get_tool_label_key(event: ToolbarEvent) -> &'static str {
    // One key per button
    match event {
        ToolbarEvent::Advanced => "hist.tool.advanced",
        ToolbarEvent::Favorites => "hist.tool.favorites",
        ToolbarEvent::Statistics => "hist.tool.stats",
        ToolbarEvent::Import => "hist.tool.import",
        ToolbarEvent::Settings => "hist.tool.settings",
    }
}

/// The part of a toolbar button's id (`s-hist-tool-<part>`).
fn get_tool_part(event: ToolbarEvent) -> &'static str {
    // One part per button
    match event {
        ToolbarEvent::Advanced => "advanced",
        ToolbarEvent::Favorites => "favorites",
        ToolbarEvent::Statistics => "stats",
        ToolbarEvent::Import => "import",
        ToolbarEvent::Settings => "settings",
    }
}

/// Draws the buttons; returns the index of the pressed one. The state of a switch button is published too, so a button that
/// is on can be told from one that is off.
fn render_tool_buttons(ui: &mut Ui, draw: &Draw<'_>, specs: &[ButtonSpec<'_>]) -> Option<usize> {
    specs
        .iter()
        .map(|spec| {
            let response = button_ex(ui, draw.theme, spec);
            a11y::set_selected(ui.ctx(), &response, spec.active);
            response
        })
        .collect::<Vec<_>>()
        .iter()
        .position(egui::Response::clicked)
}

/// The search box with its suggestions (`options`: the names and tag values the typed text starts), `width` wide with a
/// search glyph in front; true when its text changed.
pub fn render_search(
    ui: &mut Ui,
    draw: &Draw<'_>,
    text: &mut String,
    options: &[String],
    width: f32,
) -> bool {
    let label = draw.i18n.tr("hist.search");
    let spec = AutoCompleteSpec {
        id: &wid(&["search"]),
        label: &label,
        hint: &label,
        options,
        limit: 8,
        enabled: true,
        width,
    };
    // A picked suggestion rewrites the text, so a changed text is told by comparing
    let before = text.clone();
    let response = autocomplete_icon(ui, draw.theme, &spec, Icon::Search, text);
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

/// The advanced filter panel (`.sx-history-advanced`: 12 px between its blocks): the heading with the reset button at its right
/// end, the two text filters with their labels, the type and host choices, the date range and a separator. True when any
/// input changed.
pub fn render_advanced(ui: &mut Ui, draw: &Draw<'_>, filters: &mut Filters, rows: &[RowDto]) -> bool {
    let width = ui.available_width();
    let mut changed = false;
    let reset = render_advanced_heading(ui, draw, width);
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
    render_advanced_rule(ui, draw);
    // Reset puts every advanced input back
    changed | filters.reset_advanced_if(reset)
}

/// The heading row: the title on the left, the 28 px ghost reset button at the right end; true when Reset was pressed.
fn render_advanced_heading(ui: &mut Ui, draw: &Draw<'_>, width: f32) -> bool {
    let p = draw.theme.palette();
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, H_SM), Sense::hover());
    ui.painter().text(
        row.left_center(),
        Align2::LEFT_CENTER,
        draw.i18n.tr("hist.adv.heading"),
        FontId::proportional(14.0),
        p.text,
    );
    let label = draw.i18n.tr("hist.adv.reset");
    let spec = IconButtonSpec {
        id: &wid(&["adv", "reset"]),
        icon: Icon::RotateCcw,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Picker,
        active: false,
        enabled: true,
    };
    // The button sits in the row's right end, in a child ui that does not move the row's cursor
    let at = Rect::from_min_size(row.right_top() - Vec2::new(H_SM, 0.0), Vec2::splat(H_SM));
    let mut child = ui.new_child(UiBuilder::new().id_salt("hist-adv-reset").max_rect(at));
    icon_button_sized(&mut child, draw.theme, &spec, H_SM).clicked()
}

/// The separator under the panel (`.sep`: 1 px, 4 px of margin above and below).
fn render_advanced_rule(ui: &mut Ui, draw: &Draw<'_>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, draw.theme.palette().separator);
}

/// A small label above a field (`.field > label`: 13 px, 6 px above the box). It is painted only: the field itself carries the
/// accessible name.
pub(super) fn render_field_label(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.0),
        draw.theme.palette().text,
    );
}

/// One advanced text input with its label above it (6 px gap), as wide as the panel.
fn render_text_filter(
    ui: &mut Ui,
    draw: &Draw<'_>,
    part: &str,
    label: &str,
    text: &mut String,
    enabled: bool,
) -> bool {
    // The label and its box form one block with a 6 px gap (`.field { gap: 6px }`)
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        render_field_label(ui, draw, label);
        let spec = TextFieldSpec {
            id: &wid(&["adv", part]),
            label,
            hint: label,
            kind: TextKind::Single,
            invalid: false,
            enabled,
            width: ui.available_width(),
        };
        text_field(ui, draw.theme, &spec, text).changed()
    })
    .inner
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
        width: ui.available_width(),
    };
    // A pick writes the value back
    let picked = select(ui, draw.theme, &spec, &mut index).changed();
    apply_pick(chosen, index, values, picked) | toggled
}

/// The date range: a switch and two day inputs side by side.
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
    // The two days only take input while the date range is on; each box is half the panel less half the 6 px gap
    let on = filters.date_on;
    let half = (ui.available_width() - 6.0) / 2.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        changed |= render_day_filter(ui, draw, "from", &mut filters.from, (half, on));
        changed |= render_day_filter(ui, draw, "to", &mut filters.to, (half, on));
    });
    changed
}

/// One of the two day boxes of the date range (`.h.g6` of two `.input`): its width and whether it takes input.
fn render_day_filter(
    ui: &mut Ui,
    draw: &Draw<'_>,
    part: &str,
    text: &mut String,
    shape: (f32, bool),
) -> bool {
    let spec = TextFieldSpec {
        id: &wid(&["adv", part]),
        label: "YYYY-MM-DD",
        hint: "YYYY-MM-DD",
        kind: TextKind::Single,
        invalid: false,
        enabled: shape.1,
        width: shape.0,
    };
    text_field(ui, draw.theme, &spec, text).changed()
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

/// The start of each column's text from the row's left edge, its width and its title key.
const COLUMNS: [(f32, f32, &str); 3] = [
    (ICON_COLUMN, DATE_COLUMN, "hist.col.date"),
    (ICON_COLUMN + DATE_COLUMN, NAME_COLUMN, "hist.col.name"),
    (ICON_COLUMN + DATE_COLUMN + NAME_COLUMN, 2000.0, "hist.col.url"),
];

/// The part of a title's node id after `s-hist-`, per column, in the order of [`COLUMNS`].
const COLUMN_IDS: [&str; 3] = ["col-date", "col-name", "col-url"];

/// The header row of the list (`.table th`): 34 px of panel colour with the 1 px line under it and the three titles small,
/// uppercase and spaced by .05em, vertically centred.
fn render_columns(ui: &mut Ui, draw: &Draw<'_>) {
    let p = draw.theme.palette();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), COLUMNS_HEIGHT), Sense::hover());
    // The band and its line
    let band = Rect::from_min_size(rect.min, Vec2::new(rect.width(), COLUMNS_HEIGHT - 1.0));
    ui.painter().rect_filled(band, 0.0, p.bg_panel);
    let line = Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - 1.0),
        Vec2::new(rect.width(), 1.0),
    );
    ui.painter().rect_filled(line, 0.0, p.border);
    // One title per column, its text 12 px inside the cell
    for ((start, _, key), id) in COLUMNS.into_iter().zip(COLUMN_IDS) {
        render_column_title(ui, draw, band, start + CELL_PAD, (key, id));
    }
}

/// One column title: the uppercase translated text at `x` from the band's left edge, centred in the band. The text is
/// painted, so a node over it publishes the translated title as written (`Date`, as the DOM text of `text-transform:
/// uppercase` stays) for the accessibility tree and the control channel.
fn render_column_title(ui: &mut Ui, draw: &Draw<'_>, band: Rect, x: f32, (key, id): (&str, &str)) {
    // `letter-spacing: .05em` of the 11 px text
    let mut job = LayoutJob::default();
    job.append(
        &draw.i18n.tr(key).to_uppercase(),
        0.0,
        TextFormat {
            font_id: FontId::proportional(11.0),
            color: draw.theme.palette().text_tertiary,
            extra_letter_spacing: 0.55,
            ..TextFormat::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    let at = Pos2::new(band.left() + x, band.center().y - galley.size().y / 2.0);
    // The node covers the painted text and carries its id and its title
    let node = ui.interact(
        Rect::from_min_size(at, galley.size()),
        Id::unique(("hist-column", key)),
        Sense::hover(),
    );
    let title = draw.i18n.tr(key);
    node.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &title));
    a11y::annotate(ui.ctx(), &node, &wid(&[id]));
    ui.painter()
        .galley(at, galley, draw.theme.palette().text_tertiary);
}

/// The glyph of the icon column for a kind of row.
fn get_kind_icon(kind: RowKind) -> Icon {
    // One glyph per kind (`historyTypeIcon`)
    match kind {
        RowKind::Picture => Icon::Image,
        RowKind::Text => Icon::FileText,
        RowKind::Link => Icon::Link,
        RowKind::File => Icon::File,
    }
}

/// The fill of a row: the accent's tint when selected, the hover tint under the pointer, none otherwise (`.table tr.on td`,
/// `tr:hover td`).
fn get_row_fill(theme: &Theme, selected: bool, hovered: bool) -> Color32 {
    // The selection wins over the hover
    if selected {
        theme.accent.subtle
    } else if hovered {
        theme.palette().control_hover
    } else {
        Color32::TRANSPARENT
    }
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
    render_row_background(
        ui,
        draw,
        rect,
        get_row_fill(draw.theme, selected, response.hovered()),
    );
    render_row_icons(ui, draw, rect, row);
    render_row_cells(ui, draw, rect, row);
    record_row_events(ui, &response, index, events);
    // The menu belongs to the row that was right-clicked
    render_item_menu(draw, &response, &menu(index), events);
}

/// The row's fill and the separator along its bottom edge (`td { border-bottom: 1px solid border at 60 % }`).
fn render_row_background(ui: &Ui, draw: &Draw<'_>, rect: Rect, fill: Color32) {
    ui.painter().rect_filled(rect, 0.0, fill);
    let line = Rect::from_min_size(
        Pos2::new(rect.left(), rect.bottom() - 1.0),
        Vec2::new(rect.width(), 1.0),
    );
    ui.painter()
        .rect_filled(line, 0.0, draw.theme.palette().border.gamma_multiply(0.6));
}

/// The icon column: the muted 16 px type glyph 12 px from the left and, on a favourite, the 12 px star after it.
fn render_row_icons(ui: &Ui, draw: &Draw<'_>, rect: Rect, row: &RowDto) {
    let p = draw.theme.palette();
    let glyph = Rect::from_center_size(
        Pos2::new(rect.left() + CELL_PAD + ICON_MD / 2.0, rect.center().y),
        Vec2::splat(ICON_MD),
    );
    get_kind_icon(row_kind(row))
        .image(ICON_MD)
        .tint(p.text_tertiary)
        .paint_at(ui, glyph);
    // Only a favourite has the star
    if is_favorite(row) {
        render_row_star(ui, draw, rect);
    }
}

/// The favourite's 12 px star, 5 px after the type glyph.
fn render_row_star(ui: &Ui, draw: &Draw<'_>, rect: Rect) {
    let star = Rect::from_center_size(
        Pos2::new(rect.left() + CELL_PAD + ICON_MD + 5.0 + 6.0, rect.center().y),
        Vec2::splat(12.0),
    );
    Icon::Star
        .image(12.0)
        .tint(draw.theme.palette().warning)
        .paint_at(ui, star);
}

/// The three text cells: the date and the URL in the monospace 12 px, the name in the 13 px text; each clipped to its column.
fn render_row_cells(ui: &Ui, draw: &Draw<'_>, rect: Rect, row: &RowDto) {
    let p = draw.theme.palette();
    let mono = FontId::monospace(12.0);
    let texts = [
        (date_text(&row.item.date_time), mono.clone(), p.text_secondary),
        (name_of(row), FontId::proportional(13.0), p.text),
        (row.item.url.clone(), mono, p.text_secondary),
    ];
    // Each cell writes its text 12 px inside its column
    for ((start, width, _), (text, font, color)) in COLUMNS.into_iter().zip(texts) {
        let cell = Rect::from_min_size(
            Pos2::new(rect.left() + start, rect.top()),
            Vec2::new(width - CELL_PAD, rect.height()),
        );
        ui.painter().with_clip_rect(cell.intersect(rect)).text(
            Pos2::new(cell.left() + CELL_PAD, rect.center().y),
            Align2::LEFT_CENTER,
            text,
            font,
            color,
        );
    }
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

/// The glyph of an empty block: the window's own, or the "nothing found" glyph when a filter is on.
fn get_empty_icon(image: bool, filtered: bool) -> Icon {
    // A filter that matches nothing has one glyph in both windows
    match (image, filtered) {
        (_, true) => Icon::SearchX,
        (false, false) => Icon::History,
        (true, false) => Icon::Images,
    }
}

/// The empty state of a list (`.empty`: 32 px of padding, a 36 px glyph, 8 px, a 14 px title), centred in its region.
pub fn render_empty(ui: &mut Ui, draw: &Draw<'_>, image: bool, filtered: bool) {
    // One text per window and filter state
    let key = match (image, filtered) {
        (false, false) => "hist.empty.none",
        (false, true) => "hist.empty.filtered",
        (true, false) => "hist.image.empty.none",
        (true, true) => "hist.image.empty.filtered",
    };
    let p = draw.theme.palette();
    let title = draw.i18n.tr(key);
    // The block is as wide as its region and as high as its padding, glyph, gap and one 14 px line
    let height = 2.0 * EMPTY_PAD + EMPTY_GLYPH + EMPTY_GAP + 20.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Group, true, &title));
    a11y::annotate(ui.ctx(), &response, &wid(&["empty"]));
    // The glyph, then the title under it
    let glyph = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + EMPTY_PAD + EMPTY_GLYPH / 2.0),
        Vec2::splat(EMPTY_GLYPH),
    );
    get_empty_icon(image, filtered)
        .image(EMPTY_GLYPH)
        .tint(p.text_tertiary)
        .paint_at(ui, glyph);
    ui.painter().text(
        Pos2::new(rect.center().x, glyph.bottom() + EMPTY_GAP),
        Align2::CENTER_TOP,
        &title,
        FontId::proportional(14.0),
        p.text,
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

/// The loading text (`.p16`) over the grey shapes of the rows or tiles that are on their way.
pub fn render_loading(ui: &mut Ui, draw: &Draw<'_>) {
    egui::Frame::new().inner_margin(Margin::same(16)).show(ui, |ui| {
        ui.label(RichText::new(draw.i18n.tr("hist.loading")).color(draw.theme.palette().text_secondary));
    });
    // Each shape that fits the area
    for shape in get_loading_shapes(ui.available_rect_before_wrap(), draw.image) {
        skeleton_at(ui, draw.theme, shape, RADIUS_MD);
    }
}

/// Where the grey shapes stand while the list loads: tiles for the image window, rows for the list, as many as fit whole in `area`.
pub fn get_loading_shapes(area: Rect, image: bool) -> Vec<Rect> {
    let inner = area.shrink2(Vec2::new(16.0, 0.0));
    // The image window has tiles, the list window rows of the whole width
    let size = if image {
        Vec2::new(180.0, 140.0)
    } else {
        Vec2::new(inner.width(), 28.0)
    };
    let step = size + Vec2::splat(12.0);
    // How many whole shapes stand along `length`
    let fits = |length: f32, step: f32| ((length + 12.0) / step).floor().max(0.0) as usize;
    let (columns, rows) = (fits(inner.width(), step.x), fits(inner.height(), step.y));
    (0..rows)
        .flat_map(|row| (0..columns).map(move |column| (row, column)))
        .map(|(row, column)| {
            Rect::from_min_size(
                inner.min + Vec2::new(column as f32 * step.x, row as f32 * step.y),
                size,
            )
        })
        .collect()
}

/// What the preview card of the side column shows of the selected row.
pub struct PreviewSpec<'a> {
    /// The selected row; none shows the "select an item" text.
    pub row: Option<&'a RowDto>,
    /// The row's file is a picture that exists (so it has a preview).
    pub picture: bool,
    /// The small copy of that picture, once it was made.
    pub texture: Option<&'a egui::TextureHandle>,
}

/// What the preview card holds.
#[derive(Clone, Copy)]
enum PreviewContent<'a> {
    /// No row is selected.
    Nothing,
    /// The row has no picture to show.
    NoImage,
    /// The picture of the row; without a texture it is still being read.
    Picture(Option<&'a egui::TextureHandle>),
}

/// What the card shows for this selection.
fn get_preview_content<'a>(preview: &PreviewSpec<'a>) -> PreviewContent<'a> {
    // Nothing selected, a row without a picture, or a picture
    match (preview.row.is_some(), preview.picture) {
        (false, _) => PreviewContent::Nothing,
        (true, false) => PreviewContent::NoImage,
        (true, true) => PreviewContent::Picture(preview.texture),
    }
}

/// What the side column shows: the preview and, when the toolbar's Advanced is on, the filter panel above it.
pub struct SidePane<'a> {
    /// The preview of the selection.
    pub preview: &'a PreviewSpec<'a>,
    /// The advanced filters and the rows their choices come from, while the panel is open.
    pub advanced: Option<(&'a mut Filters, &'a [RowDto])>,
}

/// What the side column reported this frame.
#[derive(Default)]
pub struct SideOutcome {
    /// An advanced filter changed.
    pub filters_changed: bool,
    /// The picture of the preview was clicked.
    pub preview_clicked: bool,
}

/// The side column (`.sx-history-side`): `rect` is its whole area. It has the panel colour, a 1 px line on its left, 16 px of
/// padding and 12 px between its blocks.
pub fn render_side(ui: &mut Ui, draw: &Draw<'_>, rect: Rect, side: SidePane<'_>) -> SideOutcome {
    render_side_frame(ui, draw, rect);
    // The blocks live inside the line and the padding
    let inner = Rect::from_min_max(
        rect.min + Vec2::new(1.0 + SIDE_PAD, SIDE_PAD),
        rect.max - Vec2::splat(SIDE_PAD),
    );
    let mut content = ui.new_child(
        UiBuilder::new()
            .id_salt("hist-side")
            .max_rect(inner)
            .layout(Layout::top_down(Align::Min)),
    );
    content.spacing_mut().item_spacing.y = SIDE_GAP;
    render_side_content(&mut content, draw, side)
}

/// The column's fill and the line on its left edge.
fn render_side_frame(ui: &Ui, draw: &Draw<'_>, rect: Rect) {
    let p = draw.theme.palette();
    // The fill starts after the line, which is the column's first pixel column
    let fill = Rect::from_min_max(rect.min + Vec2::new(1.0, 0.0), rect.max);
    ui.painter().rect_filled(fill, 0.0, p.bg_panel);
    let line = Rect::from_min_size(rect.min, Vec2::new(1.0, rect.height()));
    ui.painter().rect_filled(line, 0.0, p.border);
}

/// The blocks of the column: the filter panel (when open) over the preview; without the panel the preview takes the height.
fn render_side_content(ui: &mut Ui, draw: &Draw<'_>, side: SidePane<'_>) -> SideOutcome {
    // One call per case: the panel scrolls with the preview beside it, the preview alone fills the column
    match side.advanced {
        Some((filters, rows)) => render_side_filters(ui, draw, side.preview, filters, rows),
        None => SideOutcome {
            filters_changed: false,
            preview_clicked: render_preview(ui, draw, side.preview, ui.available_height()),
        },
    }
}

/// The filter panel over a preview of 150 px, scrolling when they are taller than the column (`overflow: auto`).
fn render_side_filters(
    ui: &mut Ui,
    draw: &Draw<'_>,
    preview: &PreviewSpec<'_>,
    filters: &mut Filters,
    rows: &[RowDto],
) -> SideOutcome {
    egui::ScrollArea::vertical()
        .id_salt("hist-side-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = SIDE_GAP;
            SideOutcome {
                filters_changed: render_advanced(ui, draw, filters, rows),
                preview_clicked: render_preview(ui, draw, preview, PREVIEW_BESIDE_FILTERS),
            }
        })
        .inner
}

/// The preview card (`.preview.noimg`: the inset fill, a 1 px border, the small radius) of `height`; true when its picture was
/// clicked.
pub fn render_preview(ui: &mut Ui, draw: &Draw<'_>, preview: &PreviewSpec<'_>, height: f32) -> bool {
    let p = draw.theme.palette();
    let (card, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    // The card exists with or without a selection
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Group,
            true,
            draw.i18n.tr("hist.preview.pane"),
        )
    });
    a11y::annotate(ui.ctx(), &response, &wid(&["preview"]));
    ui.painter().rect(
        card,
        RADIUS_SM,
        p.bg_inset,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    render_preview_content(ui, draw, card, get_preview_content(preview))
}

/// Draws what the card holds; true when the picture was clicked.
fn render_preview_content(ui: &mut Ui, draw: &Draw<'_>, card: Rect, content: PreviewContent<'_>) -> bool {
    // One call per case
    match content {
        PreviewContent::Nothing => {
            render_preview_note(ui, draw, card, Icon::MousePointerClick, "hist.preview.none")
        }
        PreviewContent::NoImage => {
            render_preview_note(ui, draw, card, Icon::FileText, "hist.preview.noimage")
        }
        PreviewContent::Picture(texture) => render_preview_picture(ui, draw, card, texture),
    }
}

/// A glyph with a short text under it, centred in the card as one group (`.empty` with a 36 px glyph and 12 px text); never
/// clicked. The text has a node of its own so it can be read.
fn render_preview_note(ui: &mut Ui, draw: &Draw<'_>, card: Rect, icon: Icon, key: &str) -> bool {
    let p = draw.theme.palette();
    let text = draw.i18n.tr(key);
    let galley = ui
        .painter()
        .layout_no_wrap(text.clone(), FontId::proportional(12.0), p.text_secondary);
    // The glyph and the text form one group, centred on the card's middle
    let top = card.center().y - (EMPTY_GLYPH + EMPTY_GAP + galley.size().y) / 2.0;
    let glyph = Rect::from_center_size(
        Pos2::new(card.center().x, top + EMPTY_GLYPH / 2.0),
        Vec2::splat(EMPTY_GLYPH),
    );
    icon.image(EMPTY_GLYPH).tint(p.text_tertiary).paint_at(ui, glyph);
    let at = Pos2::new(
        card.center().x - galley.size().x / 2.0,
        top + EMPTY_GLYPH + EMPTY_GAP,
    );
    let label = Rect::from_min_size(at, galley.size());
    ui.painter().galley(at, galley, p.text_secondary);
    let response = ui.interact(label, Id::unique(("hist-note", key)), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &text));
    false
}

/// The picture frame of the preview; true when it was clicked.
fn render_preview_picture(
    ui: &mut Ui,
    draw: &Draw<'_>,
    card: Rect,
    texture: Option<&egui::TextureHandle>,
) -> bool {
    let response = ui.interact(card, Id::unique("hist-preview-image"), Sense::click());
    let label = draw.i18n.tr("hist.preview.image");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, &label));
    a11y::annotate(ui.ctx(), &response, &wid(&["preview", "image"]));
    // The picture, or its grey shape until it was read
    match texture {
        Some(texture) => render_fitted_picture(ui, card.shrink(1.0), texture),
        None => skeleton_at(ui, draw.theme, card.shrink(12.0), RADIUS_MD),
    }
    response.clicked()
}

/// The whole picture in the middle of `area`, in its proportions and never enlarged (`object-fit: scale-down`).
fn render_fitted_picture(ui: &Ui, area: Rect, texture: &egui::TextureHandle) {
    let size = texture.size_vec2();
    let scale = (area.width() / size.x).min(area.height() / size.y).min(1.0);
    egui::Image::new(texture).paint_at(ui, Rect::from_center_size(area.center(), size * scale));
}

/// How the tiles look: the settings of the image window.
pub struct TileLook<'a> {
    /// The tile's outer width and the picture's height in points (the settings' thumbnail size).
    pub size: Vec2,
    /// `None`, `Top` or `Bottom`: where the file name sits.
    pub header: &'a str,
    /// Whether to check the grid for its end (auto-load on and more rows left).
    pub watch_end: bool,
    /// Per row: whether its file is missing (`None` while it is still being checked).
    pub missing: &'a dyn Fn(&RowDto) -> Option<bool>,
}

/// The grid of tiles of the image window: 8 px of padding, 12 px between the tiles.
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
    let area = egui::ScrollArea::vertical()
        .id_salt("hist-grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // The padding around the grid, then the wrapped row of tiles with the gap in both directions
            egui::Frame::new()
                .inner_margin(Margin::same(GRID_PAD))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(GRID_GAP);
                    ui.horizontal_wrapped(|ui| {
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
                });
        });
    // The grid's node covers the visible part, where the control channel scrolls it
    publish_grid(ui, area.inner_rect, &draw.i18n.tr("hist.heading.grid"));
    // Within one tile (at least 120 points) of the end the next batch is due
    let rest = area.content_size.y - (area.state.clamped_offset().y + area.inner_rect.height());
    events.near_end = look.watch_end && rest <= look.size.y.max(120.0);
    events
}

/// The height of a tile: the two borders, the picture and, unless the header is off, the header band.
fn get_tile_height(header: HeaderAt, picture: f32) -> f32 {
    // No header leaves the picture alone
    match header {
        HeaderAt::None => picture + 2.0 * TILE_BORDER,
        HeaderAt::Top | HeaderAt::Bottom => picture + HEADER_HEIGHT + 2.0 * TILE_BORDER,
    }
}

/// Publishes the grid's node over its visible rectangle.
fn publish_grid(ui: &Ui, rect: Rect, label: &str) {
    let response = ui.interact(rect, Id::unique("hist-grid-node"), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Grid, true, label));
    a11y::annotate(ui.ctx(), &response, &container_id(true));
}

/// The rectangles of a tile: its header (when it has one) and its picture, inside the 1 px border.
fn get_tile_parts(rect: Rect, header: HeaderAt, picture: f32) -> (Option<Rect>, Rect) {
    let inner = rect.shrink(TILE_BORDER);
    let band = Vec2::new(inner.width(), HEADER_HEIGHT);
    let pic = |top: f32| Rect::from_min_size(Pos2::new(inner.left(), top), Vec2::new(inner.width(), picture));
    // The header sits above or below the picture, or is left out
    match header {
        HeaderAt::None => (None, pic(inner.top())),
        HeaderAt::Bottom => (
            Some(Rect::from_min_size(
                Pos2::new(inner.left(), inner.top() + picture),
                band,
            )),
            pic(inner.top()),
        ),
        HeaderAt::Top => (
            Some(Rect::from_min_size(inner.min, band)),
            pic(inner.top() + HEADER_HEIGHT),
        ),
    }
}

/// The corners of the picture's fill that follow the tile's rounded border: the side away from the header (all four without
/// a header).
fn get_picture_corners(header: HeaderAt) -> CornerRadius {
    let r = (RADIUS_MD - TILE_BORDER) as u8;
    // The header covers the corners on its side
    match header {
        HeaderAt::None => CornerRadius::same(r),
        HeaderAt::Top => CornerRadius {
            nw: 0,
            ne: 0,
            sw: r,
            se: r,
        },
        HeaderAt::Bottom => CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        },
    }
}

/// The border and the ring of a tile: the accent border with the subtle ring while selected (`.thumb.on`), the stronger border
/// under the pointer, the plain border otherwise.
fn get_tile_stroke(theme: &Theme, selected: bool, hovered: bool) -> (Stroke, Stroke) {
    let p = theme.palette();
    // The ring is only drawn for the selection
    match (selected, hovered) {
        (true, _) => (
            Stroke::new(1.0, theme.accent.start),
            Stroke::new(2.0, theme.accent.subtle_hover),
        ),
        (false, true) => (Stroke::new(1.0, p.control_border_hover), Stroke::NONE),
        (false, false) => (Stroke::new(1.0, p.border), Stroke::NONE),
    }
}

/// One tile of the grid (`.hist-cell`): header, picture frame and the badges.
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
    let header = HeaderAt::of(look.header);
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(look.size.x, get_tile_height(header, look.size.y)),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::GridCell, true, &name));
    a11y::annotate(ui.ctx(), &response, &id);
    // The selection is published as `selected`, like the rows of the list window
    a11y::set_selected(ui.ctx(), &response, selected);
    let (title, picture) = get_tile_parts(rect, header, look.size.y);
    render_tile_frame(
        ui,
        draw,
        rect,
        get_tile_stroke(draw.theme, selected, response.hovered()),
    );
    // The header shows the file name
    if let Some(title) = title {
        render_tile_title(ui, draw, &format!("{id}-title"), title, &name);
    }
    // The picture frame is always there
    render_tile_picture(ui, draw, &format!("{id}-picture"), (picture, header), &name);
    let missing = (look.missing)(row);
    render_tile_glyph(ui, draw, picture, row, missing);
    render_tile_badges(ui, draw, &id, picture, row, missing);
    record_row_events(ui, &response, index, events);
    render_item_menu(draw, &response, &menu(index), events);
}

/// The card behind a tile: the card fill, the rounded border and, selected, the ring.
fn render_tile_frame(ui: &Ui, draw: &Draw<'_>, rect: Rect, stroke: (Stroke, Stroke)) {
    let p = draw.theme.palette();
    ui.painter()
        .rect(rect, RADIUS_MD, p.bg_card, stroke.0, StrokeKind::Inside);
    ui.painter()
        .rect_stroke(rect, RADIUS_MD, stroke.1, StrokeKind::Outside);
}

/// Publishes a named node with a stable id over `rect`.
fn publish_part(ui: &Ui, id: &str, rect: Rect, name: &str) {
    let response = ui.interact(rect, Id::unique(id), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, name));
    a11y::annotate(ui.ctx(), &response, id);
}

/// The header of a tile: the file name as text, 8 px inside the tile.
fn render_tile_title(ui: &mut Ui, draw: &Draw<'_>, id: &str, rect: Rect, name: &str) {
    publish_part(ui, id, rect, name);
    ui.painter()
        .with_clip_rect(rect.shrink2(Vec2::new(8.0, 0.0)))
        .text(
            rect.left_center() + Vec2::new(8.0, 0.0),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(12.0),
            draw.theme.palette().text,
        );
}

/// The picture area of a tile (its rectangle and the header position): the inset fill with a node of its own.
fn render_tile_picture(ui: &mut Ui, draw: &Draw<'_>, id: &str, area: (Rect, HeaderAt), name: &str) {
    publish_part(ui, id, area.0, name);
    // The fill follows the tile's rounded corners on the side away from the header
    ui.painter()
        .rect_filled(area.0, get_picture_corners(area.1), draw.theme.palette().bg_inset);
}

/// The glyph a picture shows until the decoded thumbnail arrives: the picture glyph, unless the row is a video (its play
/// circle says so) or its file is gone (the placeholder says so).
fn get_picture_glyph(video: bool, missing: Option<bool>) -> Option<Icon> {
    // Only a picture that exists and is not a video needs the generic glyph
    match (video, missing) {
        (true, _) | (_, Some(true)) => None,
        (false, _) => Some(Icon::Image),
    }
}

/// Draws the picture glyph of a tile, when it has one.
fn render_tile_glyph(ui: &Ui, draw: &Draw<'_>, picture: Rect, row: &RowDto, missing: Option<bool>) {
    // A tile that shows something else has no generic glyph
    let Some(icon) = get_picture_glyph(is_video(row), missing) else {
        // The play circle or the placeholder covers the picture
        return;
    };
    icon.image(EMPTY_GLYPH)
        .tint(draw.theme.palette().text_tertiary)
        .paint_at(
            ui,
            Rect::from_center_size(picture.center(), Vec2::splat(EMPTY_GLYPH)),
        );
}

/// The badges of a tile: a play circle in the middle of a video, a star pill in the top right corner of a favourite and the
/// placeholder in the middle of a picture whose file is missing.
fn render_tile_badges(
    ui: &mut Ui,
    draw: &Draw<'_>,
    id: &str,
    picture: Rect,
    row: &RowDto,
    missing: Option<bool>,
) {
    // A video says so
    if is_video(row) {
        render_play_badge(ui, &format!("{id}-play"), picture);
    }
    // A favourite carries a star
    if is_favorite(row) {
        render_star_badge(ui, draw, &format!("{id}-star"), picture);
    }
    // A file that is gone shows the placeholder
    if missing == Some(true) {
        render_missing_badge(ui, draw, &format!("{id}-missing"), picture);
    }
}

/// A node with a stable id over `rect`, named by its id like the badges always were.
fn publish_badge(ui: &Ui, id: &str, rect: Rect) {
    let response = ui.interact(rect, Id::unique(id), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, id));
    a11y::annotate(ui.ctx(), &response, id);
}

/// The play circle: 32 px, the black scrim at 55 %, a white play glyph, in the middle of the picture.
fn render_play_badge(ui: &mut Ui, id: &str, picture: Rect) {
    let circle = Rect::from_center_size(picture.center(), Vec2::splat(PLAY_CIRCLE));
    publish_badge(ui, id, circle);
    ui.painter()
        .circle_filled(circle.center(), PLAY_CIRCLE / 2.0, Color32::from_black_alpha(140));
    Icon::Play
        .image(ICON_MD)
        .tint(Color32::WHITE)
        .paint_at(ui, Rect::from_center_size(circle.center(), Vec2::splat(ICON_MD)));
}

/// The star pill (`.badge.warning`): 32 x 22, the warning colour at 16 % with a 14 px star, 6 px from the picture's top right
/// corner.
fn render_star_badge(ui: &mut Ui, draw: &Draw<'_>, id: &str, picture: Rect) {
    let warning = draw.theme.palette().warning;
    // The pill is anchored to the picture's top right corner
    let pill = Rect::from_min_size(
        Pos2::new(
            picture.right() - BADGE_INSET - STAR_PILL.x,
            picture.top() + BADGE_INSET,
        ),
        STAR_PILL,
    );
    publish_badge(ui, id, pill);
    ui.painter()
        .rect_filled(pill, STAR_PILL.y / 2.0, warning.gamma_multiply(0.16));
    Icon::Star
        .image(14.0)
        .tint(warning)
        .paint_at(ui, Rect::from_center_size(pill.center(), Vec2::splat(14.0)));
}

/// The placeholder of a missing file: a 36 px "image off" glyph in the middle of the picture (`.empty` with 8 px padding).
fn render_missing_badge(ui: &mut Ui, draw: &Draw<'_>, id: &str, picture: Rect) {
    let glyph = Rect::from_center_size(picture.center(), Vec2::splat(EMPTY_GLYPH));
    publish_badge(ui, id, glyph);
    Icon::ImageOff
        .image(EMPTY_GLYPH)
        .tint(draw.theme.palette().text_tertiary)
        .paint_at(ui, glyph);
}

/// The statistics overlay; true when it was closed (the footer's Close, the head's X, Escape or a press outside).
pub fn render_stats(ui: &mut Ui, draw: &Draw<'_>, text: Option<&str>) -> bool {
    // The card has the head's X and the footer's Close, which both close it
    let title = draw.i18n.tr("hist.stats.title");
    let close = draw.i18n.tr("hist.close");
    let spec = OverlayCardSpec {
        id: &wid(&["stats"]),
        title: &title,
        width: 520.0,
        icon: Icon::BarChart3,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: Some(&wid(&["stats", "x"])),
        close_label: &close,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_stats_text(ui, draw, text),
        |ui, _| render_close_button(ui, draw, &wid(&["stats", "close"])),
    );
    outcome.foot || outcome.close || outcome.cancelled
}

/// The statistics text in the design's mono box (`.mono-box`: inset fill, border, small radius, 10 / 12 padding, 12 px / 18 px
/// monospace, at least 140 px high) with the node `s-hist-stats-text`.
fn render_stats_text(ui: &mut Ui, draw: &Draw<'_>, text: Option<&str>) {
    let p = draw.theme.palette();
    // The text arrives when the job is done; until then the box says it is calculating
    let shown = text.map_or_else(|| draw.i18n.tr("hist.stats.calculating"), str::to_owned);
    let width = ui.available_width();
    let galley = ui.painter().layout(
        shown.clone(),
        FontId::monospace(12.0),
        p.text_secondary,
        width - 24.0,
    );
    let height = (galley.size().y + 20.0).max(140.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, &shown));
    a11y::annotate(ui.ctx(), &response, &wid(&["stats", "text"]));
    ui.painter().rect(
        rect,
        RADIUS_SM,
        p.bg_inset,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.min + Vec2::new(12.0, 10.0), galley, p.text_secondary);
}

/// The primary Close button of the statistics footer; true when pressed.
fn render_close_button(ui: &mut Ui, draw: &Draw<'_>, id: &str) -> bool {
    button(
        ui,
        draw.theme,
        id,
        &draw.i18n.tr("hist.close"),
        ButtonVariant::Default,
        true,
        true,
    )
    .clicked()
}

/// What a text prompt answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PromptAnswer {
    /// Save with this text.
    Save(String),
    /// Closed without saving.
    Cancel,
}

/// The tag or rename prompt: the design's 460 px card with a pencil (or tag) tile, the message and the input in the body and
/// Cancel and the confirm button in the footer.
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
    let spec = OverlayCardSpec {
        id: &wid(&["prompt", part]),
        title: &title,
        width: 460.0,
        // The rename prompt has the pencil, the tag prompt the tag
        icon: if rename { Icon::Pencil } else { Icon::Tag },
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
        |ui, _| render_prompt_input(ui, draw, part, &title, text),
        |ui, _| render_prompt_buttons(ui, draw, part, &confirm),
    );
    // Enter in the box counts as the confirm button; Save wins over a cancel in the same frame
    let (ok, cancel) = outcome.foot;
    get_text_answer(
        is_either(ok, outcome.body),
        is_either(cancel, outcome.cancelled),
        text,
    )
}

/// Whether either of two requests was made.
fn is_either(a: bool, b: bool) -> bool {
    a || b
}

/// What a text prompt answers: Save with the text, Cancel, or nothing yet; Save wins when both were asked in one frame.
fn get_text_answer(save: bool, cancel: bool, text: &str) -> Option<PromptAnswer> {
    // Save wins over a cancel in the same frame
    match (save, cancel) {
        (true, _) => Some(PromptAnswer::Save(text.to_owned())),
        (false, true) => Some(PromptAnswer::Cancel),
        (false, false) => None,
    }
}

/// The message and the input of a text prompt; true when Enter ended the line edit.
fn render_prompt_input(ui: &mut Ui, draw: &Draw<'_>, part: &str, title: &str, text: &mut String) -> bool {
    ui.label(
        RichText::new(draw.i18n.tr(&format!("hist.prompt.{part}.message")))
            .color(draw.theme.palette().text_secondary),
    );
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
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    // The box takes the focus on open
    response.request_focus();
    entered
}

/// The footer of a text prompt: the confirm button at the right end, Cancel before it; whether each was pressed.
fn render_prompt_buttons(ui: &mut Ui, draw: &Draw<'_>, part: &str, confirm: &str) -> (bool, bool) {
    let ok = button(
        ui,
        draw.theme,
        &wid(&["prompt", part, "ok"]),
        confirm,
        ButtonVariant::Default,
        true,
        true,
    )
    .clicked();
    (
        ok,
        render_cancel_button(ui, draw, &wid(&["prompt", part, "cancel"])),
    )
}

/// The Cancel button of a footer; true when pressed.
fn render_cancel_button(ui: &mut Ui, draw: &Draw<'_>, id: &str) -> bool {
    button(
        ui,
        draw.theme,
        id,
        &draw.i18n.tr("hist.cancel"),
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
}

/// What the delete confirmation answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmAnswer {
    /// Delete.
    Confirm,
    /// Keep.
    Cancel,
}

/// The delete confirmation for `count` rows (and their files when `files`): the design's 460 px card with the warning tile,
/// the message in the body, Cancel and the red Delete in the footer; the focus starts on Cancel.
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
    let spec = OverlayCardSpec {
        id: &wid(&["prompt", "delete"]),
        title: &title,
        width: 460.0,
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::AlertDialog,
        child_focus: true,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| {
            ui.label(RichText::new(&message).color(draw.theme.palette().text_secondary));
        },
        |ui, opened| render_delete_buttons(ui, draw, opened),
    );
    // Escape and a press outside keep the rows, like Cancel
    match (outcome.foot, outcome.cancelled) {
        (Some(answer), _) => Some(answer),
        (None, true) => Some(ConfirmAnswer::Cancel),
        (None, false) => None,
    }
}

/// The footer of the delete confirmation: the red Delete button at the right end and Cancel before it, which has the focus
/// when the prompt opens (the safe answer is the default).
fn render_delete_buttons(ui: &mut Ui, draw: &Draw<'_>, opened: bool) -> Option<ConfirmAnswer> {
    let delete = button(
        ui,
        draw.theme,
        &wid(&["prompt", "delete", "ok"]),
        &draw.i18n.tr("hist.prompt.delete.confirm"),
        ButtonVariant::DangerSolid,
        false,
        true,
    );
    let cancel = button(
        ui,
        draw.theme,
        &wid(&["prompt", "delete", "cancel"]),
        &draw.i18n.tr("hist.cancel"),
        ButtonVariant::Default,
        false,
        true,
    );
    // The freshly opened prompt starts with the focus on the safe answer
    render_default_focus(&cancel, opened);
    get_confirm_answer(delete.clicked(), cancel.clicked())
}

/// Gives `response` the focus when `wanted`.
fn render_default_focus(response: &egui::Response, wanted: bool) {
    // Only a freshly opened prompt asks
    if wanted {
        response.request_focus();
    }
}

/// The answer of a confirm / cancel pair of buttons; confirm wins when both were pressed in one frame.
fn get_confirm_answer(confirm: bool, cancel: bool) -> Option<ConfirmAnswer> {
    // Neither pressed: no answer yet
    match (confirm, cancel) {
        (true, _) => Some(ConfirmAnswer::Confirm),
        (false, true) => Some(ConfirmAnswer::Cancel),
        (false, false) => None,
    }
}
