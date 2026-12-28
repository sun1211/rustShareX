//! The popups of the main window: navigation submenus, the tools flyout and the context menus (S-SHELL-02/03).
//!
//! Original: `MenuView`, `BuildGridMenu`. Ported from: `$TS packages/ui-dom/src/main-window/{menu-view,flyout}.tsx`.
//! One `render_*` call per branch; which row is open and what a pick means is decided in `popup`, `state`, `events`.

use super::events::{Action, menu_action_of, task_action};
use super::popup::{PopupRow, RowHover, opening_after, rows_at, rows_of_menu};
use super::render::{Draw, aid, task_menu_rows};
use super::state::{ContextMenu, MainState, NavPopup};
use super::tools::{EDGE, FLYOUT_AREA, render_tools_flyout};
use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontId, Frame, Id, Margin, Order, Pos2, Rect, ScrollArea,
    Sense, Ui, UiBuilder, Vec2, WidgetInfo, accesskit,
};
use sx_menu_model::{MenuNode, Submenu};
use sx_ui_kit::a11y;
use sx_ui_kit::gradient::render_fill;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::shadow::{Elevation, get_frame_shadow, get_shadow_token};
use sx_ui_kit::theme::generated::RADIUS_MD;

/// Width of a popup level, at least (`.menu { min-width: 200px }`).
const POPUP_W: f32 = 200.0;
/// Room left of a row's label for the check or radio mark.
const LABEL_INSET: f32 = 26.0;
/// Room right of a row's label for the submenu chevron.
const CHEVRON_ROOM: f32 = 28.0;
/// Height of one popup row (`.menu .mi { height: 30px }`).
const ROW_H: f32 = 30.0;
/// The gap between rows (`.menu { gap: 1px }`).
const ROW_GAP: f32 = 1.0;
/// The padding of a level around its rows (`.menu { padding: 4px }`).
const MENU_PAD: i8 = 4;
/// The corner of a row (`.menu .mi { border-radius: 5px }`).
const ROW_RADIUS: f32 = 5.0;

/// The id of the navigation popups' levels.
const NAV_ROOT: &str = "s-main-nav-popup";
/// The id of the context menu's levels.
const TASK_ROOT: &str = "s-main-task-menu";

/// What one row reported this frame.
struct RowOut {
    id: String,
    enabled: bool,
    submenu: bool,
    clicked: bool,
    hovered: bool,
    rect: Rect,
}

/// What a popup (all its levels) reported.
#[derive(Default)]
struct PopupResult {
    picked: Option<String>,
    hover: Option<RowHover>,
    /// `hover` comes from a click, which counts wherever the pointer is going.
    clicked: bool,
    rects: Vec<Rect>,
}

/// Draws the open popups and closes them on an outside press.
pub fn render_popups(
    ctx: &Context,
    d: &Draw<'_>,
    state: &mut MainState,
    nav_rects: &[(String, Rect)],
    had_popup: bool,
    out: &mut Vec<Action>,
) {
    let mut keep: Vec<Rect> = nav_rects.iter().map(|(_, r)| *r).collect();
    // The navigation popup, then the context menu
    if let Some(popup) = state.nav.clone() {
        keep.extend(render_nav_popup(ctx, d, state, &popup, nav_rects, out));
    }
    // Choose by the condition for render popups
    if let Some(menu) = state.context.clone() {
        keep.extend(render_context_popup(ctx, d, state, &menu, out));
    }
    // Only popups that were open before this frame's press can be closed by it
    if had_popup {
        close_on_outside_press(ctx, state, &keep);
    }
}

/// The navigation popup of `popup`.
fn render_nav_popup(
    ctx: &Context,
    d: &Draw<'_>,
    state: &mut MainState,
    popup: &NavPopup,
    nav_rects: &[(String, Rect)],
    out: &mut Vec<Action>,
) -> Vec<Rect> {
    // Stop early when there is nothing to render nav popup
    let Some(sub) = find_submenu(&d.data.menu, &popup.nav) else {
        // Nothing to do for render nav popup
        return Vec::new();
    };
    let anchor = anchor_of(nav_rects, &popup.nav);
    // The tools entry is a grid flyout, every other entry a list
    if popup.nav == "tools" {
        render_tools_flyout(ctx, d, state, sub, anchor, out)
    } else {
        render_nav_list(ctx, d, state, sub, popup, anchor, out)
    }
}

