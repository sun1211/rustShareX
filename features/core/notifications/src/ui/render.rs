//! Drawing of one toast: picture, title, text and the buttons that appear on hover (S-SHELL-08).
//!
//! Original: `NotificationForm` painting. Ported from: `$TS toast.tsx`. Decisions live in `logic`; each branch here is
//! one `render_*` call.

use super::events::Action;
use super::logic::{ClickButton, action_for_click, closes_toast, picture_uri};
use crate::rules::TOAST_ACTIONS;
use crate::settings::ToastButton;
use crate::state::Toast;
use egui::{PointerButton, Sense, Ui};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, button};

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

/// The button row, drawn only while hovered.
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // Not hovered: no buttons
    if !draw.hovered {
        return Vec::new();
    }
    ui.horizontal(|ui| {
        draw.toast
            .buttons
            .iter()
            .flat_map(|b| render_button(ui, draw, b))
            .collect()
    })
    .inner
}

/// One button; its press runs only its own action.
fn render_button(ui: &mut Ui, draw: &Draw<'_>, spec: &ToastButton) -> Vec<Action> {
    // The action name keys the id and the click result
    let name = format!("{:?}", spec.action);
    let id = a11y::make_id(&["shell", "08", "button", &name]);
    let label = button_label(draw.i18n, spec);
    let response = button(ui, draw.theme, &id, &label, ButtonVariant::Default, false, true);
    // A press reports its action; no press reports nothing
    if response.clicked() {
        click_actions(&name, spec.dismiss_notification)
    } else {
        Vec::new()
    }
}
