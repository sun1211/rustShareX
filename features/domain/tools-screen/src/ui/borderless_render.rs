//! Drawing of the borderless window tool (S-TOOL-22): the old dialog with its tile and title, the cards Window and Options, a hint
//! and a footer band with the Toggle button. Every branch is one `render_*` call (convention §8); what to show was decided in
//! `borderless_model`.
//!
//! Original: `BorderlessWindowWindow`. Ported from `$TS window-tools-windows.tsx`.

use super::borderless_model::{BorderlessAction, BorderlessView};
use super::widgets::{Choice, Field, Look, render_field, render_select, render_styled};
use egui::{RichText, Ui};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, DialogHead, DialogWindowSpec, HeadTile, TextKind, TileTone,
    ToggleKind, button_ex, card_action, dialog_window, toggle, tool_row,
};

/// The width of the list and of the title box (`.w-xl` of the list; the title box fills its column, which is as wide).
const CONTROL_WIDTH: f32 = 260.0;
/// The line of the hint and of the failure (`.hint`, `.err`: 12 px on a 16 px line).
const NOTE_LINE: f32 = 16.0;
/// The size of the glyph in front of a failure (`<Icon size={14}>`) and the space after it (`.err { gap: 6px }`).
const FAILURE_GLYPH: f32 = 14.0;
const FAILURE_GAP: f32 = 6.0;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a BorderlessView,
}

/// The entries with the placeholder's text filled in.
fn entries(draw: &Draw<'_>) -> Vec<String> {
    let mut list = draw.view.entries.clone();
    // The first entry is the placeholder, which has no text of its own
    list[0] = draw.look.i18n.tr("bw-select");
    list
}

/// The window list in its row.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    // One row: the label, then the list at its 260 px
    let options = entries(draw);
    let label = draw.look.i18n.tr("bw-list-label");
    let choice = Choice {
        id: "bw-list",
        label: &label,
        options: &options,
        selected: Some(draw.view.selected),
        placeholder: &options[0],
        enabled: true,
        width: CONTROL_WIDTH,
    };
    tool_row(ui, draw.look.theme, &label, |ui| {
        render_select(ui, &draw.look, out, &choice, BorderlessAction::Select);
    });
}

/// The title box in its row.
fn render_title(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    // One row: the label, then the box filling the column
    let label = draw.look.i18n.tr("bw-title-label");
    let hint = draw.look.i18n.tr("bw-title-hint");
    tool_row(ui, draw.look.theme, &label, |ui| {
        let field = Field {
            id: "bw-title",
            label: &label,
            hint: &hint,
            kind: TextKind::Single,
            enabled: true,
            width: ui.available_width(),
        };
        render_field(
            ui,
            &draw.look,
            out,
            &field,
            &draw.view.title,
            BorderlessAction::Title,
        );
    });
}

/// The failure line of the last toggle: the failure glyph and the reason, 6 px apart, in the error colour.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a refused toggle shows it
    if let Some(reason) = &draw.view.error {
        render_failure_line(ui, draw, reason);
    }
}

/// The line itself.
fn render_failure_line(ui: &mut Ui, draw: &Draw<'_>, reason: &str) {
    // The glyph first, then the reason in a line of its own
    let ink = draw.look.theme.palette().error;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = FAILURE_GAP;
        ui.add(Icon::CircleX.image(FAILURE_GLYPH).tint(ink));
        let words = RichText::new(reason)
            .size(12.0)
            .line_height(Some(NOTE_LINE))
            .color(ink);
        render_styled(ui, "bw-error", reason, words);
    });
}

/// The card Window: its list, its title box and the last failure.
fn render_window_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    // The card holds its two rows and the failure under them
    let title = draw.look.i18n.tr("bw-window");
    let head = CardActionSpec {
        id: "bw-window",
        title: &title,
        icon: Some(Icon::AppWindow),
    };
    card_action(
        ui,
        draw.look.theme,
        &head,
        |_| {},
        |ui| {
            render_list(ui, draw, out);
            render_title(ui, draw, out);
            render_failure(ui, draw);
        },
    );
}

