//! The content area: thumbnail grid on the virtual list, empty state, drop and combine overlays (S-SHELL-01).
//!
//! Original: `MainWindow` thumbnail list. Ported from: `$TS packages/ui-dom/src/main-window/{thumbnail-grid,empty-state}.tsx`.
//! One `render_*` call per branch; the decisions are in `visible`, `state` and the helpers at the bottom.

use super::events::{Action, task_action};
use super::model::TaskView;
use super::render::{Draw, aid, click_action, click_modifiers};
use super::state::MainState;
use super::visible::{DropOutcome, columns_for, drop_outcome, near_range, tiles_of_rows};
use crate::selection::ClickModifiers;
use crate::tiles::{
    HotkeyTip, TileKind, can_combine_tiles, configured_tips, hotkey_tips_of, is_tile_failed, tile_kind,
    tile_tooltip,
};
use egui::{
    Align, Align2, CentralPanel, Context, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText, Sense, Ui,
    UiBuilder, Vec2, WidgetInfo, accesskit,
};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{RADIUS_MD, SPACE_4, SPACE_8, SPACE_12};
use sx_ui_kit::widgets::{empty_block, heading_block, kbd, progress_bar, skeleton_at, virtual_list};

/// Gap between tiles (`.sx-grid { gap: 12px }`).
const GAP: f32 = 12.0;
/// Height of the title bar of a tile (`.cap`: an 18 px line with 7 px above and below).
const CAP_H: f32 = 32.0;
/// Space left of the title text (`.cap { padding: 7px 10px }`).
const CAP_PAD_X: f32 = 10.0;
/// The border of a tile card.
const TILE_BORDER: f32 = 1.0;
/// Space between the content panel's margin and the first tile: left 24 and top 16 in the old picture, less the panel's 8.
const GRID_INSET: Vec2 = Vec2::new(16.0, 8.0);
/// Space from the picture area's corner to a badge (`.badge-tl { top: 6px; left: 6px }`).
const BADGE_INSET: f32 = 6.0;
/// Height of the progress bar along the foot of the picture (`.thumb .progress { height: 4px }`).
const PROGRESS_H: f32 = 4.0;
/// Space above the empty state's heading: `.sx-empty { padding: 28px 32px }` less the 8 px the content panel adds.
const EMPTY_TOP: f32 = 20.0;
/// Space left and right of the empty state.
const EMPTY_SIDE: i8 = 32;
/// Height of one hotkey tip row (`.hotkey-row`: a 20 px key cap with 7 px above and below).
const TIP_ROW_H: f32 = 34.0;
/// Space between two hotkey tip rows (`.v.g2`), so the rows are 36 px apart.
const TIP_ROW_GAP: f32 = 2.0;
/// Space between the heading and the first hotkey tip row (`.sx-empty { gap: 14px }`).
const EMPTY_GAP: f32 = 14.0;

/// The content panel: empty state or grid, then the overlays.
pub fn render_content(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    order: &[String],
    out: &mut Vec<Action>,
) {
    // The parts of render content, in order
    // The stage is the app background (`.stage`), darker than the rail
    let stage = Frame::central_panel(ui.style()).fill(d.theme.palette().bg_app);
    CentralPanel::default().frame(stage).show(ui, |ui| {
        render_background(ui, d, state);
        render_body(ui, d, state, order, out);
    });
    render_combine_overlay(ui.ctx(), d, state, out);
    render_drop_overlay(ui.ctx(), d, out);
    end_drag_on_move(ui.ctx(), state);
}

/// The empty area: a right click opens the "clear" menu.
fn render_background(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.interact(rect, Id::unique("main-background"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Group, true, d.i18n.tr("main.background")));
    a11y::annotate(ui.ctx(), &response, "s-main-background");
    // A right click on the empty area asks for the menu of no tasks
    if response.secondary_clicked() {
        state.context_background(pointer_pos(ui.ctx()));
    }
}

/// Empty state or grid.
fn render_body(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState, order: &[String], out: &mut Vec<Action>) {
    // No tasks: the hotkey tips; otherwise the grid
    if d.data.tasks.is_empty() {
        render_empty_state(ui, d);
    } else {
        render_grid(ui, d, state, order, out);
    }
}

