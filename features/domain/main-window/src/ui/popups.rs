//! The popups of the main window: navigation submenus, the tools flyout and the context menus (S-SHELL-02/03).
//!
//! Original: `MenuView`, `BuildGridMenu`. Ported from: `$TS packages/ui-dom/src/main-window/{menu-view,flyout}.tsx`.
//! One `render_*` call per branch; which row is open and what a pick means is decided in `popup`, `state`, `events`.

use super::events::{Action, menu_action_of, task_action};
use super::popup::{PopupRow, RowHover, rows_at, rows_of_menu};
use super::render::{Draw, aid, task_menu_rows};
use super::state::{ContextMenu, MainState, NavPopup};
use egui::{
    Align2, Area, Color32, Context, FontId, Frame, Id, Order, Pos2, Rect, Sense, Ui, UiBuilder, Vec2,
    WidgetInfo, accesskit,
};
use sx_menu_model::{MenuNode, Submenu};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::tile;

/// Width of a popup level.
const POPUP_W: f32 = 240.0;
/// Height of one popup row.
const ROW_H: f32 = 26.0;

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
    let result = render_levels(ctx, d, "s-main-nav-popup", anchor, &rows, &popup.path);
    // A pick runs the item's action and closes everything
    if let Some(id) = &result.picked {
        pick_menu(state, out, menu_action_of(&d.data.menu, id));
    }
    apply_hover(state, result.hover.as_ref());
    result.rects
}

/// The tools flyout: categories with a grid of tool buttons.
fn render_tools_flyout(
    ctx: &Context,
    d: &Draw<'_>,
    state: &mut MainState,
    tools: &Submenu,
    anchor: Pos2,
    out: &mut Vec<Action>,
) -> Vec<Rect> {
    let mut picked: Option<String> = None;
    let response = Area::new(Id::unique("main-tools-flyout"))
        .order(Order::Foreground)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                a11y::describe_unnamed_ui(ui, accesskit::Role::Menu, "s-shell-03");
                // Visit each entry for render tools flyout
                for category in &tools.items {
                    render_tool_category(ui, d, category, &mut picked);
                }
            });
        });
    // A picked tool runs and closes the flyout
    if let Some(id) = &picked {
        pick_menu(state, out, menu_action_of(&d.data.menu, id));
    }
    vec![response.response.rect]
}

/// One category header and its tool buttons.
fn render_tool_category(ui: &mut Ui, d: &Draw<'_>, category: &MenuNode, picked: &mut Option<String>) {
    // Only categories (submenus) hold tools
    let MenuNode::Submenu(sub) = category else {
        return;
    };
    let title = d.i18n.tr(&sub.label);
    let header = ui.strong(&title);
    a11y::annotate(ui.ctx(), &header, &aid(&["main", "tool", "category", &sub.id]));
    ui.horizontal_wrapped(|ui| {
        // Visit each entry for render tool category
        for tool in &sub.items {
            render_tool_button(ui, d, tool, picked);
        }
    });
}

/// One tool button.
fn render_tool_button(ui: &mut Ui, d: &Draw<'_>, tool: &MenuNode, picked: &mut Option<String>) {
    // Hidden tools and non-items draw nothing
    let MenuNode::Item(item) = tool else {
        return;
    };
    // Choose by the condition for render tool button
    if item.hidden {
        // Nothing to do for render tool button
        return;
    }
    // Choose by the condition for render tool button
    let label = if item.literal {
        item.label.clone()
    } else {
        d.i18n.tr(&item.label)
    };
    let response = tile(
        ui,
        d.theme,
        &aid(&["main", "tool", &item.id]),
        Icon::Wrench,
        &label,
        false,
        !item.disabled,
    );
    // A click picks the tool
    if response.clicked() {
        *picked = Some(item.id.clone());
    }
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
        "s-main-task-menu",
        Pos2::new(menu.pos.0, menu.pos.1),
        &rows,
        &menu.path,
    );
    // A pick runs the action on the menu's tasks and closes the menu
    if let Some(id) = &result.picked {
        pick_task(state, out, id, &menu.ids);
    }
    apply_hover(state, result.hover.as_ref());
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
    let area = Area::new(Id::unique((root, depth)))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                render_level_rows(ui, d, &level_id, rows, &mut outs);
            });
        });
    fold_level(result, depth, &outs, area.response.rect);
    outs
}

/// The rows of one level.
fn render_level_rows(ui: &mut Ui, d: &Draw<'_>, level_id: &str, rows: &[PopupRow], outs: &mut Vec<RowOut>) {
    // The parts of render level rows, in order
    ui.set_min_width(POPUP_W);
    ui.scope_builder(
        UiBuilder::new()
            .sense(Sense::focusable_noninteractive())
            .accessibility_role(accesskit::Role::Menu),
        |ui| {
            a11y::describe_unnamed_ui(ui, accesskit::Role::Menu, level_id);
            // Visit each entry for render level rows
            for row in rows {
                outs.push(render_row(ui, d, row));
            }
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
    ui.painter()
        .rect_filled(rect, 4.0, row_fill(d, response.hovered(), row.enabled));
    render_row_marks(ui, d, row, rect);
    ui.painter().text(
        rect.left_center() + Vec2::new(26.0, 0.0),
        Align2::LEFT_CENTER,
        &row.label,
        FontId::proportional(13.0),
        row_text(d, row.enabled),
    );
    response.widget_info(|| WidgetInfo::labeled(row_role(row), row.enabled, &row.label));
    a11y::annotate(ui.ctx(), &response, &aid(&["main", "menu", &row.id]));
    RowOut {
        id: row.id.clone(),
        enabled: row.enabled,
        submenu: row.is_submenu(),
        clicked: response.clicked(),
        hovered: response.hovered(),
        rect,
    }
}

/// The check or radio mark and the submenu chevron of a row.
fn render_row_marks(ui: &mut Ui, d: &Draw<'_>, row: &PopupRow, rect: Rect) {
    let tint = row_text(d, row.enabled);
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
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 7.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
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
        }
        // A click on an enabled plain row picks it
        if row.clicked && row.enabled && !row.submenu {
            result.picked = Some(row.id.clone());
        }
    }
}

/// Applies a hover to the state.
fn apply_hover(state: &mut MainState, hover: Option<&RowHover>) {
    // No hover, no change
    if let Some(hover) = hover {
        state.hover_row(hover);
    }
}

/// A picked navigation item: its action runs and the popups close.
fn pick_menu(state: &mut MainState, out: &mut Vec<Action>, action: Option<Action>) {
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

/// The fill of a row.
fn row_fill(d: &Draw<'_>, hovered: bool, enabled: bool) -> Color32 {
    // Only enabled rows light up
    if hovered && enabled {
        d.theme.palette().control_hover
    } else {
        Color32::TRANSPARENT
    }
}

/// The text colour of a row.
fn row_text(d: &Draw<'_>, enabled: bool) -> Color32 {
    // Choose by the condition for row text
    if enabled {
        d.theme.palette().text
    } else {
        d.theme.palette().text_disabled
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
