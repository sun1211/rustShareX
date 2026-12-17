//! Collection widgets: Tabs, ListBox, Tree, Toolbar, Menu (inline and context), SettingsNavigation and the virtual
//! list. Rows share one painter; keyboard moves go through the pure helpers in `logic`.

use super::fields::{TextFieldSpec, TextKind, text_field_icon};
use super::input;
use super::logic::{self, ListKey, TreeNode};
use super::look::{self, ButtonVariant, RowKind};
use super::surfaces::{IconButtonSpec, icon_button};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{H_SM, ICON_SM, RADIUS_SM, SPACE_4, SPACE_8};
use egui::{
    Color32, Id, Painter, Popup, Pos2, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2, WidgetInfo, accesskit,
};
use std::ops::Range;

/// The check mark drawn in the gutter of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowMark {
    /// No mark.
    None,
    /// A tick.
    Check,
    /// A dot.
    Dot,
}

/// Everything one row of a list, menu or popup needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RowSpec<'a> {
    /// Stable id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Shortcut or other secondary text at the right.
    pub secondary: Option<&'a str>,
    /// Leading glyph.
    pub icon: Option<Icon>,
    /// AccessKit role.
    pub role: accesskit::Role,
    /// Checked state published to the tree (`None` for rows that cannot be checked).
    pub toggled: Option<bool>,
    /// Shown in the accent colour.
    pub selected: bool,
    /// Keyboard highlight.
    pub highlighted: bool,
    /// Whether the row reacts.
    pub enabled: bool,
    /// Whether a mark gutter is reserved before the label.
    pub gutter: bool,
    /// The mark drawn in the gutter when `toggled` is true.
    pub mark: RowMark,
    /// Height of the row.
    pub height: f32,
    /// CSS weight of the label: 400 for list and menu rows, 500 for tree rows (`.tree .ti`).
    pub weight: u16,
    /// The design-kit class the row follows (its colours, corners and padding).
    pub kind: RowKind,
    /// A group row: the label is a small uppercase caption centred between two rules (`.li.group`).
    pub rule: bool,
    /// Focus alone does not highlight the row (an `autoFocus` button has no focus style); the pointer and the keyboard highlight still do.
    pub quiet_focus: bool,
    /// A second, smaller line under the label (a task's summary); the row is then two lines high.
    pub detail: Option<&'a str>,
    /// The label is 12 px monospace (`.mono.small`) instead of the 13 px of the design's face.
    pub mono: bool,
}

impl<'a> RowSpec<'a> {
    /// A plain, enabled row of `role`.
    pub(crate) fn new(id: &'a str, label: &'a str, role: accesskit::Role) -> Self {
        Self {
            id,
            label,
            secondary: None,
            icon: None,
            role,
            toggled: None,
            selected: false,
            highlighted: false,
            enabled: true,
            gutter: false,
            mark: RowMark::None,
            height: H_SM,
            weight: 400,
            kind: RowKind::Popup,
            rule: false,
            quiet_focus: false,
            detail: None,
            mono: false,
        }
    }
}

/// Where the parts of a row go.
struct RowLayout {
    /// The mark slot.
    mark: Rect,
    /// The icon slot.
    icon: Rect,
    /// Left of the label.
    label_x: f32,
    /// Right edge for the secondary text.
    secondary_right: f32,
}

/// The slots of a row inside `rect`.
fn get_row_layout(rect: Rect, spec: &RowSpec<'_>) -> RowLayout {
    let pad = get_row_padding(spec.kind);
    let mut x = rect.left() + pad;
    let cy = rect.center().y;
    // The gutter slot is reserved even when unchecked, so labels of one menu line up
    let mark = Rect::from_center_size(Pos2::new(x + 7.0, cy), Vec2::splat(ICON_SM));
    // A gutter shifts the label right
    x += if spec.gutter { 20.0 } else { 0.0 };
    let icon = Rect::from_center_size(Pos2::new(x + 8.0, cy), Vec2::splat(16.0));
    // An icon shifts it further
    x += if spec.icon.is_some() {
        ROW_ICON + get_row_gap(spec.kind)
    } else {
        0.0
    };
    RowLayout {
        mark,
        icon,
        label_x: x,
        secondary_right: rect.right() - pad,
    }
}

/// The size of a row's leading glyph.
const ROW_ICON: f32 = 16.0;
/// The space between the rows of a list, a tree or a menu (`gap: 1px`).
const ROW_GAP: f32 = 1.0;

/// The padding at the sides of a row: 10 px for the design's list, tree and menu rows (`padding: 0 10px`), 8 px for a popup row.
fn get_row_padding(kind: RowKind) -> f32 {
    // Only the popup row keeps the old 8 px
    if kind == RowKind::Popup { SPACE_8 } else { 10.0 }
}

/// The gap between a row's glyph and its label: 10 px in the design (`gap: 10px`), 8 px in a popup row.
fn get_row_gap(kind: RowKind) -> f32 {
    // Only the popup row keeps the old 8 px
    if kind == RowKind::Popup { SPACE_8 } else { 10.0 }
}

/// The corner radius of a row: 5 px for a list or a menu row (`border-radius: 5px`), the small radius otherwise.
fn get_row_radius(kind: RowKind) -> f32 {
    // `.li` and `.mi` are 5 px, the rest `--sx-radius-sm`
    match kind {
        RowKind::List | RowKind::Menu => 5.0,
        RowKind::Popup | RowKind::Tree => look::get_radius(),
    }
}

/// The colours of a row: the popup look for a select, the design CSS look for a list, a tree or a menu.
fn get_row_colors(theme: &Theme, spec: &RowSpec<'_>, highlighted: bool) -> look::RowLook {
    // Each kind has its own look function
    match spec.kind {
        RowKind::Popup => look::get_row_look(theme, highlighted, spec.selected, spec.enabled),
        RowKind::List | RowKind::Tree | RowKind::Menu => {
            look::get_css_row_look(theme, spec.kind, highlighted, spec.selected, spec.enabled)
        }
    }
}