/// The empty state: the "ShareX hotkeys" heading and the configured hotkeys, left aligned.
fn render_empty_state(ui: &mut Ui, d: &Draw<'_>) {
    let title = d.i18n.tr("main.empty.title");
    let description = d.i18n.tr("main.empty.description");
    let tips = hotkey_tips_of(&d.data.workflows, &d.data.statuses, &|job| {
        d.i18n.tr(&format!("job.{job}"))
    });
    ui.add_space(EMPTY_TOP);
    Frame::new()
        .inner_margin(Margin::symmetric(EMPTY_SIDE, 0))
        .show(ui, |ui| {
            // No row gap of egui's own: the heading and the rows are `.sx-empty { gap: 14px }` apart
            ui.spacing_mut().item_spacing.y = 0.0;
            heading_block(ui, d.theme, "s-main-empty", Icon::Keyboard, &title, &description);
            ui.add_space(EMPTY_GAP);
            // The tip rows are 34 px high with a 2 px gap between them
            ui.spacing_mut().item_spacing.y = TIP_ROW_GAP;
            // Only configured hotkeys are listed
            for (n, tip) in configured_tips(&tips).into_iter().enumerate() {
                render_hotkey_tip(ui, d, n, tip);
            }
        });
}

/// One hotkey tip: status icon, keys and what the hotkey does.
fn render_hotkey_tip(ui: &mut Ui, d: &Draw<'_>, n: usize, tip: &HotkeyTip) {
    // The parts of render hotkey tip, in order
    let keys = tip_keys(tip);
    let label = format!("{} {}", keys.join("+"), tip.description);
    let size = Vec2::new(ui.available_width(), TIP_ROW_H);
    let row = ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        a11y::describe_ui(
            ui,
            accesskit::Role::Group,
            &label,
            &aid(&["main", "hotkey", "tip", &n.to_string()]),
        );
        set_ui_value(ui, &tip.status);
        ui.spacing_mut().item_spacing.x = SPACE_4;
        ui.add_space(SPACE_12);
        ui.add(tip_icon(&tip.status).image(16.0).tint(tip_tint(d, &tip.status)));
        ui.add_space(SPACE_8);
        // Visit each entry for render hotkey tip
        for key in &keys {
            kbd(ui, d.theme, key);
        }
        ui.add_space(SPACE_8);
        ui.label(
            RichText::new(&tip.description)
                .size(13.0)
                .color(d.theme.palette().text_secondary),
        );
        ui.unique_id()
    });
    // The row's rectangle is known only now, so the node gets it here
    a11y::set_bounds(ui.ctx(), row.inner, row.response.rect);
}

/// The grid of tiles on the virtual list: only the visible rows draw.
fn render_grid(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState, order: &[String], out: &mut Vec<Action>) {
    let (tile_w, tile_h) = tile_size(d);
    let total = d.data.tasks.len();
    // Pictures the workers finished since the last frame become textures
    state.pictures.poll(ui.ctx());
    let columns = columns_for(ui.available_width() - GRID_INSET.x, tile_w, GAP);
    let rows = total.div_ceil(columns);
    let row_h = tile_h + GAP;
    state.rects.clear();
    let label = d.i18n.tr("main.grid");
    // The tiles start 24 px from the rail and 16 px from the title bar
    let visible = Frame::new()
        .inner_margin(Margin {
            left: GRID_INSET.x as i8,
            top: GRID_INSET.y as i8,
            ..Margin::ZERO
        })
        .show(ui, |ui| {
            virtual_list(ui, d.theme, "s-main-grid", &label, rows, row_h, |ui, row| {
                render_grid_row(ui, d, state, order, out, row, columns);
            })
        })
        .inner;
    // Remember what drew and which pictures may load
    state.drawn = tiles_of_rows(&visible, columns, total);
    let near = near_range(&visible, columns, total, row_h, ui.ctx().content_rect().height());
    // Tiles that just came near ask for their picture on the next frame
    request_repaint_on_change(ui.ctx(), &state.near, &near);
    state.near = near;
    state.pictures.trim();
}

