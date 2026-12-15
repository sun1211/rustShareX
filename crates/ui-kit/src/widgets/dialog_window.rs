//! The dialog that fills its own window (the old app's `dialogs.ts` windows: message box, input box, select box, file exists, …):
//! the head with its 44 px tile and title, a padded body that scrolls when it is taller than the window, and the footer bar pinned
//! to the window's bottom whose buttons end 20 px from the right edge. It is the [`overlay_card`](super::overlay_card) drawing
//! without the scrim and the card's border: the window is the card. Focus, Tab and Escape are those of [`window_frame`].

use super::dialog::{mark_shown, window_frame};
use super::overlay_card::{
    BODY_MIN, OverlayCardSpec, TileTone, get_foot_height, get_head_height, render_body, render_foot,
    render_head,
};
use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use egui::{Id, Ui, Vec2, accesskit};

/// What a dialog window shows.
#[derive(Debug, Clone, Copy)]
pub struct DialogWindowSpec<'a> {
    /// Stable `s-…` id of the dialog (the window's root node).
    pub id: &'a str,
    /// The title in the head, and the dialog's accessible name.
    pub title: &'a str,
    /// The line under the title (13 px, secondary); `None` draws the title alone.
    pub subtitle: Option<&'a str>,
    /// The glyph of the head's tile.
    pub icon: Icon,
    /// The tint of the tile.
    pub tone: TileTone,
    /// Whether Escape cancels.
    pub dismissable: bool,
    /// Whether the footer band is drawn; the select box has none, its options are in the body.
    pub footer: bool,
}

/// What one pass of a dialog window produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogWindowOutcome<B, F> {
    /// What the body returned.
    pub body: B,
    /// What the footer returned; `None` for a dialog without one.
    pub foot: Option<F>,
    /// Escape asked to cancel.
    pub cancelled: bool,
}

/// The height the footer takes: nothing for a dialog without one.
fn get_footer_height(footer: bool) -> f32 {
    // The select box has no band under its options
    if footer { get_foot_height() } else { 0.0 }
}

/// Draws the dialog in the window `ui` fills: the head, the body (`body`) and the footer (`foot`, laid out right to left, see
/// [`footer_buttons`](super::footer_buttons)); both closures are told whether the dialog just opened (to give a default button the
/// focus). The body takes the height the head and the footer leave, so the footer is always on the window's bottom edge.
pub fn dialog_window<B, F>(
    ui: &mut Ui,
    theme: &Theme,
    spec: &DialogWindowSpec<'_>,
    body: impl FnOnce(&mut Ui, bool) -> B,
    foot: impl FnOnce(&mut Ui, bool) -> F,
) -> DialogWindowOutcome<B, F> {
    // Whether the dialog is fresh is read before it draws
    let opened = mark_shown(ui.ctx(), Id::unique((spec.id, "dialog-window-shown")));
    let (width, height) = (ui.available_width(), ui.available_height());
    // The head is the overlay card's head, without a close button (a window has its own)
    let head = OverlayCardSpec {
        id: spec.id,
        title: spec.title,
        width,
        icon: spec.icon,
        tone: spec.tone,
        subtitle: spec.subtitle,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: spec.dismissable,
        role: accesskit::Role::Dialog,
        child_focus: false,
    };
    let framed = window_frame(ui, spec.id, spec.title, spec.dismissable, |ui| {
        // The head, the body and the footer touch each other: they pad themselves
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        render_head(ui, theme, &head, width);
        // The body takes what the head and the footer (when there is one) leave
        let room = (height - get_head_height() - get_footer_height(spec.footer)).max(BODY_MIN);
        let body = render_body(ui, width, (room, true), opened, body);
        // A dialog without a footer draws no band and leaves its closure alone
        let foot = spec
            .footer
            .then(|| render_foot(ui, theme, width, (opened, false), foot));
        // The root node carries the window's rectangle, so a picture can be cropped to it and a test can measure it
        a11y::set_bounds(ui.ctx(), ui.unique_id(), ui.max_rect());
        (body, foot)
    });
    DialogWindowOutcome {
        body: framed.inner.0,
        foot: framed.inner.1,
        cancelled: framed.cancelled,
    }
}