/// The accessible name of a row: its label, then its detail line under it.
fn get_row_name(spec: &RowSpec<'_>) -> String {
    // A row with a detail line reads both lines, one under the other
    match spec.detail {
        Some(detail) => format!("{}\n{detail}", spec.label),
        None => spec.label.to_owned(),
    }
}

/// The accessibility info of a row: checkable rows publish their state.
fn get_row_info(spec: &RowSpec<'_>) -> WidgetInfo {
    let name = get_row_name(spec);
    // Checkable rows carry a toggled state, the others only a name
    match spec.toggled {
        Some(on) => WidgetInfo::selected(spec.role, spec.enabled, on, name),
        None => WidgetInfo::labeled(spec.role, spec.enabled, name),
    }
}

/// Whether the row is drawn highlighted: by the keyboard, the pointer or focus (unless the row ignores focus).
fn is_highlighted(response: &Response, spec: &RowSpec<'_>) -> bool {
    spec.highlighted || response.hovered() || (response.has_focus() && !spec.quiet_focus)
}

/// Draws one row and returns its response.
pub(crate) fn row(ui: &mut Ui, theme: &Theme, spec: &RowSpec<'_>) -> Response {
    // A full-width row of the height the spec asks for (the standard small height unless it says otherwise)
    let size = Vec2::new(ui.available_width(), spec.height);
    let (rect, response) = ui.allocate_exact_size(size, look::get_sense(spec.enabled));
    response.widget_info(|| get_row_info(spec));
    // The colours follow hover, selection and the enabled state
    let colors = get_row_colors(theme, spec, is_highlighted(&response, spec));
    let layout = get_row_layout(rect, spec);
    // Texts, then marks and icon, then the stable id
    paint_row_text(
        ui.painter(),
        rect,
        spec,
        (&layout, &colors),
        theme.palette().separator,
    );
    paint_row_marks(ui, spec, &layout, &colors);
    a11y::annotate(ui.ctx(), &response, spec.id);
    response
}

/// The surface of a selectable list row with content of its own (`.li`, and `.li.on` with its accent bar): takes `height`
/// across the width, paints the hover and selected look and reports presses. What is drawn over it afterwards takes its own
/// presses.
pub fn list_row_surface(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    selected: bool,
    height: f32,
) -> (Response, Rect) {
    let size = Vec2::new(ui.available_width(), height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(accesskit::Role::ListBoxOption, true, selected, label));
    // The row stays lit while the pointer is over one of the things on it
    let colors = look::get_css_row_look(
        theme,
        RowKind::List,
        ui.rect_contains_pointer(rect),
        selected,
        true,
    );
    crate::gradient::render_fill(
        ui.painter(),
        rect,
        get_row_radius(RowKind::List),
        colors.fill,
        colors.gradient,
    );
    render_row_bar(ui.painter(), rect, colors.bar);
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_selected(ui.ctx(), &response, selected);
    (response, rect)
}

/// Paints the background and the texts of a row.
fn paint_row_text(
    painter: &Painter,
    rect: Rect,
    spec: &RowSpec<'_>,
    (layout, colors): (&RowLayout, &look::RowLook),
    separator: Color32,
) {
    crate::gradient::render_fill(
        painter,
        rect,
        get_row_radius(spec.kind),
        colors.fill,
        colors.gradient,
    );
    // The selected list row has the accent bar at its left edge
    render_row_bar(painter, rect, colors.bar);
    // A group row shows its caption between rules, any other row its label at the left
    if spec.rule {
        render_row_caption(painter, rect, spec, (colors, separator));
    } else {
        render_row_label(painter, spec, layout, colors, rect);
        render_row_detail(painter, spec, layout, colors, rect);
    }
    // The secondary text sits at the right edge
    if let Some(text) = spec.secondary {
        let galley = painter.layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(12.0),
            colors.secondary,
        );
        let at = Pos2::new(
            layout.secondary_right - galley.size().x,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(at, galley, colors.secondary);
    }
}

/// Paints the label of a row, vertically centred, at the label slot.
fn render_row_label(
    painter: &Painter,
    spec: &RowSpec<'_>,
    layout: &RowLayout,
    colors: &look::RowLook,
    rect: Rect,
) {
    let label = painter.layout_no_wrap(spec.label.to_owned(), get_row_font(spec), colors.text);
    let y = get_label_middle(rect, spec) - label.size().y / 2.0;
    painter.galley(Pos2::new(layout.label_x, y), label, colors.text);
}

/// The font of a row's label: 12 px monospace for a mono row, the design's 13 px otherwise.
fn get_row_font(spec: &RowSpec<'_>) -> egui::FontId {
    // A mono row is the code face
    if spec.mono {
        egui::FontId::monospace(12.0)
    } else {
        crate::fonts::font(13.0, spec.weight)
    }
}

/// The height of a two-line row (the old picture's rows are 49 px apart with no gap).
pub(crate) const DETAIL_ROW_H: f32 = 49.0;
/// How far below the top of a two-line row the middle of its label lies (the label's glyphs end 22 px under the top, as in the old picture).
const LABEL_MIDDLE: f32 = 16.0;
/// How far below the top of a two-line row the middle of its detail lies (the detail's glyphs start 27 px under the top).
const DETAIL_MIDDLE: f32 = 33.0;

/// The vertical middle of the label: the row's middle, or the middle of the upper line of a two-line row.
fn get_label_middle(rect: Rect, spec: &RowSpec<'_>) -> f32 {
    // A row with a detail line keeps its label in the upper line box
    if spec.detail.is_some() {
        rect.top() + LABEL_MIDDLE
    } else {
        rect.center().y
    }
}