/// One row of tiles.
fn render_grid_row(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    order: &[String],
    out: &mut Vec<Action>,
    row: usize,
    columns: usize,
) {
    ui.horizontal(|ui| {
        // The tiles of a row are one gap apart
        ui.spacing_mut().item_spacing.x = GAP;
        // Visit each entry for render grid row
        for index in row_indices(row, columns, d.data.tasks.len()) {
            render_tile(ui, d, state, order, out, index);
        }
    });
}

/// One tile: frame, picture, title and badges, then its events.
fn render_tile(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    order: &[String],
    out: &mut Vec<Action>,
    index: usize,
) {
    // Stop early when there is nothing to render tile
    // The parts of render tile, in order
    // The parts of render tile, in order
    let Some(view) = d.data.tasks.get(index) else {
        // Nothing to do for render tile
        return;
    };
    let id = view.tile.id.as_str();
    let selected = state.selection.selected.iter().any(|s| s == id);
    let (tile_w, tile_h) = tile_size(d);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(tile_w, tile_h), Sense::click_and_drag());
    state.rects.insert(id.to_owned(), rect);
    render_tile_frame(ui, d, rect, selected, response.hovered());
    render_tile_parts(ui, d, state, view, rect, index);
    response
        .widget_info(|| WidgetInfo::selected(accesskit::Role::Button, true, selected, &view.tile.file_name));
    a11y::annotate(ui.ctx(), &response, &aid(&["main", "tile", id]));
    a11y::set_selected(ui.ctx(), &response, selected);
    // The kind of the tile (`image`, `video`, `text`, `file`) is its accessible value
    a11y::set_value(ui.ctx(), &response, kind_name(tile_kind(&view.tile)));
    let mods = click_modifiers(ui.ctx());
    let response = response.on_hover_text(tile_tooltip(&view.tile, &view.status_text, view.url.as_deref()));
    handle_tile(&response, mods, d, state, order, out, id);
}

/// Frame and fill of a tile.
fn render_tile_frame(ui: &mut Ui, d: &Draw<'_>, rect: Rect, selected: bool, hovered: bool) {
    let fill = tile_fill(d, selected, hovered);
    let stroke = egui::Stroke::new(if_selected_width(selected), tile_stroke(d, selected));
    ui.painter()
        .rect(rect, RADIUS_MD, fill, stroke, egui::StrokeKind::Inside);
}

/// Title bar, picture area and badges.
fn render_tile_parts(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    view: &TaskView,
    rect: Rect,
    index: usize,
) {
    let kind = tile_kind(&view.tile);
    let (cap, picture) = get_tile_areas(d, rect);
    render_tile_picture(ui, d, state, view, picture, index, kind);
    // The title shows unless ShowThumbnailTitle is off
    if d.data.show_title {
        render_tile_title(ui, d, view, cap);
    }
    render_tile_badges(ui, d, view, picture, kind);
}

/// The title bar and the picture area inside a tile's border: the bar on top, or at the foot when the setting says Bottom.
fn get_tile_areas(d: &Draw<'_>, rect: Rect) -> (Rect, Rect) {
    let inner = rect.shrink(TILE_BORDER);
    let cap_h = get_cap_h(d);
    // Top title: the bar over the picture
    if !d.data.title_at_bottom {
        let (cap, picture) = inner.split_top_bottom_at_y(inner.top() + cap_h);
        return (cap, picture);
    }
    // Bottom title: the picture over the bar
    let (picture, cap) = inner.split_top_bottom_at_y(inner.bottom() - cap_h);
    (cap, picture)
}

/// The corners of the picture area that follow the card's rounded corners: the side away from the title bar, or all four without one.
fn get_picture_corners(d: &Draw<'_>) -> egui::CornerRadius {
    let r = (RADIUS_MD - TILE_BORDER) as u8;
    // No title bar: the picture area holds the whole card
    if !d.data.show_title {
        return egui::CornerRadius::same(r);
    }
    // A bottom title leaves the top corners to the picture
    if d.data.title_at_bottom {
        egui::CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        }
    } else {
        egui::CornerRadius {
            nw: 0,
            ne: 0,
            sw: r,
            se: r,
        }
    }
}

/// The height of the title bar: none when titles are off.
fn get_cap_h(d: &Draw<'_>) -> f32 {
    // ShowThumbnailTitle off leaves the whole card to the picture
    if d.data.show_title { CAP_H } else { 0.0 }
}