/// One option as a check box (`Checkbox`) that reports the new value through `make`.
fn render_option(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<BorderlessAction>,
    id: &str,
    (value, make): (bool, fn(bool) -> BorderlessAction),
) {
    let label = draw.look.i18n.tr(id);
    let mut on = value;
    // A flip reports the new value
    if toggle(
        ui,
        draw.look.theme,
        id,
        &label,
        &mut on,
        ToggleKind::Checkbox,
        true,
    )
    .changed()
    {
        out.push(make(on));
    }
}

/// The card Options: the three check boxes.
fn render_options_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<BorderlessAction>) {
    let title = draw.look.i18n.tr("bw-options");
    let head = CardActionSpec {
        id: "bw-options",
        title: &title,
        icon: None,
    };
    let view = draw.view;
    card_action(
        ui,
        draw.look.theme,
        &head,
        |_| {},
        |ui| {
            // Remember, close after, keep the taskbar: the old order
            render_option(
                ui,
                draw,
                out,
                "bw-remember",
                (view.remember, BorderlessAction::Remember),
            );
            render_option(
                ui,
                draw,
                out,
                "bw-close",
                (view.close_after, BorderlessAction::CloseAfter),
            );
            render_option(
                ui,
                draw,
                out,
                "bw-taskbar",
                (view.taskbar, BorderlessAction::Taskbar),
            );
        },
    );
}

/// The hint under the cards (`.hint`).
fn render_hint(ui: &mut Ui, draw: &Draw<'_>) {
    let text = draw.look.i18n.tr("bw-hint");
    let words = RichText::new(&text)
        .size(12.0)
        .line_height(Some(NOTE_LINE))
        .color(draw.look.theme.palette().text_tertiary);
    render_styled(ui, "bw-hint", &text, words);
}

/// The body: both cards and the hint.
fn render_body(ui: &mut Ui, draw: &Draw<'_>) -> Vec<BorderlessAction> {
    let mut out = Vec::new();
    // Top to bottom: the window card, the options card and the hint
    render_window_card(ui, draw, &mut out);
    render_options_card(ui, draw, &mut out);
    render_hint(ui, draw);
    out
}

/// The footer: Toggle borderless, the accent button with its glyph, which needs a title.
fn render_foot(ui: &mut Ui, draw: &Draw<'_>) -> Vec<BorderlessAction> {
    let label = draw.look.i18n.tr("bw-toggle");
    let spec = ButtonSpec {
        id: "bw-toggle",
        label: &label,
        icon: Some(Icon::Maximize2),
        hint: None,
        variant: ButtonVariant::Primary,
        active: false,
        enabled: draw.view.can_toggle,
        height: H_MD,
    };
    let mut out = Vec::new();
    // A click asks to toggle
    if button_ex(ui, draw.look.theme, &spec).clicked() {
        out.push(BorderlessAction::Toggle);
    }
    out
}

/// Draws the whole window and returns what the user did.
pub fn show_borderless(ui: &mut Ui, draw: &Draw<'_>) -> Vec<BorderlessAction> {
    let title = draw.look.i18n.tr("bw-heading");
    let window = draw.look.i18n.tr("bw-window-title");
    // The head is the 44 px tile and the title; the window's root node is `s-tool-22`
    let spec = DialogWindowSpec {
        id: "s-tool-22",
        title: &window,
        head: Some(DialogHead {
            text: &title,
            text_id: Some("bw-heading"),
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::AppWindow,
                tone: TileTone::Accent,
                id: Some("bw-icon"),
                label: "app-window",
            }),
        }),
        dismissable: false,
        footer: true,
    };
    let shown = dialog_window(
        ui,
        draw.look.theme,
        &spec,
        |ui, _| render_body(ui, draw),
        |ui, _| render_foot(ui, draw),
    );
    // What the body asked for, then what the footer asked for
    let mut out = shown.body;
    out.extend(shown.foot.into_iter().flatten());
    out
}
