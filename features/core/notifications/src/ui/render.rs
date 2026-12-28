//! Drawing of one toast: picture, title, text and the buttons that appear on hover (S-SHELL-08).
//!
//! Original: `NotificationForm` painting. Ported from: `$TS toast.tsx`. Decisions live in `logic`; each branch here is
//! one `render_*` call.

use super::events::Action;
use super::logic::{ACTIONS_H, ClickButton, action_for_click, button_share, closes_toast};
use crate::rules::TOAST_ACTIONS;
use crate::settings::ToastButton;
use crate::state::Toast;
use egui::text::LayoutJob;
use egui::{Color32, FontId, PointerButton, Response, Sense, Ui, WidgetInfo};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, RADIUS_LG};
use sx_ui_kit::theme::{Palette, Theme};
use sx_ui_kit::thumb::decoded_cost;
use sx_ui_kit::widgets::icon_tile;

/// The long side of the toast thumbnail the pipeline makes (card L1), the most egui decodes for a toast picture.
const THUMBNAIL_EDGE: u32 = 192;

/// The size of a button label (`$TS` `.toast .actions button { font-size: 11px }`).
const LABEL_SIZE: f32 = 11.0;

/// The room kept free left and right of a label inside its button (`padding: 8px 4px`).
const LABEL_PAD: f32 = 4.0;

/// What a frame of the toast reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The toast.
    pub toast: &'a Toast,
    /// The pointer is over the toast.
    pub hovered: bool,
    /// 1 while shown, falling to 0 during the fade.
    pub opacity: f32,
}

/// The pointer buttons of the body and the click they are.
const BODY_BUTTONS: [(PointerButton, ClickButton); 3] = [
    (PointerButton::Primary, ClickButton::Left),
    (PointerButton::Middle, ClickButton::Middle),
    (PointerButton::Secondary, ClickButton::Right),
];

/// The visible label of a button: its custom text or the translated name of its action.
pub fn button_label(i18n: &I18n, button: &ToastButton) -> String {
    // A custom label wins when it has text
    match button.label.as_deref().filter(|l| !l.is_empty()) {
        Some(label) => label.to_owned(),
        None => default_label(i18n, button),
    }
}

/// The translated name of a button's action.
fn default_label(i18n: &I18n, button: &ToastButton) -> String {
    let key = TOAST_ACTIONS
        .iter()
        .find(|(a, _, _)| *a == button.action)
        .map_or("toast.action.close", |(_, _, label)| *label);
    i18n.tr(key)
}

/// Draws the toast and returns what the user did.
pub fn show_toast(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    ui.set_opacity(draw.opacity);
    // The body takes clicks first so the buttons drawn after it win where they overlap
    let body = ui.interact(
        ui.max_rect(),
        ui.scope_id().with(("toast-body", draw.toast.id)),
        Sense::click(),
    );
    a11y::describe_ui(
        ui,
        egui::accesskit::Role::Group,
        &draw.i18n.tr("toast.window"),
        "s-shell-08",
    );
    // The card holds the body and, while hovered, the buttons under it
    let (buttons, card) = render_card(ui, draw);
    // The group's node covers the card (a picture of the toast is cropped to it)
    a11y::set_bounds(ui.ctx(), ui.unique_id(), card);
    let mut actions = body_actions(&body, draw.toast);
    actions.extend(buttons);
    actions
}

/// The actions of the clicks on the body.
fn body_actions(body: &egui::Response, toast: &Toast) -> Vec<Action> {
    BODY_BUTTONS
        .iter()
        .filter(|(pointer, _)| body.clicked_by(*pointer))
        .filter_map(|(_, click)| action_for_click(toast, *click))
        .flat_map(|name| click_actions(&name, false))
        .collect()
}

/// A click on `name`, followed by the close when it dismisses.
fn click_actions(name: &str, dismiss: bool) -> Vec<Action> {
    let mut out = vec![Action::Click(name.to_owned())];
    // The click action itself closes in the feature; a dismissing button asks for it
    if closes_toast(name, dismiss) && name != "CloseNotification" {
        out.push(Action::Close);
    }
    out
}

