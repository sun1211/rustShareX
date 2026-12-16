//! Drawing of the actions toolbar strip (S-SHELL-09). Every branch is one `render_*` call (convention §8).
//!
//! The strip is the old `capsule-bar`: a pill (border, 12 px corners, padding 4, 2 px between its parts) 4 px inside the window, with the
//! handle (camera glyph and "ShareX"), a divider and one 36 px button or divider per entry.

use super::strip_model::{EntryView, StripAction, StripView};
use super::widgets::{Look, render_text};
use egui::{CursorIcon, Frame, Margin, Pos2, Rect, Role, Sense, Stroke, Ui, Vec2, WidgetInfo};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{ICON_LG, ICON_SM, RADIUS_LG, TOOLBAR_BUTTON};
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, context_menu, icon_button_glyph};

/// Everything the strip is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a StripView,
}

/// The space between the window's edge and the pill.
pub const WINDOW_MARGIN: f32 = 4.0;
/// The padding of the pill (`.capsule-bar { padding: 4px }`).
pub const PILL_PAD: f32 = 4.0;
/// The space between the parts of the pill (`gap: 2px`).
pub const PART_GAP: f32 = 2.0;
/// The width of the handle (the old picture: the 14 px glyph from x = 8, the bold name from x = 35, the divider 2 px after the handle).
pub const HANDLE_WIDTH: f32 = 91.0;
/// The left edge of the glyph in the handle (`padding: 0 10px 0 8px`).
const HANDLE_GLYPH_X: f32 = 8.0;
/// The left edge of the name in the handle: the glyph, then the gap the old picture has.
const HANDLE_NAME_X: f32 = 35.0;
/// The width of a divider with its margins (`.vsep { margin: 6px 4px }`: 1 px and 4 px on each side).
pub const RULE_WIDTH: f32 = 9.0;
/// The height of a divider in the pill (`height: 20px`).
const RULE_HEIGHT: f32 = 20.0;

/// The draggable "ShareX" handle with the right-click menu.
fn render_handle(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<StripAction>) {
    let view = draw.view;
    let p = draw.look.theme.palette();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(HANDLE_WIDTH, TOOLBAR_BUTTON), Sense::click_and_drag());
    // The camera glyph and the bold name, on the middle line
    let glyph = Rect::from_center_size(
        Pos2::new(rect.left() + HANDLE_GLYPH_X + ICON_SM / 2.0, rect.center().y),
        Vec2::splat(ICON_SM),
    );
    Icon::Camera.image(ICON_SM).tint(p.text).paint_at(ui, glyph);
    let name = ui.painter().layout_no_wrap(
        "ShareX".to_owned(),
        egui::FontId::new(13.0, sx_ui_kit::fonts::weight_family(700)),
        p.text,
    );
    ui.painter().galley(
        Pos2::new(rect.left() + HANDLE_NAME_X, rect.center().y - name.size().y / 2.0),
        name,
        p.text,
    );
    a11y::annotate(ui.ctx(), &response, "s-at-handle");
    a11y::set_label(ui.ctx(), &response, &view.handle_title);
    let response = response
        .on_hover_cursor(CursorIcon::Grab)
        .on_hover_text(&view.handle_title);
    // A drag of an unlocked strip moves the window
    if response.drag_started() && view.movable {
        out.push(StripAction::Drag);
    }
    let entries = view.menu();
    let picked = context_menu(&response, draw.look.theme, "s-at-menu", &entries);
    // A picked menu entry becomes its action
    out.extend(picked.and_then(|index| view.menu_action(index)));
}

/// A 36 px divider cell with its 20 px line in the middle (`.capsule-bar .vsep`).
fn render_rule(ui: &mut Ui, draw: &Draw<'_>, id: &str) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(RULE_WIDTH, TOOLBAR_BUTTON), Sense::hover());
    let line = Rect::from_center_size(rect.center(), Vec2::new(1.0, RULE_HEIGHT));
    ui.painter()
        .rect_filled(line, 0.0, draw.look.theme.palette().separator);
    // A divider is a named splitter, as the kit's are
    response.widget_info(|| WidgetInfo::labeled(Role::Splitter, true, "Separator"));
    a11y::annotate(ui.ctx(), &response, id);
}

/// A button of a job: 36 px square with an 18 px glyph.
fn render_job(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<StripAction>, entry: &EntryView, icon: Icon) {
    let spec = IconButtonSpec {
        id: &entry.id,
        icon,
        label: &entry.title,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: true,
    };
    // A click runs the job
    if icon_button_glyph(ui, draw.look.theme, &spec, (TOOLBAR_BUTTON, ICON_LG)).clicked() {
        out.push(StripAction::Run(entry.job.clone()));
    }
}

/// One entry: a button, or the rule of a separator.
fn render_entry(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<StripAction>, entry: &EntryView) {
    // A separator has no glyph
    match entry.icon {
        Some(icon) => render_job(ui, draw, out, entry, icon),
        None => render_rule(ui, draw, &entry.id),
    }
}

/// The hint shown while something is dragged over.
fn render_hint(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    render_text(ui, &draw.look, "s-at-drop", text);
}

/// The inside of the pill: the handle, its divider and the entries in list order.
fn render_parts(ui: &mut Ui, draw: &Draw<'_>) -> Vec<StripAction> {
    let mut out = Vec::new();
    // The parts are 2 px apart and every row is as high as a button
    ui.spacing_mut().item_spacing.x = PART_GAP;
    ui.spacing_mut().interact_size.y = TOOLBAR_BUTTON;
    ui.horizontal(|ui| {
        render_handle(ui, draw, &mut out);
        render_rule(ui, draw, "s-at-handle-rule");
        // Every entry in list order
        for entry in &draw.view.entries {
            render_entry(ui, draw, &mut out, entry);
        }
        // The hint shows only while dragging
        if let Some(text) = &draw.view.drop_hint {
            render_hint(ui, draw, text);
        }
    });
    out
}

/// The pill: the elevated fill, the strong border and 12 px corners, 4 px of padding.
fn render_pill(ui: &mut Ui, draw: &Draw<'_>) -> Vec<StripAction> {
    let p = draw.look.theme.palette();
    Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, p.border_strong))
        .corner_radius(RADIUS_LG)
        .inner_margin(Margin::same(PILL_PAD as i8))
        .show(ui, |ui| render_parts(ui, draw))
        .inner
}

/// The whole strip; returns what the user asked for.
pub fn show_strip(ui: &mut Ui, draw: &Draw<'_>) -> Vec<StripAction> {
    // The pill sits 4 px inside the window
    Frame::NONE
        .inner_margin(Margin::same(WINDOW_MARGIN as i8))
        .show(ui, |ui| render_pill(ui, draw))
        .inner
}
