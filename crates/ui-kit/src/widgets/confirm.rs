//! The confirmation of the design: an overlay card with a head tile and title, a message and the answers in the footer
//! (`$TS` `Confirm` / `PromptModal` / `ExitConfirmation`). It is the [`overlay_card`] model with a text body, so every question
//! the app asks looks the same: tile, title, message, buttons on the right.
//!
//! Behaviour (`primitives/dialog.tsx`): focus goes to the `focus` button when there is one, else to the card itself; Escape and a
//! press on the scrim answer `cancel` when it is set and do nothing when it is not; Enter acts on the focused button only.

use super::buttons::{ButtonSpec, button_ex};
use super::dialog::mark_shown;
use super::look::ButtonVariant;
use super::overlay_card::{OverlayCardSpec, TileTone, overlay_card};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::H_MD;
use egui::{Context, Id, RichText, Ui, accesskit};

/// One answer of a confirmation.
#[derive(Debug, Clone, Copy)]
pub struct ConfirmButton<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// The look: `Primary` for the answer the question is after, `Danger` for a destructive one, `Default` otherwise.
    pub variant: ButtonVariant,
    /// Glyph in front of the label.
    pub icon: Option<Icon>,
}

/// A confirmation.
#[derive(Debug, Clone, Copy)]
pub struct ConfirmSpec<'a> {
    /// Stable `s-…` id of the card.
    pub id: &'a str,
    /// The title in the head, and the card's accessible name.
    pub title: &'a str,
    /// The question under the head.
    pub message: &'a str,
    /// The glyph of the head's tile.
    pub icon: Icon,
    /// The tint of the tile.
    pub tone: TileTone,
    /// The card's outer width in points.
    pub width: f32,
    /// Font size of the message (13 by default, 14 for the exit question, 12 for "small" ones).
    pub size: f32,
    /// Whether the message is drawn in the secondary text colour.
    pub muted: bool,
    /// The answers, left to right.
    pub buttons: &'a [ConfirmButton<'a>],
    /// The answer Escape and a press on the scrim give; `None` makes the card dismiss-proof.
    pub cancel: Option<usize>,
    /// The answer that has the focus when the card opens; `None` focuses the card itself.
    pub focus: Option<usize>,
}

/// Whether button `index` is the one that takes the focus of a freshly opened card.
fn is_focus_target(opened: bool, index: usize, focus: Option<usize>) -> bool {
    // Only a card that just opened moves the focus, and only to the asked button
    opened && focus == Some(index)
}

/// The answer a pass gives: the pressed button, else the cancel answer when Escape or the scrim asked for it.
fn get_answer(pressed: Option<usize>, cancelled: bool, cancel: Option<usize>) -> Option<usize> {
    // A pressed button wins over a cancel of the same pass
    pressed.or(cancel.filter(|_| cancelled))
}

/// The line height of a message: 16 px for a small one (`--sx-text-small-line`), the body line of 18 px otherwise.
fn get_message_line(size: f32) -> f32 {
    // Only the small (12 px) messages have the tighter line
    if size <= 12.0 { 16.0 } else { 18.0 }
}

/// Draws the message of the body.
fn render_message(ui: &mut Ui, theme: &Theme, spec: &ConfirmSpec<'_>) {
    // Secondary ink for a muted message, the main text colour otherwise
    let p = theme.palette();
    // The muted flag picks the ink
    let ink = if spec.muted { p.text_secondary } else { p.text };
    ui.label(
        RichText::new(spec.message)
            .font(crate::fonts::font(spec.size, 400))
            .color(ink)
            .line_height(Some(get_message_line(spec.size))),
    );
}

/// Draws the answers of a dialog's footer, which runs right to left: `buttons` is the screen order (left to right, the primary
/// answer last, as the old app orders `Cancel`, `OK`), so the list is walked from its end. The button `focus` names takes the
/// focus of a freshly opened dialog. Returns the pressed index.
pub fn footer_buttons(
    ui: &mut Ui,
    theme: &Theme,
    buttons: &[ConfirmButton<'_>],
    focus: Option<usize>,
    opened: bool,
) -> Option<usize> {
    let mut pressed = None;
    // Right to left, so walk the list from its end and the first button ends up on the left
    for (index, answer) in buttons.iter().enumerate().rev() {
        let response = button_ex(
            ui,
            theme,
            &ButtonSpec {
                id: answer.id,
                label: answer.label,
                icon: answer.icon,
                hint: None,
                variant: answer.variant,
                active: false,
                enabled: true,
                height: H_MD,
            },
        );
        // The focus button of a freshly opened card asks for it
        if is_focus_target(opened, index, focus) {
            response.request_focus();
        }
        // A click is the answer of this button
        if response.clicked() {
            pressed = Some(index);
        }
    }
    pressed
}

/// The answers of a confirmation, in its footer.
fn render_buttons(ui: &mut Ui, theme: &Theme, spec: &ConfirmSpec<'_>, opened: bool) -> Option<usize> {
    footer_buttons(ui, theme, spec.buttons, spec.focus, opened)
}

/// Draws a confirmation and returns the index of the answer given this pass: a click, Enter on the focused button, or Escape / a
/// press on the scrim when `cancel` is set.
pub fn confirm_dialog(ctx: &Context, theme: &Theme, spec: &ConfirmSpec<'_>) -> Option<usize> {
    // The card is the overlay model: head with tile and title, text body, answers in the footer
    let card = OverlayCardSpec {
        id: spec.id,
        title: spec.title,
        width: spec.width,
        icon: spec.icon,
        tone: spec.tone,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: spec.cancel.is_some(),
        role: accesskit::Role::AlertDialog,
        child_focus: spec.focus.is_some(),
    };
    // Whether the card is fresh is read before it draws; the overlay records its own flag
    let opened = mark_shown(ctx, Id::unique((spec.id, "confirm-shown")));
    let outcome = overlay_card(
        ctx,
        theme,
        &card,
        |ui, _| render_message(ui, theme, spec),
        |ui, _| render_buttons(ui, theme, spec, opened),
    );
    get_answer(outcome.foot, outcome.cancelled, spec.cancel)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [D-2] only a freshly opened card moves the focus, and only to the button the spec names.
    #[test]
    fn the_focus_goes_to_the_named_button_on_open_only() {
        assert!(is_focus_target(true, 1, Some(1)));
        assert!(!is_focus_target(true, 0, Some(1)));
        assert!(!is_focus_target(false, 1, Some(1)));
        // No named button: the card takes the focus, so no button asks
        assert!(!is_focus_target(true, 0, None));
    }

    /// Covers: [D-2] Escape and the scrim answer `cancel` when it is set and nothing when it is not; a pressed button wins.
    #[test]
    fn cancel_answers_only_when_it_is_set() {
        assert_eq!(get_answer(None, true, Some(0)), Some(0));
        assert_eq!(get_answer(None, true, None), None);
        assert_eq!(get_answer(None, false, Some(0)), None);
        assert_eq!(get_answer(Some(2), true, Some(0)), Some(2));
    }
}