/// Paints the detail line of a two-line row (`.s`: 12 px, the secondary text colour) under the label; nothing without a detail.
fn render_row_detail(
    painter: &Painter,
    spec: &RowSpec<'_>,
    layout: &RowLayout,
    colors: &look::RowLook,
    rect: Rect,
) {
    // Only a two-line row has the second line
    if let Some(detail) = spec.detail {
        let galley = painter.layout_no_wrap(detail.to_owned(), crate::fonts::font(12.0, 400), colors.detail);
        painter.galley(
            Pos2::new(layout.label_x, rect.top() + DETAIL_MIDDLE - galley.size().y / 2.0),
            galley,
            colors.detail,
        );
    }
}

/// Letter spacing of a group caption (`letter-spacing: .06em` of 11 px).
const CAPTION_SPACING: f32 = 0.66;
/// The space between a group caption and its rules (`gap: 10px`).
const CAPTION_GAP: f32 = 10.0;

/// Paints the caption of a group row (`.li.group`: 11 px, uppercase, 600, tertiary) centred between a rule on each side that stretch
/// to the row's 10 px padding.
fn render_row_caption(
    painter: &Painter,
    rect: Rect,
    spec: &RowSpec<'_>,
    (colors, separator): (&look::RowLook, Color32),
) {
    let mut job = egui::text::LayoutJob::default();
    // The letter spacing has no layout of its own: it is part of the text format
    job.append(
        &spec.label.to_uppercase(),
        0.0,
        egui::TextFormat {
            font_id: crate::fonts::font(11.0, 600),
            color: colors.secondary,
            extra_letter_spacing: CAPTION_SPACING,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let (left, right) = (
        rect.left() + get_row_padding(spec.kind),
        rect.right() - get_row_padding(spec.kind),
    );
    let mid = rect.center().x;
    let half = galley.size().x / 2.0;
    // Each rule is 1 px high at the middle of the row and ends a gap before the caption
    let rule = Stroke::new(1.0, separator);
    painter.hline(left..=(mid - half - CAPTION_GAP), rect.center().y, rule);
    painter.hline((mid + half + CAPTION_GAP)..=right, rect.center().y, rule);
    painter.galley(
        Pos2::new(mid - half, rect.center().y - galley.size().y / 2.0),
        galley,
        colors.secondary,
    );
}

/// Paints the 3 px accent bar of a selected list row, 7 px short of the top and the bottom (`.li.on::before`); nothing without a colour.
fn render_row_bar(painter: &Painter, rect: Rect, bar: Option<Color32>) {
    // Only a selected list row has a bar
    if let Some(color) = bar {
        let bar = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + 7.0),
            Pos2::new(rect.left() + 3.0, rect.bottom() - 7.0),
        );
        painter.rect_filled(bar, 2.0, color);
    }
}

/// Paints the gutter mark and the icon of a row.
fn paint_row_marks(ui: &mut Ui, spec: &RowSpec<'_>, layout: &RowLayout, colors: &look::RowLook) {
    // The mark only shows for checked rows
    if spec.toggled == Some(true) {
        paint_mark(ui, spec.mark, layout.mark, colors.text);
    }
    // The leading icon is optional
    if let Some(icon) = spec.icon {
        icon.image(ROW_ICON).tint(colors.icon).paint_at(ui, layout.icon);
    }
}

/// Paints a tick or a dot in `rect`.
fn paint_mark(ui: &mut Ui, mark: RowMark, rect: Rect, color: Color32) {
    // A tick is an icon, a dot is a small disc, nothing draws nothing
    match mark {
        RowMark::Check => {
            Icon::Check.image(ICON_SM).tint(color).paint_at(ui, rect);
        }
        RowMark::Dot => {
            ui.painter().circle_filled(rect.center(), 3.0, color);
        }
        RowMark::None => {}
    }
}

/// One tab header.
#[derive(Debug, Clone, Copy)]
pub struct TabSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Whether it can be selected.
    pub enabled: bool,
}

/// The height of a tab: 8 px, the 18 px line, 8 px and its 2 px underline (`.tabs > span`).
const TAB_HEIGHT: f32 = 36.0;
/// The side padding of a tab (`.tabs > span { padding: 8px 12px }`).
const TAB_PAD: f32 = 12.0;
/// The space between two tabs (`.tabs { gap: 4px }`).
const TAB_GAP: f32 = 4.0;
/// Where the label's middle is below the top of its tab: the padding and half the line.
const TAB_LABEL_MIDDLE: f32 = 17.0;

/// Draws one tab header and returns its response.
fn tab(ui: &mut Ui, theme: &Theme, spec: &TabSpec<'_>, selected: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(
        spec.label.to_owned(),
        super::get_button_font(),
        Color32::PLACEHOLDER,
    );
    let size = Vec2::new(galley.size().x + 2.0 * TAB_PAD, TAB_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, look::get_sense(spec.enabled));
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Tab, spec.enabled, spec.label));
    // Look from the interaction state and whether the tab is the selected one
    let interaction = look::get_interaction(&response, spec.enabled);
    let colors = look::get_tab_look(theme, selected, interaction);
    // Hover fill, label, then the 2px underline along the bottom edge
    let painter = ui.painter();
    painter.rect_filled(rect, look::get_radius(), colors.fill);
    let top = rect.top() + TAB_LABEL_MIDDLE - galley.size().y / 2.0;
    painter.galley(Pos2::new(rect.left() + TAB_PAD, top), galley, colors.text);
    painter.hline(
        rect.x_range(),
        rect.bottom() - 1.0,
        Stroke::new(2.0, colors.underline),
    );
    painter.rect_stroke(
        rect,
        look::get_radius(),
        look::get_focus_stroke(theme, interaction.focused),
        StrokeKind::Inside,
    );
    a11y::annotate(ui.ctx(), &response, spec.id);
    a11y::set_selected(ui.ctx(), &response, selected);
    response
}