/// The picture area: the real picture once it loaded, else the kind's glyph, on the inset colour.
fn render_tile_picture(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    view: &TaskView,
    area: Rect,
    index: usize,
    kind: TileKind,
) {
    ui.painter()
        .rect_filled(area, get_picture_corners(d), d.theme.palette().bg_inset);
    let texture = tile_texture(ui.ctx(), d, state, view, index, kind);
    let loading = view
        .tile
        .file_path
        .as_deref()
        .is_some_and(|path| state.pictures.is_loading(path));
    // One call per branch
    match (texture, loading) {
        (Some((id, size)), _) => render_loaded_picture(ui, view, area, id, size),
        (None, true) => skeleton_at(ui, d.theme, area, get_picture_corners(d)),
        (None, false) => render_glyph(ui, d, area, kind),
    }
}

/// The glyph of a tile kind, centred in the picture area.
fn render_glyph(ui: &mut Ui, d: &Draw<'_>, area: Rect, kind: TileKind) {
    let glyph = Rect::from_center_size(area.center(), Vec2::splat(40.0));
    kind_icon(kind)
        .image(40.0)
        .tint(d.theme.palette().text_tertiary)
        .paint_at(ui, glyph);
}

/// The loaded picture, fitted inside the picture area, and its accessibility node.
fn render_loaded_picture(ui: &mut Ui, view: &TaskView, area: Rect, id: egui::TextureId, size: Vec2) {
    let shown = fitted(area, size);
    ui.painter().image(
        id,
        shown,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        egui::Color32::WHITE,
    );
    node_of(
        ui,
        shown,
        &aid(&["main", "tile", "image", &view.tile.id]),
        accesskit::Role::Image,
        &view.tile.file_name,
    );
}

/// The texture of a tile's picture: only a picture file loads, and only once the tile is near the screen.
fn tile_texture(
    ctx: &Context,
    d: &Draw<'_>,
    state: &mut MainState,
    view: &TaskView,
    index: usize,
    kind: TileKind,
) -> Option<(egui::TextureId, Vec2)> {
    // Videos, text and other files keep their glyph
    if kind != TileKind::Image {
        return None;
    }
    let path = view.tile.file_path.as_deref()?;
    let near = state.near.contains(&index);
    let (w, h) = d.data.thumbnail_size;
    state.pictures.texture(ctx, path, (w as usize, h as usize), near)
}

/// `size` fitted inside `area` keeping its ratio and centred (the picture is never stretched).
fn fitted(area: Rect, size: Vec2) -> Rect {
    // A picture without a size fills nothing
    if size.x <= 0.0 || size.y <= 0.0 {
        return Rect::from_center_size(area.center(), Vec2::ZERO);
    }
    let factor = (area.width() / size.x).min(area.height() / size.y);
    Rect::from_center_size(area.center(), size * factor)
}

/// Asks for another frame when the tiles near the screen changed.
fn request_repaint_on_change(ctx: &Context, before: &std::ops::Range<usize>, after: &std::ops::Range<usize>) {
    // A new range means pictures may start loading
    if before != after {
        sx_ui_kit::repaint::for_change(ctx);
    }
}

/// The accessible value of a tile: its kind.
fn kind_name(kind: TileKind) -> &'static str {
    // One name per kind
    match kind {
        TileKind::Image => "image",
        TileKind::Video => "video",
        TileKind::Text => "text",
        TileKind::File => "file",
    }
}

/// The title text in its bar (when titles show).
fn render_tile_title(ui: &mut Ui, d: &Draw<'_>, view: &TaskView, cap: Rect) {
    ui.painter().text(
        cap.left_center() + Vec2::new(CAP_PAD_X, 0.0),
        Align2::LEFT_CENTER,
        &view.tile.file_name,
        FontId::proportional(12.0),
        d.theme.palette().text,
    );
    node_of(
        ui,
        cap,
        &aid(&["main", "tile", "title", &view.tile.id]),
        accesskit::Role::Label,
        &view.tile.file_name,
    );
}