/// A navigation submenu as nested lists.
fn render_nav_list(
    ctx: &Context,
    d: &Draw<'_>,
    state: &mut MainState,
    sub: &Submenu,
    popup: &NavPopup,
    anchor: Pos2,
    out: &mut Vec<Action>,
) -> Vec<Rect> {
    let rows = rows_of_menu(&sub.items, d.i18n);
    let result = render_levels(ctx, d, NAV_ROOT, anchor, &rows, &popup.path);
    // A pick runs the item's action and closes everything
    if let Some(id) = &result.picked {
        pick_menu(state, out, menu_action_of(&d.data.menu, id));
    }
    apply_hover(ctx, state, NAV_ROOT, &result);
    result.rects
}

/// The context menu (task menu, or the empty-area menu for no ids).
fn render_context_popup(
    ctx: &Context,
    d: &Draw<'_>,
    state: &mut MainState,
    menu: &ContextMenu,
    out: &mut Vec<Action>,
) -> Vec<Rect> {
    // The provider answers for the tasks the menu acts on
    let rows = task_menu_rows(d, &menu.ids);
    let result = render_levels(
        ctx,
        d,
        TASK_ROOT,
        Pos2::new(menu.pos.0, menu.pos.1),
        &rows,
        &menu.path,
    );
    // A pick runs the action on the menu's tasks and closes the menu
    if let Some(id) = &result.picked {
        pick_task(state, out, id, &menu.ids);
    }
    apply_hover(ctx, state, TASK_ROOT, &result);
    result.rects
}

/// Draws every open level of a popup, each to the right of the row that opened it.
fn render_levels(
    ctx: &Context,
    d: &Draw<'_>,
    root: &str,
    start: Pos2,
    rows: &[PopupRow],
    path: &[String],
) -> PopupResult {
    let mut result = PopupResult::default();
    let mut pos = start;
    // One popup per open level, plus the first
    for depth in 0..=path.len() {
        let level = rows_at(rows, path.get(..depth).unwrap_or(path));
        let outs = render_level(ctx, d, root, depth, pos, level, &mut result);
        pos = next_level_pos(&outs, path.get(depth));
    }
    result
}

/// Draws one level and folds its events into `result`.
fn render_level(
    ctx: &Context,
    d: &Draw<'_>,
    root: &str,
    depth: usize,
    pos: Pos2,
    rows: &[PopupRow],
    result: &mut PopupResult,
) -> Vec<RowOut> {
    // The parts of render level, in order
    let mut outs = Vec::new();
    let level_id = level_id(root, depth);
    let width = level_width(ctx, rows);
    let area = Area::new(Id::unique((root, depth)))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let frame = menu_frame(d);
            // The rows get the height the window allows, less the frame around them
            let rows_height = level_max_height(ctx) - frame.total_margin().sum().y;
            let opening = opening_of(ctx, root, depth);
            frame.show(ui, |ui| {
                render_level_rows(ui, d, &level_id, width, (rows_height, opening), rows, &mut outs);
            });
        });
    fold_level(result, depth, &outs, area.response.rect);
    outs
}

/// The chrome of one level (`.menu`): the elevated fill, the strong border, the medium radius and shadow, 4 px of padding.
fn menu_frame(d: &Draw<'_>) -> Frame {
    Frame::new()
        .fill(d.theme.palette().bg_elevated)
        .stroke(egui::Stroke::new(1.0, d.theme.palette().border_strong))
        .corner_radius(CornerRadius::same(RADIUS_MD as u8))
        .inner_margin(Margin::same(MENU_PAD))
        .shadow(get_frame_shadow(get_shadow_token(d.theme, Elevation::Md)))
}

/// The tallest one level of a popup gets: the window's height less the edge kept free above and below it. A menu with
/// more rows scrolls inside it instead of running past the window.
fn level_max_height(ctx: &Context) -> f32 {
    ctx.content_rect().height() - 2.0 * EDGE
}