/// Draws a tab list; click, Left/Right (wrapping, skipping disabled tabs), Home and End change `selected`.
/// Returns whether the selection changed.
pub fn tabs(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    specs: &[TabSpec<'_>],
    selected: &mut usize,
) -> bool {
    let before = *selected;
    let enabled: Vec<bool> = specs.iter().map(|t| t.enabled).collect();
    // The line under the whole list goes below the tabs' own underlines: its place is kept before they are painted
    let line = ui.painter().add(egui::Shape::Noop);
    let across = ui.available_rect_before_wrap().x_range();
    let row = ui.scope(|ui| {
        a11y::describe_ui(ui, accesskit::Role::TabList, label, id);
        ui.spacing_mut().item_spacing.x = TAB_GAP;
        ui.horizontal(|ui| {
            specs
                .iter()
                .enumerate()
                .map(|(i, t)| tab(ui, theme, t, i == before))
                .collect::<Vec<_>>()
        })
        .inner
    });
    let stroke = Stroke::new(1.0, theme.palette().border);
    let under = row.response.rect.bottom() - 0.5;
    ui.painter().set(line, egui::Shape::hline(across, under, stroke));
    let responses = row.inner;
    // A click selects the clicked tab
    for (i, r) in responses.iter().enumerate() {
        // Disabled tabs never report clicks
        if r.clicked() {
            *selected = i;
        }
    }
    let keys = input::take_group_keys(ui, responses.iter().any(Response::has_focus), true);
    // Keys move the selection and the focus together
    apply_group_keys(&responses, &keys, &enabled, selected);
    *selected != before
}

/// Moves the selection and the focus to the group member the keys point at.
pub(crate) fn apply_group_keys(
    responses: &[Response],
    keys: &input::GroupKeys,
    enabled: &[bool],
    selected: &mut usize,
) {
    // No key, or nothing to move to, keeps the selection
    if let Some(next) = logic::group_target(keys.delta, keys.home, keys.end, *selected, enabled) {
        *selected = next;
        focus_response(responses, next);
    }
}

/// Moves the focus to the response at `index` when there is one.
pub(crate) fn focus_response(responses: &[Response], index: usize) {
    // A stale index has nothing to focus
    if let Some(r) = responses.get(index) {
        r.request_focus();
    }
}

/// One entry of a list box.
#[derive(Debug, Clone, Copy)]
pub struct ListItem<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
}

/// The list key an egui key press stands for.
fn get_list_key(down: bool, up: bool, home: bool, end: bool) -> ListKey {
    // Each press maps to its own move; several at once resolve in this order
    match (down, up, home, end) {
        (true, _, _, _) => ListKey::Down,
        (_, true, _, _) => ListKey::Up,
        (_, _, true, _) => ListKey::Home,
        (_, _, _, true) => ListKey::End,
        _ => ListKey::Other,
    }
}

/// Consumes the list keys while the list owns the focus.
pub(crate) fn take_list_key(ui: &Ui, active: bool) -> ListKey {
    // Keys of an unfocused list belong to someone else
    if !active {
        return ListKey::Other;
    }
    let down = input::take_key(ui, egui::Key::ArrowDown);
    let up = input::take_key(ui, egui::Key::ArrowUp);
    let home = input::take_key(ui, egui::Key::Home);
    let end = input::take_key(ui, egui::Key::End);
    get_list_key(down, up, home, end)
}

/// Height of a list row (`.li { min-height: 34px }`).
const LIST_ROW_H: f32 = 34.0;

/// How the frame of a list box lays its rows out.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ListFrame {
    /// Padding between the border and the rows.
    margin: f32,
    /// Space between two rows.
    gap: f32,
    /// The frame takes the height that is left and scrolls its rows (`.list.grow`).
    fill: bool,
    /// The rows' words are 12 px monospace (`.mono.small`).
    mono: bool,
}

/// The design's list: 4 px of padding, rows 1 px apart, as high as its rows.
const INSET_LIST: ListFrame = ListFrame {
    margin: SPACE_4,
    gap: ROW_GAP,
    fill: false,
    mono: false,
};
/// The design's list that takes the height it is given and scrolls its rows (`.list.grow`): 4 px of padding, rows 1 px apart.
const INSET_FILLING_LIST: ListFrame = ListFrame {
    margin: SPACE_4,
    gap: ROW_GAP,
    fill: true,
    mono: false,
};
/// The list of the toolbar editors: rows flush with the border and 34 px apart, filling the room that is left.
const FLUSH_LIST: ListFrame = ListFrame {
    margin: 0.0,
    gap: 0.0,
    fill: true,
    mono: false,
};
/// The flush list whose rows carry their words in 12 px monospace (the clipboard viewer's formats).
const FLUSH_MONO_LIST: ListFrame = ListFrame {
    mono: true,
    ..FLUSH_LIST
};

/// Draws the inset frame of a list box (`.list`): the inset colour, a 1 px border, small corners, the padding and gap of `frame`.
fn render_list_frame<R>(
    ui: &mut Ui,
    theme: &Theme,
    frame: ListFrame,
    add_rows: impl FnOnce(&mut Ui) -> R,
) -> R {
    let p = theme.palette();
    egui::Frame::new()
        .fill(p.bg_inset)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_SM)
        .inner_margin(frame.margin)
        .show(ui, |ui| {
            // The frame spans the width it is given
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = frame.gap;
            // A filling frame scrolls its rows in the height it has, any other is as high as they are
            if frame.fill {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, add_rows)
                    .inner
            } else {
                add_rows(ui)
            }
        })
        .inner
}