/// The side of the picture or the info tile (the old toast's `Tile` is 32 px).
const TILE_SIDE: f32 = 32.0;
/// The space between the tile and the lines.
const TILE_GAP: f32 = 10.0;
/// The padding of the card: 12 px above and below, 14 px at the sides (`.toast .body { padding: 12px 14px }`).
const CARD_PAD: egui::Margin = egui::Margin {
    left: 14,
    right: 14,
    top: 12,
    bottom: 12,
};
/// The line height of the title. The CSS is an 18 px line, 8 px, a 16 px line (`.medium`, `.small.mt8`); egui centres a glyph in
/// its line differently from a browser, so the same 42 px are split 20 + 4 + 18, which puts the glyph rows of the title and of the
/// message where the old picture has them (measured: title ink rows 17..27, message 41..52).
const TITLE_LINE: f32 = 20.0;
/// The size of the message line (`.small`: 12 px).
const TEXT_SIZE: f32 = 12.0;
/// The line height of the message line (see `TITLE_LINE`).
const TEXT_LINE: f32 = 18.0;
/// The space between the title and the message line (see `TITLE_LINE`).
const LINES_GAP: f32 = 4.0;

/// The card: the elevated colour, a 1 px strong border and 12 px corners, as large as the window, with the body and, while hovered, the button row under it.
fn render_card(ui: &mut Ui, draw: &Draw<'_>) -> (Vec<Action>, egui::Rect) {
    let p = draw.theme.palette();
    let size = ui.available_size();
    let card = egui::Frame::new()
        .fill(p.bg_elevated)
        .stroke(egui::Stroke::new(1.0, p.border_strong))
        .corner_radius(RADIUS_LG)
        .show(ui, |ui| {
            // The card fills the window (the border is 1 px on each side); the rows touch each other
            ui.set_min_size(size - egui::vec2(2.0, 2.0));
            ui.spacing_mut().item_spacing.y = 0.0;
            render_body(ui, draw);
            render_buttons(ui, draw)
        });
    // What the buttons did, and where the card is
    (card.inner, card.response.rect)
}

/// The body: the picture or tile on the left, the lines on the right, 10 px apart, inside the card padding.
fn render_body(ui: &mut Ui, draw: &Draw<'_>) {
    egui::Frame::new().inner_margin(CARD_PAD).show(ui, |ui| {
        // The body spans the card so the button row under it does too
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing = egui::vec2(TILE_GAP, 0.0);
        ui.horizontal_top(|ui| {
            render_picture(ui, draw);
            render_lines(ui, draw);
        });
    });
}

/// The picture of the toast, or the info tile when it has none.
fn render_picture(ui: &mut Ui, draw: &Draw<'_>) {
    // A toast with a picture shows it; the others show the tile
    match draw.toast.image_path.as_deref() {
        Some(path) => render_image(ui, path),
        None => render_info_tile(ui, draw),
    }
}

/// The thumbnail of a capture (a file of at most 192 px made by the pipeline), no larger than the tile's side. The kit's
/// cache owns its URI: it counts what egui keeps for it and forgets it when it is the oldest over the budget.
fn render_image(ui: &mut Ui, path: &str) {
    let cost = decoded_cost(THUMBNAIL_EDGE, THUMBNAIL_EDGE);
    let uri = sx_ui_kit::thumb::file(ui.ctx(), "toast", path, cost);
    ui.add(egui::Image::new(uri).max_size(egui::vec2(TILE_SIDE, TILE_SIDE)));
}

/// The accent tile with the info glyph.
fn render_info_tile(ui: &mut Ui, draw: &Draw<'_>) {
    icon_tile(ui, draw.theme, Icon::Info, TILE_SIDE);
}

/// The title: 13 px / 500 in the text colour.
fn title_text(theme: &Theme, toast: &Toast) -> egui::RichText {
    egui::RichText::new(&toast.title)
        .size(13.0)
        .family(sx_ui_kit::fonts::weight_family(500))
        .line_height(Some(TITLE_LINE))
        .color(theme.palette().text)
}

/// The message: 12 px in the secondary colour.
fn message_text(theme: &Theme, toast: &Toast) -> egui::RichText {
    egui::RichText::new(&toast.text)
        .size(TEXT_SIZE)
        .line_height(Some(TEXT_LINE))
        .color(theme.palette().text_secondary)
}

/// The height of the title and the whole message in a toast `width` points wide, wrapped as [`render_lines`] draws them.
pub fn get_lines_height(ui: &Ui, theme: &Theme, toast: &Toast, width: f32) -> f32 {
    // What the border, the padding, the tile and its gap leave for the lines
    let room = width - 2.0 - CARD_PAD.sum().x - TILE_SIDE - TILE_GAP;
    let height = |text: egui::RichText| {
        egui::WidgetText::from(text)
            .into_galley(ui, Some(egui::TextWrapMode::Wrap), room, egui::TextStyle::Body)
            .size()
            .y
    };
    // Whole points, so rounding never leaves the last row a fraction short
    (height(title_text(theme, toast)) + LINES_GAP + height(message_text(theme, toast))).ceil()
}