/// The opening the level is in now (see `opening_after`): remembered across frames in the context's temporary memory.
fn opening_of(ctx: &Context, root: &str, depth: usize) -> u64 {
    // One memory slot per level of each popup
    let key = Id::unique(("popup-opening", root, depth));
    // The pass counts up by one for every frame drawn, so a level drawn on every frame has no gap
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        // The opening follows from the pass the level was last drawn on
        let (opening, drawn) = opening_after(data.get_temp(key), pass);
        // Remember this drawing for the next frame
        data.insert_temp(key, (opening, drawn));
        opening
    })
}

/// The width of one level: the minimum, or the widest label with the room its mark and chevron need. An area has the
/// rest of the screen to grow into, so without this the rows run to the window edge and the next level opens on top of
/// its parent.
fn level_width(ctx: &Context, rows: &[PopupRow]) -> f32 {
    let widest = rows
        .iter()
        .map(|row| {
            // The label as the row paints it, on one line
            ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(row.label.clone(), FontId::proportional(13.0), Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0, f32::max);
    (widest + LABEL_INSET + CHEVRON_ROOM).max(POPUP_W)
}

/// The rows of one level.
fn render_level_rows(
    ui: &mut Ui,
    d: &Draw<'_>,
    level_id: &str,
    width: f32,
    (max_height, opening): (f32, u64),
    rows: &[PopupRow],
    outs: &mut Vec<RowOut>,
) {
    // The parts of render level rows, in order
    ui.set_width(width);
    // The room is the window's, not what the area had last frame, so the level has its final size at once
    ui.set_max_height(max_height);
    ui.scope_builder(
        UiBuilder::new()
            .sense(Sense::focusable_noninteractive())
            .accessibility_role(accesskit::Role::Menu),
        |ui| {
            a11y::describe_unnamed_ui(ui, accesskit::Role::Menu, level_id);
            // A menu taller than `max_height` scrolls; a shorter menu keeps its own height. Each opening has its own
            // scroll state, so a menu that was scrolled starts at its top when it opens again.
            ScrollArea::vertical()
                .id_salt(opening)
                .max_height(max_height)
                .show(ui, |ui| {
                    // The rows sit 1 px apart
                    ui.spacing_mut().item_spacing.y = ROW_GAP;
                    // Visit each entry for render level rows
                    for row in rows {
                        outs.push(render_row(ui, d, row));
                    }
                });
        },
    );
}

/// One row; dividers draw a line.
fn render_row(ui: &mut Ui, d: &Draw<'_>, row: &PopupRow) -> RowOut {
    // A divider is not a row
    if row.separator {
        return render_divider(ui, d, row);
    }
    let sense = row_sense(row.enabled);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), sense);
    // The row under the pointer takes the accent gradient and the text colour made for it (`.mi:hover`)
    let lit = response.hovered() && row.enabled;
    render_fill(
        ui.painter(),
        rect,
        ROW_RADIUS,
        Color32::TRANSPARENT,
        row_gradient(d, lit),
    );
    render_row_marks(ui, d, row, rect, lit);
    ui.painter().text(
        rect.left_center() + Vec2::new(LABEL_INSET, 0.0),
        Align2::LEFT_CENTER,
        &row.label,
        FontId::proportional(13.0),
        row_text(d, row.enabled, lit),
    );
    response.widget_info(|| WidgetInfo::labeled(row_role(row), row.enabled, &row.label));
    a11y::annotate(ui.ctx(), &response, &aid(&["main", "menu", &row.id]));
    publish_checked(ui.ctx(), &response, row);
    RowOut {
        id: row.id.clone(),
        enabled: row.enabled,
        submenu: row.is_submenu(),
        clicked: response.clicked(),
        hovered: response.hovered(),
        rect,
    }
}

/// A check or radio row publishes whether it is on, so the accessibility tree shows the mark the user sees.
fn publish_checked(ctx: &Context, response: &egui::Response, row: &PopupRow) {
    // Plain rows have no state
    if let Some(checked) = row.checked {
        a11y::set_selected(ctx, response, checked);
    }
}

/// The check or radio mark and the submenu chevron of a row.
fn render_row_marks(ui: &mut Ui, d: &Draw<'_>, row: &PopupRow, rect: Rect, lit: bool) {
    let tint = row_text(d, row.enabled, lit);
    // A mark on the left when the row is checked
    if let Some(icon) = row_mark(row) {
        icon.image(14.0).tint(tint).paint_at(
            ui,
            Rect::from_min_size(rect.min + Vec2::new(6.0, 6.0), Vec2::splat(14.0)),
        );
    }
    // A chevron on the right when the row opens a submenu
    if row.is_submenu() {
        Icon::ChevronRight.image(14.0).tint(tint).paint_at(
            ui,
            Rect::from_min_size(rect.right_top() + Vec2::new(-20.0, 6.0), Vec2::splat(14.0)),
        );
    }
}