/// What a list box reports in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListBoxOut {
    /// The newly selected index (a click, or an arrow, Home or End move).
    pub selected: Option<usize>,
    /// The index of the row a double click opened.
    pub opened: Option<usize>,
}

/// Draws a single-selection list box; click and arrows/Home/End select. Returns the newly selected index.
pub fn list_box(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    items: &[ListItem<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    list_box_opening(ui, theme, id, label, items, selected).selected
}

/// [`list_box`] that also reports the row a double click opened (a double click selects the row as well).
pub fn list_box_opening(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    items: &[ListItem<'_>],
    selected: Option<usize>,
) -> ListBoxOut {
    // Each item is a plain list row
    let rows: Vec<ListRow<'_>> = items
        .iter()
        .map(|item| ListRow {
            id: item.id,
            label: item.label,
            icon: None,
            rule: false,
            detail: None,
        })
        .collect();
    render_list_box(ui, theme, (id, label), &rows, (selected, INSET_LIST))
}

/// One row of a list box with a glyph: the rows of the toolbar editors.
#[derive(Debug, Clone, Copy)]
pub struct ListRow<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Glyph before the label.
    pub icon: Option<Icon>,
    /// A group row: the label is a caption between two rules (`.li.group`), still selectable.
    pub rule: bool,
    /// A second, smaller line under the label; the row is then two lines high.
    pub detail: Option<&'a str>,
}

/// Draws the inset frame of a list box (`.list`) around rows the caller draws itself (a row with a check box), as high as the rows are.
pub fn inset_list_frame<R>(ui: &mut Ui, theme: &Theme, add_rows: impl FnOnce(&mut Ui) -> R) -> R {
    render_list_frame(ui, theme, INSET_LIST, add_rows)
}

/// Draws an inset list box (`.list`) whose rows can have a glyph and a second line, as tall as its rows are; click and arrows select, as in
/// [`list_box`]. Returns the newly selected index.
pub fn inset_list_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    rows: &[ListRow<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    render_list_box(ui, theme, (id, label), rows, (selected, INSET_LIST)).selected
}

/// Draws an inset list box (`.list.grow`) that fills the room it is given and scrolls its rows when there are more; the padding, the
/// rows and the keys are those of [`inset_list_box`]. Returns the newly selected index.
pub fn inset_filling_list_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    rows: &[ListRow<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    render_list_box(ui, theme, (id, label), rows, (selected, INSET_FILLING_LIST)).selected
}

/// Draws a list box whose rows touch its border and fill the room that is left, scrolling when there are more; click and arrows
/// select, as in [`list_box`]. Returns the newly selected index.
pub fn flush_list_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    rows: &[ListRow<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    render_list_box(ui, theme, (id, label), rows, (selected, FLUSH_LIST)).selected
}

/// [`flush_list_box`] whose rows carry their words in 12 px monospace (`.li > .mono.small`). Returns the newly selected index.
pub fn flush_mono_list_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    rows: &[ListRow<'_>],
    selected: Option<usize>,
) -> Option<usize> {
    render_list_box(ui, theme, (id, label), rows, (selected, FLUSH_MONO_LIST)).selected
}

/// The height of a list row: 34 px, or two lines high when it has a detail.
fn get_list_row_height(detail: Option<&str>) -> f32 {
    // A row with a detail line is higher
    if detail.is_some() {
        DETAIL_ROW_H
    } else {
        LIST_ROW_H
    }
}

/// Draws the rows in a list frame and reads the pointer and the keys.
fn render_list_box(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    items: &[ListRow<'_>],
    (selected, frame): (Option<usize>, ListFrame),
) -> ListBoxOut {
    let scope = ui.scope_builder(
        UiBuilder::new()
            .sense(Sense::focusable_noninteractive())
            .accessibility_role(accesskit::Role::ListBox),
        |ui| {
            a11y::describe_ui(ui, accesskit::Role::ListBox, label, id);
            render_list_frame(ui, theme, frame, |ui| {
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let mut spec = RowSpec::new(item.id, item.label, accesskit::Role::ListBoxOption);
                        spec.selected = selected == Some(i);
                        spec.kind = RowKind::List;
                        spec.height = get_list_row_height(item.detail);
                        spec.icon = item.icon;
                        spec.rule = item.rule;
                        spec.detail = item.detail;
                        spec.mono = frame.mono;
                        row(ui, theme, &spec)
                    })
                    .collect::<Vec<_>>()
            })
        },
    );
    // The list node knows the rectangle of the frame it was drawn in
    a11y::set_bounds(ui.ctx(), scope.response.id, scope.response.rect);
    let clicked = scope.inner.iter().position(Response::clicked);
    // The row a double click landed on
    let opened = scope.inner.iter().position(Response::double_clicked);
    // A pointer or assistive click puts the focus in the list so the arrows work next
    if let Some(n) = clicked {
        focus_response(&scope.inner, n);
    }
    let active = scope.response.has_focus() || scope.inner.iter().any(Response::has_focus);
    let key = take_list_key(ui, active);
    // A click wins over a key move
    ListBoxOut {
        selected: clicked
            .or_else(|| logic::next_index(key, selected, items.len()).filter(|&n| Some(n) != selected)),
        opened,
    }
}

/// Height of a top-level row of the tree (`.tree .ti { height: 34px }`).
const TREE_ROW_H: f32 = 34.0;
/// Height of a child row (`.tree .ti.child { height: 30px }`).
const TREE_CHILD_ROW_H: f32 = 30.0;
/// Space between rows (`.tree { gap: 1px }`).
const TREE_GAP: f32 = 1.0;
/// What the first page row is lower than the window style's own spacing under the search box (the old gap is 10 px, the style's is 8).
const SEARCH_GAP: f32 = 2.0;
/// Indent of the children of a row (`.tree .ti.child { margin-left: 22px }`).
const TREE_INDENT: f32 = 22.0;