/// The title over the message, both whole: they wrap, and lines beyond the highest card are reached by scrolling.
fn render_lines(ui: &mut Ui, draw: &Draw<'_>) {
    // The room of the lines ends above the padding of the card and, while hovered, above the button row
    let room = ui.max_rect().height() - f32::from(CARD_PAD.bottom) - get_buttons_height(draw);
    egui::ScrollArea::vertical()
        .id_salt(("toast-lines", draw.toast.id))
        // Only the wheel and the bar scroll: a press belongs to the click action of the toast
        .scroll_source(
            egui::scroll_area::ScrollSource::SCROLL_BAR | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
        )
        .max_height(room)
        .show(ui, |ui| {
            // A column of its own: the scroll area would go on with the row of the tile
            ui.vertical(|ui| {
                // The two texts are apart by the margin of the message, not by egui's row spacing
                ui.spacing_mut().item_spacing.y = LINES_GAP;
                ui.add(egui::Label::new(title_text(draw.theme, draw.toast)).wrap());
                ui.add(egui::Label::new(message_text(draw.theme, draw.toast)).wrap());
            });
        });
}

/// The height the button row takes now.
fn get_buttons_height(draw: &Draw<'_>) -> f32 {
    // The row shows only while hovered, and only when there are buttons
    if draw.hovered && !draw.toast.buttons.is_empty() {
        ACTIONS_H
    } else {
        0.0
    }
}

/// The button row, drawn only while hovered: the buttons sit side by side and share the width of the toast equally, so
/// the row ends inside the window however many buttons there are (`$TS` `.toast .actions button { flex: 1 }`).
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // Not hovered: no buttons
    if !draw.hovered {
        return Vec::new();
    }
    // The row is divided from the body by a 1 px line (`.toast .actions { border-top }`)
    render_actions_rule(ui, draw.theme.palette().border);
    // Every button gets the same share of the row
    let share = button_share(ui.available_width(), draw.toast.buttons.len());
    ui.horizontal(|ui| {
        // The buttons touch each other, as the cells of a flex row do
        ui.spacing_mut().item_spacing.x = 0.0;
        draw.toast
            .buttons
            .iter()
            .flat_map(|b| render_button(ui, draw, b, share))
            .collect()
    })
    .inner
}

/// The 1 px line above the button row.
fn render_actions_rule(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
}

/// One button, `width` points wide; its press runs only its own action.
fn render_button(ui: &mut Ui, draw: &Draw<'_>, spec: &ToastButton, width: f32) -> Vec<Action> {
    // The action name keys the id and the click result
    let name = format!("{:?}", spec.action);
    let id = a11y::make_id(&["shell", "08", "button", &name]);
    let label = button_label(draw.i18n, spec);
    let response = render_cell(ui, draw.theme, &id, &label, width);
    // A press reports its action; no press reports nothing
    if response.clicked() {
        click_actions(&name, spec.dismiss_notification)
    } else {
        Vec::new()
    }
}

/// The cell of one button: `width` wide and as high as a control, the label small and centred.
fn render_cell(ui: &mut Ui, theme: &Theme, id: &str, label: &str, width: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, H_MD), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Button, true, label));
    let (fill, text) = cell_colors(theme.palette(), response.hovered());
    ui.painter().rect_filled(rect, 0.0, fill);
    let galley = ui
        .painter()
        .layout_job(label_job(label, width - 2.0 * LABEL_PAD, text));
    // The label is centred in the cell
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, text);
    a11y::annotate(ui.ctx(), &response, id);
    response
}

/// The fill and the label colour of a cell: the hovered one is lit (`.toast .actions button:hover`).
fn cell_colors(palette: &Palette, hovered: bool) -> (Color32, Color32) {
    // A hovered cell has the hover fill and the full text colour
    if hovered {
        (palette.control_hover, palette.text)
    } else {
        (Color32::TRANSPARENT, palette.text_secondary)
    }
}

/// The label on one line, cut with an ellipsis where it would pass `max_width`.
fn label_job(label: &str, max_width: f32, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::simple(
        label.to_owned(),
        FontId::proportional(LABEL_SIZE),
        color,
        max_width,
    );
    // One row only: what does not fit is replaced by the ellipsis
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('\u{2026}');
    job
}