/// A divider line.
fn render_divider(ui: &mut Ui, d: &Draw<'_>, row: &PopupRow) -> RowOut {
    // `.menu .ms`: a 1 px line with 4 px above and below, inset 6 px from both sides
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(6.0),
        rect.center().y,
        egui::Stroke::new(1.0, d.theme.palette().separator),
    );
    RowOut {
        id: row.id.clone(),
        enabled: false,
        submenu: false,
        clicked: false,
        hovered: false,
        rect,
    }
}

/// Closes the popups when the pointer is pressed outside all of them.
fn close_on_outside_press(ctx: &Context, state: &mut MainState, keep: &[Rect]) {
    let pressed = ctx.input(|i| i.pointer.any_pressed());
    let pos = ctx.input(|i| i.pointer.interact_pos());
    // Only a press with a known position outside every popup counts
    if let (true, Some(pos)) = (pressed, pos) {
        close_if_outside(state, keep, pos);
    }
}

/// Closes the popups when `pos` is in none of `keep`.
fn close_if_outside(state: &mut MainState, keep: &[Rect], pos: Pos2) {
    // Inside any kept rect the press belongs to the popup or its owner
    if keep.iter().any(|r| r.contains(pos)) {
        return;
    }
    state.close_popups();
}

/// Where the popup of navigation entry `nav` opens: right of its button.
fn anchor_of(rects: &[(String, Rect)], nav: &str) -> Pos2 {
    rects
        .iter()
        .find(|(id, _)| id == nav)
        .map_or(Pos2::ZERO, |(_, r)| r.right_top())
}

/// Where the next level opens: right of the row that opened it.
fn next_level_pos(outs: &[RowOut], opener: Option<&String>) -> Pos2 {
    opener
        .and_then(|id| outs.iter().find(|o| &o.id == id))
        .map_or(Pos2::ZERO, |o| o.rect.right_top())
}

/// Folds the rows of one level into the popup result.
fn fold_level(result: &mut PopupResult, depth: usize, outs: &[RowOut], area: Rect) {
    result.rects.push(area);
    // Each row may hover, open or pick
    for row in outs {
        // A hover moves the open path; a click on a submenu row opens it
        if row.hovered || row.clicked {
            result.hover = Some(RowHover {
                depth,
                id: row.id.clone(),
                submenu: row.submenu && row.enabled,
            });
            result.clicked = row.clicked;
        }
        // A click on an enabled plain row picks it
        if row.clicked && row.enabled && !row.submenu {
            result.picked = Some(row.id.clone());
        }
    }
}

/// Applies the hover of the popup `root` to the state. A row the pointer only crosses on its way into the open deeper
/// level changes nothing: otherwise a slanted way to an entry would swap the list under the pointer.
fn apply_hover(ctx: &Context, state: &mut MainState, root: &str, result: &PopupResult) {
    // No hover, no change
    let Some(hover) = &result.hover else {
        return;
    };
    let deeper = Id::unique((root, hover.depth + 1));
    let is_crossing =
        !result.clicked && state.is_level_open(hover.depth + 1) && is_heading_for_area(ctx, deeper);
    // A click, or a pointer that is not on its way to the deeper level
    if !is_crossing {
        follow_row_hover(ctx, state, hover);
    }
}

/// The open path follows `hover`. The levels of this frame are drawn already, and a pointer that stands still brings no
/// next frame, so a new path asks for one.
fn follow_row_hover(ctx: &Context, state: &mut MainState, hover: &RowHover) {
    // The same row again changes nothing
    if state.hover_row(hover) {
        sx_ui_kit::repaint::for_change(ctx);
    }
}

/// The pointer is over the navigation entry `nav`: the open popup follows it, unless the pointer only crosses the entry
/// on its way into that popup.
pub(super) fn follow_nav_hover(ctx: &Context, state: &mut MainState, nav: &str, has_popup: bool) {
    let area = state.nav.as_ref().map(|popup| nav_area(&popup.nav));
    // Without an open popup there is nothing to head for
    if !area.is_some_and(|area| is_heading_for_area(ctx, area)) {
        state.hover_nav(nav, has_popup);
    }
}