/// The height of a tree row: a child row is lower than a top-level one.
fn get_tree_row_height(child: bool) -> f32 {
    // Children of a page are 30 px, the pages themselves 34 px
    if child { TREE_CHILD_ROW_H } else { TREE_ROW_H }
}

/// Draws the 1 px guide line 12 px left of a child row, as high as the row (`.tree .ti.child::before`); a top-level row has none.
fn render_tree_guide(ui: &Ui, theme: &Theme, row: Rect, child: bool) {
    // Only child rows have the line
    if !child {
        return;
    }
    let x = row.left() - 12.0;
    ui.painter()
        .vline(x, row.y_range(), Stroke::new(1.0, theme.palette().border));
}

/// Draws one tree node and its children; returns the id a click selected.
fn tree_node(
    ui: &mut Ui,
    theme: &Theme,
    node: &TreeNode,
    selected: Option<&str>,
    (child, top_weight): (bool, u16),
) -> Option<String> {
    let mut spec = RowSpec::new(&node.id, &node.label, accesskit::Role::TreeItem);
    spec.selected = node.current || selected == Some(node.id.as_str());
    spec.icon = node.icon;
    spec.height = get_tree_row_height(child);
    spec.kind = RowKind::Tree;
    // `.ti.child` is regular; a top row has the weight of the tree it is in
    spec.weight = if child { TREE_REGULAR } else { top_weight };
    let response = row(ui, theme, &spec);
    // A child row has the guide line to its left
    render_tree_guide(ui, theme, response.rect, child);
    // Parents are always expanded; leaves have no expanded state
    if !node.children.is_empty() {
        a11y::set_expanded(ui.ctx(), &response, true);
    }
    let own = response
        .clicked()
        .then(|| logic::resolve_selection(node).to_owned());
    // A leaf has no block of children: an empty indent would still add a row gap
    let nested = (!node.children.is_empty())
        .then(|| render_children(ui, theme, node, selected))
        .flatten();
    own.or(nested)
}

/// Draws the children of `node` indented under it; returns the id a click selected.
fn render_children(ui: &mut Ui, theme: &Theme, node: &TreeNode, selected: Option<&str>) -> Option<String> {
    ui.indent(Id::unique(&node.id), |ui| {
        node.children
            .iter()
            .filter_map(|c| tree_node(ui, theme, c, selected, (true, TREE_REGULAR)))
            .next()
    })
    .inner
}

/// The weight of a child row, and of every row of a tree of buttons (the body weight).
const TREE_REGULAR: u16 = 400;
/// The weight of a top row of a plain tree (`.tree .ti`).
const TREE_MEDIUM: u16 = 500;

/// Draws a tree; selecting a parent selects its first leaf. Returns the id of a click.
pub fn tree(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    nodes: &[TreeNode],
    selected: Option<&str>,
) -> Option<String> {
    tree_rows(ui, theme, (id, label), (nodes, selected), TREE_MEDIUM)
}

/// A [`tree`] whose rows the old window draws as buttons (`.tree button.ti { font: inherit }`): the body weight.
pub fn button_tree(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    nodes: &[TreeNode],
    selected: Option<&str>,
) -> Option<String> {
    tree_rows(ui, theme, (id, label), (nodes, selected), TREE_REGULAR)
}

/// The tree with its top rows at `top_weight`.
fn tree_rows(
    ui: &mut Ui,
    theme: &Theme,
    (id, label): (&str, &str),
    (nodes, selected): (&[TreeNode], Option<&str>),
    top_weight: u16,
) -> Option<String> {
    ui.scope(|ui| {
        a11y::describe_ui(ui, accesskit::Role::Tree, label, id);
        // Rows a pixel apart, children indented
        ui.spacing_mut().item_spacing.y = TREE_GAP;
        ui.spacing_mut().indent = TREE_INDENT;
        // The first clicked node reports (a frame has at most one click)
        nodes
            .iter()
            .filter_map(|n| tree_node(ui, theme, n, selected, (false, top_weight)))
            .next()
    })
    .inner
}

/// One button of a toolbar.
#[derive(Debug, Clone, Copy)]
pub struct ToolbarItem<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// The glyph.
    pub icon: Icon,
    /// Accessible name and tooltip.
    pub label: &'a str,
    /// Shortcut shown in the tooltip.
    pub shortcut: Option<&'a str>,
    /// Pressed state.
    pub active: bool,
    /// Whether it reacts.
    pub enabled: bool,
}

/// Draws a toolbar of icon buttons; returns the index of the clicked one.
pub fn toolbar(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    items: &[ToolbarItem<'_>],
) -> Option<usize> {
    // A toolbar is a row of toolbar-variant icon buttons; the clicked one is reported
    ui.scope(|ui| {
        a11y::describe_ui(ui, accesskit::Role::Toolbar, label, id);
        ui.horizontal(|ui| {
            items
                .iter()
                .map(|item| {
                    let spec = IconButtonSpec {
                        id: item.id,
                        icon: item.icon,
                        label: item.label,
                        shortcut: item.shortcut,
                        variant: ButtonVariant::Toolbar,
                        active: item.active,
                        enabled: item.enabled,
                    };
                    let response = icon_button(ui, theme, &spec);
                    // The pressed state is published too, so a tool that is on can be told from one that is off
                    a11y::set_selected(ui.ctx(), &response, item.active);
                    response
                })
                .collect::<Vec<_>>()
        })
        .inner
        .iter()
        .position(Response::clicked)
    })
    .inner
}

/// What an item does when picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKind {
    /// A plain command.
    Normal,
    /// The menu's default command (`.mi.bold`): bold, and it takes the focus while nothing else has it, without showing it.
    Primary,
    /// A checkable command with its state.
    Check(bool),
    /// One of a radio set with its state.
    Radio(bool),
}