/// Progress, failed and play badges.
fn render_tile_badges(ui: &mut Ui, d: &Draw<'_>, view: &TaskView, picture: Rect, kind: TileKind) {
    // Progress while the task works
    if let Some(percent) = view.progress {
        render_tile_progress(ui, d, view, picture, percent);
    }
    // A failed task shows the warning badge
    if is_tile_failed(&view.tile) {
        render_badge(ui, d, view, picture, Icon::TriangleAlert, "failed");
    }
    // Videos show the play badge
    if kind == TileKind::Video {
        render_badge(ui, d, view, picture, Icon::Play, "play");
    }
}

/// The progress bar along the bottom of the picture.
fn render_tile_progress(ui: &mut Ui, d: &Draw<'_>, view: &TaskView, picture: Rect, percent: u8) {
    // The bar is as wide as the picture area, flush with its foot
    let bar = Rect::from_min_size(
        Pos2::new(picture.min.x, picture.max.y - PROGRESS_H),
        Vec2::new(picture.width(), PROGRESS_H),
    );
    let id = aid(&["main", "tile", "progress", &view.tile.id]);
    ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
        progress_bar(ui, d.theme, &id, Some(f32::from(percent) / 100.0), bar.width());
    });
}

/// A small icon badge in the top right corner of a tile's picture area.
fn render_badge(ui: &mut Ui, d: &Draw<'_>, view: &TaskView, picture: Rect, icon: Icon, name: &str) {
    let area = Rect::from_min_size(
        picture.right_top() + Vec2::new(-BADGE_INSET - 18.0, BADGE_INSET),
        Vec2::splat(18.0),
    );
    let tint = d.theme.palette().warning;
    icon.image(18.0).tint(tint).paint_at(ui, area);
    node_of(
        ui,
        area,
        &aid(&["main", "tile", name, &view.tile.id]),
        accesskit::Role::Image,
        name,
    );
}

/// A named accessibility node over `rect`.
fn node_of(ui: &mut Ui, rect: Rect, id: &str, role: accesskit::Role, label: &str) {
    let response = ui.interact(rect, Id::unique(id), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(role, true, label));
    a11y::annotate(ui.ctx(), &response, id);
}

/// The combine overlay on the tile under a drag.
fn render_combine_overlay(ctx: &Context, d: &Draw<'_>, state: &mut MainState, out: &mut Vec<Action>) {
    // Stop early when there is nothing to render combine overlay
    // The parts of render combine overlay, in order
    // The parts of render combine overlay, in order
    let Some((source, target, rect)) = combine_target(d, state) else {
        // Nothing to do for render combine overlay
        return;
    };
    let title = d.i18n.tr("main.combine.title");
    let horizontal = d.i18n.tr("main.combine.horizontal");
    let vertical = d.i18n.tr("main.combine.vertical");
    let released = ctx.input(|i| i.pointer.any_released());
    let mut dropped: Option<&str> = None;
    egui::Area::new(Id::unique("main-combine"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(rect.size());
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                a11y::describe_ui(
                    ui,
                    accesskit::Role::Group,
                    &title,
                    &aid(&["main", "combine", &target]),
                );
                ui.label(&title);
                let h = combine_zone(ui, d, "horizontal", Icon::Columns2, &horizontal, released);
                let v = combine_zone(ui, d, "vertical", Icon::Rows2, &vertical, released);
                dropped = zone_choice(h, v);
            });
        });
    finish_combine(state, out, dropped, &source, &target);
}

/// One drop zone of the combine overlay; true when the drag was released on it (or it was clicked).
fn combine_zone(ui: &mut Ui, d: &Draw<'_>, name: &str, icon: Icon, label: &str, released: bool) -> bool {
    // The parts of combine zone, in order
    let (rect, response) = ui.allocate_exact_size(Vec2::new(140.0, 32.0), Sense::click());
    let fill = if_hover_fill(d, response.contains_pointer());
    ui.painter().rect_filled(rect, 4.0, fill);
    icon.image(16.0).tint(d.theme.palette().text).paint_at(
        ui,
        Rect::from_min_size(rect.min + Vec2::new(8.0, 8.0), Vec2::splat(16.0)),
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(32.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        d.theme.palette().text,
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, true, label));
    a11y::annotate(ui.ctx(), &response, &aid(&["main", "combine", "zone", name]));
    is_zone_drop(response.clicked(), response.contains_pointer(), released)
}

