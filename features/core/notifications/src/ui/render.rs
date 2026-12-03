//! Drawing of one toast: picture, title, text and the buttons that appear on hover (S-SHELL-08).
//!
//! Original: `NotificationForm` painting. Ported from: `$TS toast.tsx`. Decisions live in `logic`; each branch here is
//! one `render_*` call.

use super::events::Action;
use super::logic::{ClickButton, action_for_click, button_share, closes_toast, picture_uri};
use crate::rules::TOAST_ACTIONS;
use crate::settings::ToastButton;
use crate::state::Toast;
use egui::text::LayoutJob;
use egui::{Color32, FontId, PointerButton, Response, Sense, Ui, WidgetInfo};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::theme::{Palette, Theme};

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
    render_content(ui, draw);
    let mut actions = body_actions(&body, draw.toast);
    actions.extend(render_buttons(ui, draw));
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

/// Picture, title and text.
fn render_content(ui: &mut Ui, draw: &Draw<'_>) {
    // Picture on the left, title and text on the right, as the original toast
    let p = draw.theme.palette();
    ui.horizontal(|ui| {
        picture_uri(draw.toast).into_iter().for_each(|uri| {
            let image = egui::Image::new(uri).max_size(egui::vec2(96.0, 96.0));
            ui.add(image);
        });
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(&draw.toast.title).strong().color(p.text));
            ui.label(egui::RichText::new(&draw.toast.text).color(p.text_secondary));
        });
    });
}

/// The button row, drawn only while hovered: the buttons sit side by side and share the width of the toast equally, so
/// the row ends inside the window however many buttons there are (`$TS` `.toast .actions button { flex: 1 }`).
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // Not hovered: no buttons
    if !draw.hovered {
        return Vec::new();
    }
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