/// One menu item.
#[derive(Debug, Clone, Copy)]
pub struct MenuItem<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Leading glyph.
    pub icon: Option<Icon>,
    /// Shortcut shown at the right.
    pub shortcut: Option<&'a str>,
    /// Plain, checkable or radio.
    pub kind: MenuKind,
    /// Whether it can be picked.
    pub enabled: bool,
}

/// An entry of a menu: an item or a divider.
#[derive(Debug, Clone, Copy)]
pub enum MenuEntry<'a> {
    /// A command.
    Item(MenuItem<'a>),
    /// A divider line.
    Separator,
}

/// Whether an entry can be picked.
fn is_entry_enabled(entry: &MenuEntry<'_>) -> bool {
    // Dividers are never pickable
    match entry {
        MenuEntry::Item(item) => item.enabled,
        MenuEntry::Separator => false,
    }
}

/// The row of a menu item: role, checked state and mark follow its kind.
fn get_menu_row<'a>(item: &MenuItem<'a>, highlighted: bool, gutter: bool) -> RowSpec<'a> {
    // The role and the state published for each kind of item
    let (role, toggled, mark) = match item.kind {
        MenuKind::Normal | MenuKind::Primary => (accesskit::Role::MenuItem, None, RowMark::None),
        MenuKind::Check(on) => (accesskit::Role::MenuItemCheckBox, Some(on), RowMark::Check),
        MenuKind::Radio(on) => (accesskit::Role::MenuItemRadio, Some(on), RowMark::Dot),
    };
    let mut spec = RowSpec::new(item.id, item.label, role);
    spec.secondary = item.shortcut;
    spec.icon = item.icon;
    spec.toggled = toggled;
    spec.mark = mark;
    spec.highlighted = highlighted;
    spec.enabled = item.enabled;
    spec.gutter = gutter;
    spec.kind = RowKind::Menu;
    spec.height = MENU_ROW_H;
    // The default command is bold and its focus is not shown
    spec.weight = get_menu_weight(item.kind);
    spec.quiet_focus = item.kind == MenuKind::Primary;
    spec
}

/// The CSS weight of a menu label: 600 for the default command (`.mi.bold`), 400 otherwise.
fn get_menu_weight(kind: MenuKind) -> u16 {
    // Only the default command is bold
    if kind == MenuKind::Primary { 600 } else { 400 }
}

/// Height of a menu row (`.menu .mi { height: 30px }`).
const MENU_ROW_H: f32 = 30.0;

/// Whether any item of the menu is checkable (then every row reserves the gutter).
fn has_gutter(entries: &[MenuEntry<'_>]) -> bool {
    entries
        .iter()
        .any(|e| matches!(e, MenuEntry::Item(i) if matches!(i.kind, MenuKind::Check(_) | MenuKind::Radio(_))))
}

/// Draws a menu item row and publishes its shortcut to assistive technology.
fn menu_item_row(
    ui: &mut Ui,
    theme: &Theme,
    item: &MenuItem<'_>,
    highlighted: bool,
    gutter: bool,
) -> Response {
    let response = row(ui, theme, &get_menu_row(item, highlighted, gutter));
    // The default command takes the focus while nothing else has it
    if item.kind == MenuKind::Primary && ui.memory(|m| m.focused().is_none()) {
        response.request_focus();
    }
    // Only commands that have a shortcut publish one
    if let Some(shortcut) = item.shortcut {
        a11y::set_shortcut(ui.ctx(), &response, shortcut);
    }
    response
}

/// Draws one entry; a divider has no response.
fn menu_entry(
    ui: &mut Ui,
    theme: &Theme,
    entry: &MenuEntry<'_>,
    highlighted: bool,
    gutter: bool,
) -> Option<Response> {
    // Dividers are plain lines, items are rows
    match entry {
        MenuEntry::Item(item) => Some(menu_item_row(ui, theme, item, highlighted, gutter)),
        MenuEntry::Separator => render_menu_separator(ui, theme),
    }
}

/// The height of a menu divider with its margin (`.menu .ms`: a 1 px line with 4 px above and 4 px below).
const MENU_SEPARATOR_BOX: f32 = 9.0;
/// The margin above (and below) the line of a menu divider.
const MENU_SEPARATOR_MARGIN: f32 = 4.0;
/// The space left and right of the line of a menu divider (`margin: 4px 6px`).
const MENU_SEPARATOR_INSET: f32 = 6.0;

/// Draws a menu divider: a 1 px line in the separator colour with the margins of `.menu .ms`; it has no response.
fn render_menu_separator(ui: &mut Ui, theme: &Theme) -> Option<Response> {
    // The box spans the menu's width; the line sits inside it, inset on both sides and 4 px below its top
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), MENU_SEPARATOR_BOX),
        Sense::hover(),
    );
    let top = area.top() + MENU_SEPARATOR_MARGIN;
    let line = Rect::from_min_max(
        Pos2::new(area.left() + MENU_SEPARATOR_INSET, top),
        Pos2::new(area.right() - MENU_SEPARATOR_INSET, top + 1.0),
    );
    ui.painter().rect_filled(line, 0.0, theme.palette().separator);
    None
}

/// Whether the keyboard highlight sits on row `index`.
fn is_menu_highlighted(focused: bool, current: Option<usize>, index: usize) -> bool {
    focused && current == Some(index)
}