/// The drop overlay: files dropped are queued, files hovering show the card.
fn render_drop_overlay(ctx: &Context, d: &Draw<'_>, out: &mut Vec<Action>) {
    out.extend(dropped_files(ctx));
    // The card shows only while files hover over the window
    if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
        render_drop_card(ctx, d);
    }
}

/// The "release to upload" card.
fn render_drop_card(ctx: &Context, d: &Draw<'_>) {
    // The parts of render drop card, in order
    let title = d.i18n.tr("main.drop.title");
    let description = d.i18n.tr("main.drop.description");
    egui::Area::new(Id::unique("main-drop"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                empty_block(
                    ui,
                    d.theme,
                    "s-main-drop-overlay",
                    Icon::Upload,
                    &title,
                    &description,
                );
            });
        });
}

/// A pointer move with no button down ends a tile drag (the button was released outside the window).
fn end_drag_on_move(ctx: &Context, state: &mut MainState) {
    let moved_free = ctx.input(|i| {
        let moved = i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_)));
        // A frame that also carries a button event is a click or drop, not a stray move
        let button = i
            .events
            .iter()
            .any(|e| matches!(e, egui::Event::PointerButton { .. }));
        moved && !button && !i.pointer.any_down()
    });
    // Only an active drag has something to end
    if moved_free {
        state.end_drag();
    }
}

/// Events of one tile.
fn handle_tile(
    response: &egui::Response,
    mods: ClickModifiers,
    d: &Draw<'_>,
    state: &mut MainState,
    order: &[String],
    out: &mut Vec<Action>,
    id: &str,
) {
    // A click selects, and runs the click action when no modifier extends the selection
    if response.clicked() {
        state.click_tile(id, order, mods);
        out.extend(plain_click_action(d, id, mods, false));
    }
    // A double click runs the double-click action
    if response.double_clicked() {
        out.extend(plain_click_action(d, id, mods, true));
    }
    // A right click opens the task menu of the selection
    if response.secondary_clicked() {
        state.context_tile(id, pos_of(response));
    }
    // A drag starts a combine drag
    if response.drag_started() {
        state.drag = Some(id.to_owned());
    }
    // While dragging, the tile under the pointer is the combine target
    if state.drag.is_some() && response.contains_pointer() {
        state.combine_over = Some(id.to_owned());
    }
}

/// The click action of a click without Ctrl or Shift.
fn plain_click_action(d: &Draw<'_>, id: &str, mods: ClickModifiers, double: bool) -> Option<Action> {
    // Ctrl or Shift clicks only select
    if mods.ctrl || mods.shift {
        return None;
    }
    click_action(d, id, double)
}

/// The dragged tile, the combine target and the target's rect, when a drop is possible.
fn combine_target(d: &Draw<'_>, state: &MainState) -> Option<(String, String, Rect)> {
    let source = state.drag.clone()?;
    let target = state.combine_over.clone()?;
    let source_task = d.data.tasks.iter().find(|t| t.tile.id == source)?;
    let target_task = d.data.tasks.iter().find(|t| t.tile.id == target)?;
    // Only image pairs combine
    if drop_outcome(
        &source,
        &target,
        can_combine_tiles(Some(&source_task.tile), &target_task.tile),
    ) != DropOutcome::Combine
    {
        // Not a combinable pair
        return None;
    }
    let rect = *state.rects.get(&target)?;
    Some((source, target, rect))
}

/// Runs the combine the user chose and ends the drag.
fn finish_combine(
    state: &mut MainState,
    out: &mut Vec<Action>,
    choice: Option<&str>,
    source: &str,
    target: &str,
) {
    // No zone chosen: the drag goes on
    let Some(direction) = choice else {
        return;
    };
    out.push(task_action(
        &format!("combine-{direction}"),
        &[source.to_owned(), target.to_owned()],
    ));
    state.end_drag();
}

/// The zone chosen: horizontal wins when both report (they never do).
fn zone_choice(horizontal: bool, vertical: bool) -> Option<&'static str> {
    // One of the two zones
    match (horizontal, vertical) {
        (true, _) => Some("horizontal"),
        (_, true) => Some("vertical"),
        (false, false) => None,
    }
}