/// The area the popup of navigation entry `nav` is drawn in.
fn nav_area(nav: &str) -> Id {
    // The tools entry is a grid flyout, every other entry a list
    if nav == "tools" {
        Id::unique(FLYOUT_AREA)
    } else {
        Id::unique((NAV_ROOT, 0usize))
    }
}

/// Whether the pointer is moving towards the area `area`, the rule of egui's own menus. While it is, the next frame is
/// asked for: a pointer that stops sends no event, and from then on the row under it counts.
fn is_heading_for_area(ctx: &Context, area: Id) -> bool {
    let rect = ctx.memory(|memory| memory.area_rect(area));
    // The levels open beside each other, so a move straight up or down leads into none of them; egui's check says it does,
    // because it leaves out the sides of the area for such a move
    let heading = rect.is_some_and(|rect| {
        ctx.input(|i| i.pointer.direction().x != 0.0 && i.pointer.is_moving_towards_rect(&rect))
    });
    // Only for the moment the pointer is on its way
    if heading {
        sx_ui_kit::repaint::animate(ctx, sx_ui_kit::repaint::MOTION_PERIOD);
    }
    heading
}

/// A picked navigation item: its action runs and the popups close.
pub(super) fn pick_menu(state: &mut MainState, out: &mut Vec<Action>, action: Option<Action>) {
    state.close_popups();
    out.extend(action);
}

/// A picked task menu entry: the action runs on the menu's tasks and the menu closes.
fn pick_task(state: &mut MainState, out: &mut Vec<Action>, id: &str, ids: &[String]) {
    state.close_popups();
    out.push(task_action(id, ids));
}

/// The submenu with `id` anywhere in the tree.
fn find_submenu<'a>(nodes: &'a [MenuNode], id: &str) -> Option<&'a Submenu> {
    // Visit each entry for find submenu
    for node in nodes {
        // Submenus match by id or hold the match deeper
        if let MenuNode::Submenu(sub) = node {
            if sub.id == id {
                return Some(sub);
            }
            // Choose by the condition for find submenu
            if let Some(found) = find_submenu(&sub.items, id) {
                // Nothing to do for find submenu
                return Some(found);
            }
        }
    }
    None
}

/// The accessibility id of one popup level.
fn level_id(root: &str, depth: usize) -> String {
    // The first level keeps the root id; deeper ones are numbered
    if depth == 0 {
        return root.to_owned();
    }
    format!("{root}-sub-{depth}")
}

/// Disabled rows only hover.
fn row_sense(enabled: bool) -> Sense {
    // Choose by the condition for row sense
    if enabled { Sense::click() } else { Sense::hover() }
}

/// The gradient behind a row: the accent from start to end while the row is lit (`.mi:hover`), none otherwise.
fn row_gradient(d: &Draw<'_>, lit: bool) -> Option<(Color32, Color32)> {
    lit.then_some((d.theme.accent.start, d.theme.accent.end))
}

/// The text colour of a row: the accent foreground while the row is lit, else the text colour, dimmed when disabled.
fn row_text(d: &Draw<'_>, enabled: bool, lit: bool) -> Color32 {
    // Choose by the condition for row text
    match (enabled, lit) {
        (true, true) => d.theme.accent.foreground,
        (true, false) => d.theme.palette().text,
        (false, _) => d.theme.palette().text_disabled,
    }
}

/// The accessibility role of a row.
fn row_role(row: &PopupRow) -> accesskit::Role {
    // Check and radio rows have their own roles
    match (row.checked, row.radio) {
        (Some(_), true) => accesskit::Role::MenuItemRadio,
        (Some(_), false) => accesskit::Role::MenuItemCheckBox,
        (None, _) => accesskit::Role::MenuItem,
    }
}

/// The mark of a checked row.
fn row_mark(row: &PopupRow) -> Option<Icon> {
    // Only a row that is on shows a mark
    match (row.checked, row.radio) {
        (Some(true), true) => Some(Icon::Dot),
        (Some(true), false) => Some(Icon::Check),
        (Some(false) | None, _) => None,
    }
}