/// Draws a menu; returns the index (into `entries`) of the item picked by click, or by Enter on the highlight while
/// the menu has focus. Arrow keys move the highlight over enabled items with wrap.
pub fn menu_list(ui: &mut Ui, theme: &Theme, id: &str, entries: &[MenuEntry<'_>]) -> Option<usize> {
    // The stored highlight wins; a fresh menu starts on its first enabled item
    let key = ui.make_persistent_id((id, "highlight"));
    let enabled: Vec<bool> = entries.iter().map(is_entry_enabled).collect();
    let stored: Option<usize> = ui.data(|d| d.get_temp::<Option<usize>>(key)).flatten();
    let current = stored.or_else(|| logic::first_enabled(&enabled));
    let gutter = has_gutter(entries);
    let scope = ui.scope_builder(
        UiBuilder::new()
            .sense(Sense::focusable_noninteractive())
            .accessibility_role(accesskit::Role::Menu),
        |ui| {
            a11y::describe_unnamed_ui(ui, accesskit::Role::Menu, id);
            // The rows of a menu are a pixel apart (`.menu { gap: 1px }`)
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            // The keyboard highlight shows only while the menu owns the focus
            let focused = ui.memory(|m| m.has_focus(ui.unique_id()));
            entries
                .iter()
                .enumerate()
                .map(|(i, e)| menu_entry(ui, theme, e, is_menu_highlighted(focused, current, i), gutter))
                .collect::<Vec<_>>()
        },
    );
    // A click picks the row it landed on
    let clicked = scope
        .inner
        .iter()
        .position(|r| r.as_ref().is_some_and(Response::clicked));
    // Arrows move the highlight over enabled rows; Enter picks it
    let delta = take_menu_delta(ui, scope.response.has_focus());
    let next = current.and_then(|c| logic::cycle_index(c, &enabled, delta).filter(|_| delta != 0));
    ui.data_mut(|d| d.insert_temp(key, next.or(current)));
    let entered = take_menu_enter(ui, scope.response.has_focus(), current);
    clicked.or(entered)
}

/// The arrow direction pressed while the menu has focus.
fn take_menu_delta(ui: &Ui, focused: bool) -> isize {
    // Keys of an unfocused menu belong to someone else
    if focused { input::take_arrows(ui) } else { 0 }
}

/// The highlighted index when Enter is pressed while the menu has focus.
fn take_menu_enter(ui: &Ui, focused: bool, current: Option<usize>) -> Option<usize> {
    // Enter activates the highlight only while the menu owns the focus
    if focused && input::take_key(ui, egui::Key::Enter) {
        current
    } else {
        None
    }
}

/// Attaches a context menu to `target` (opens on a secondary click); returns the picked index and closes after it.
pub fn context_menu(target: &Response, theme: &Theme, id: &str, entries: &[MenuEntry<'_>]) -> Option<usize> {
    let shown = Popup::context_menu(target).show(|ui| menu_list(ui, theme, id, entries));
    let picked = shown.and_then(|r| r.inner);
    // A pick closes the menu
    if picked.is_some() {
        Popup::close_id(&target.ctx, Popup::default_response_id(target));
    }
    picked
}

/// The settings navigation: a search box above the page tree, filtered while typing.
#[derive(Debug, Clone, Copy)]
pub struct SettingsNavSpec<'a> {
    /// Stable `s-…` id of the whole navigation.
    pub id: &'a str,
    /// Name and placeholder of the search box.
    pub search_label: &'a str,
    /// Name of the page tree.
    pub tree_label: &'a str,
}

/// Draws the settings navigation over `nodes`; returns the page id a click selected.
pub fn settings_navigation(
    ui: &mut Ui,
    theme: &Theme,
    spec: &SettingsNavSpec<'_>,
    nodes: &[TreeNode],
    selected: Option<&str>,
) -> Option<String> {
    // The query survives frames in temp memory; the tree shows only matching pages
    let query_key = ui.make_persistent_id((spec.id, "query"));
    let mut query: String = ui.data(|d| d.get_temp(query_key)).unwrap_or_default();
    let search_id = format!("{}-search", spec.id);
    let tree_id = format!("{}-tree", spec.id);
    let picked = ui
        .scope(|ui| {
            a11y::describe_ui(ui, accesskit::Role::Navigation, spec.tree_label, spec.id);
            let field = TextFieldSpec {
                id: &search_id,
                label: spec.search_label,
                hint: spec.search_label,
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: ui.available_width(),
            };
            // The search box carries the old window's magnifier in front of its text
            text_field_icon(ui, theme, &field, Icon::Search, &mut query);
            let visible = logic::filter_tree(nodes, &query);
            // The first page row is 10 px under the search box (`.shell .nav` gap): 2 px more than the rows' own spacing
            ui.add_space(SEARCH_GAP);
            // The whole column scrolls (`settings_nav` holds the scroll area), so the tree is drawn in flow
            // The old window draws these rows as buttons (`.tree button.ti { font: inherit }`): the body weight
            let rows = (visible.as_slice(), selected);
            tree_rows(ui, theme, (&tree_id, spec.tree_label), rows, TREE_REGULAR)
        })
        .inner;
    ui.data_mut(|d| d.insert_temp(query_key, query));
    picked
}

/// Draws only the visible rows of a very long list (`rows` rows of `row_h` points) inside a scroll area and returns
/// the range it drew.
pub fn virtual_list(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    label: &str,
    rows: usize,
    row_h: f32,
    mut add_row: impl FnMut(&mut Ui, usize),
) -> Range<usize> {
    let _ = theme;
    ui.scope(|ui| {
        a11y::describe_ui(ui, accesskit::Role::List, label, id);
        ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .show_rows(ui, row_h, rows, |ui, range| {
                // Only the rows in view run the caller's drawing code
                for row in range.clone() {
                    add_row(ui, row);
                }
                range
            })
            .inner
    })
    .inner
}