/// Whether a release or click on a zone drops.
fn is_zone_drop(clicked: bool, over: bool, released: bool) -> bool {
    clicked || (over && released)
}

/// The paths of the files dropped this frame as one action.
fn dropped_files(ctx: &Context) -> Option<Action> {
    let paths: Vec<String> = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_string_lossy().into_owned())
            .collect()
    });
    // No files, no action
    (!paths.is_empty()).then_some(Action::DropFiles(paths))
}

/// Publishes `value` on the accessibility node of the current ui.
fn set_ui_value(ui: &Ui, value: &str) {
    let _ = ui
        .ctx()
        .accesskit_node_builder(ui.unique_id(), |node| node.set_value(value.to_owned()));
}

/// The pointer position in points.
fn pointer_pos(ctx: &Context) -> (f32, f32) {
    let pos = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(Pos2::ZERO);
    (pos.x, pos.y)
}

/// The position of a response's pointer, else its rect's corner.
fn pos_of(response: &egui::Response) -> (f32, f32) {
    let pos = response
        .interact_pointer_pos()
        .unwrap_or(response.rect.left_bottom());
    (pos.x, pos.y)
}

/// The tile size (picture plus title and padding).
fn tile_size(d: &Draw<'_>) -> (f32, f32) {
    let (w, h) = d.data.thumbnail_size;
    // The card is as wide as the setting; it is the picture area, the title bar and the border high
    (w as f32, h as f32 + get_cap_h(d) + 2.0 * TILE_BORDER)
}

/// The tile indices of a grid row.
fn row_indices(row: usize, columns: usize, total: usize) -> std::ops::Range<usize> {
    (row * columns).min(total)..((row + 1) * columns).min(total)
}

/// The glyph of a tile kind.
fn kind_icon(kind: TileKind) -> Icon {
    // One glyph per kind
    match kind {
        TileKind::Image => Icon::FileImage,
        TileKind::Video => Icon::FileVideo,
        TileKind::Text => Icon::FileText,
        TileKind::File => Icon::File,
    }
}

/// The status icon of a hotkey tip.
fn tip_icon(status: &str) -> Icon {
    // Registered shows a check, anything else a cross
    if status == "registered" {
        Icon::CircleCheck
    } else {
        Icon::CircleX
    }
}

/// The status icon colour: green when registered, red otherwise.
fn tip_tint(d: &Draw<'_>, status: &str) -> egui::Color32 {
    // Registered is a success, anything else an error
    if status == "registered" {
        d.theme.palette().success
    } else {
        d.theme.palette().error
    }
}

/// The key names of a hotkey tip (`Ctrl, PrintScreen` → two keys).
fn tip_keys(tip: &HotkeyTip) -> Vec<String> {
    tip.hotkey
        .split(',')
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(key_cap)
        .collect()
}

/// The name printed on a key cap (`Control` is `Ctrl`).
fn key_cap(key: &str) -> String {
    // Only Control is abbreviated
    if key == "Control" {
        "Ctrl".to_owned()
    } else {
        key.to_owned()
    }
}

/// The fill of a tile.
fn tile_fill(d: &Draw<'_>, selected: bool, hovered: bool) -> egui::Color32 {
    let p = d.theme.palette();
    // Selection and hover raise the fill
    if selected {
        p.control_pressed
    } else if hovered {
        p.control_hover
    } else {
        p.bg_card
    }
}

/// The border colour of a tile.
fn tile_stroke(d: &Draw<'_>, selected: bool) -> egui::Color32 {
    // The selected tile has the accent border
    if selected {
        d.theme.accent.start
    } else {
        d.theme.palette().border
    }
}

/// The border width of a tile.
fn if_selected_width(selected: bool) -> f32 {
    // Choose by the condition for if selected width
    if selected { 2.0 } else { 1.0 }
}

/// The fill of a combine zone.
fn if_hover_fill(d: &Draw<'_>, hovered: bool) -> egui::Color32 {
    // Choose by the condition for if hover fill
    if hovered {
        d.theme.palette().control_hover
    } else {
        d.theme.palette().control_bg
    }
}
