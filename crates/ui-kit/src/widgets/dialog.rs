//! Dialogs: the modal `dialog` on a scrim, the whole-window `window_frame` and the ready-made `message_dialog`.
//! A dialog moves focus in when it opens, keeps Tab inside, cancels on Escape or a press on the scrim (unless it is
//! dismiss-proof) and never lets a press inside it count as a scrim press.

use super::button;
use super::logic;
use super::look::ButtonVariant;
use super::surfaces::{StatusKind, status_icon};
use crate::a11y;
use crate::theme::Theme;
use crate::theme::generated::{RADIUS_LG, SPACE_8, SPACE_20};
use egui::{
    Color32, Context, EventFilter, Frame, Id, Key, LayerId, Margin, Modal, Modifiers, Sense, Shadow, Stroke,
    Ui, UiBuilder, accesskit,
};

/// Settings of a modal dialog.
#[derive(Debug, Clone, Copy)]
pub struct DialogSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Accessible name of the dialog.
    pub title: &'a str,
    /// Card width in points.
    pub width: f32,
    /// Whether Escape and a press on the scrim cancel (`false` makes it dismiss-proof).
    pub dismissable: bool,
    /// AccessKit role (`Dialog` or `AlertDialog`).
    pub role: accesskit::Role,
    /// Whether a control inside asks for the focus on open (then the dialog itself does not take it).
    pub child_focus: bool,
}

/// What one pass of a dialog produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogOutcome<R> {
    /// What the content returned.
    pub inner: R,
    /// Escape or a scrim press asked to cancel.
    pub cancelled: bool,
}

/// Whether a cancel request counts: only dismissable dialogs react.
pub(super) fn get_cancelled(dismissable: bool, escape: bool, scrim: bool) -> bool {
    dismissable && (escape || scrim)
}

/// Whether the dialog was not shown on the previous pass (it just opened); records this pass.
pub(super) fn mark_shown(ctx: &Context, key: Id) -> bool {
    let now = ctx.cumulative_pass_nr();
    let previous = ctx.data(|d| d.get_temp::<u64>(key));
    ctx.data_mut(|d| d.insert_temp(key, now));
    previous.is_none_or(|p| now > p + 1)
}

/// The ids of the enabled focusable widgets of a layer, in the order they were added.
fn get_focusables(ctx: &Context, layer: LayerId, skip: Id) -> Vec<Id> {
    ctx.viewport(|v| {
        v.this_pass
            .widgets
            .get_layer(layer)
            .filter(|w| w.enabled && w.sense.is_focusable() && w.id != skip)
            .map(|w| w.id)
            .collect()
    })
}

/// Keeps Tab and Shift+Tab inside `layer`, wrapping at both ends (egui would walk out of the dialog).
pub(super) fn trap_focus(ctx: &Context, layer: LayerId, container: Id) {
    let ids = get_focusables(ctx, layer, container);
    let focused = ctx.memory(|m| m.focused());
    let current = focused.and_then(|f| ids.iter().position(|&i| i == f));
    // Focus outside the dialog's controls (on the dialog itself) is left to egui
    let Some(current) = current else {
        return;
    };
    // Tab events must reach this code instead of moving the focus
    ctx.memory_mut(|m| {
        m.set_focus_lock_filter(
            ids[current],
            EventFilter {
                tab: true,
                ..EventFilter::default()
            },
        );
    });
    let forward = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
    let backward = ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab));
    // Move to the neighbour with wrap
    if let Some(next) = logic::get_trap_target(ids.len(), current, forward, backward) {
        ctx.memory_mut(|m| m.request_focus(ids[next]));
    }
}

/// Moves focus onto the dialog when it just opened and no control inside took it.
pub(super) fn focus_on_open(ctx: &Context, layer: LayerId, container: Id, opened: bool) {
    let focused = ctx.memory(|m| m.focused());
    let inside = focused.is_some_and(|f| get_focusables(ctx, layer, container).contains(&f));
    // A child that asked for the focus keeps it; otherwise the dialog itself takes it
    if opened && !inside {
        ctx.memory_mut(|m| m.request_focus(container));
    }
}

/// Whether the dialog itself should take the focus: freshly opened and no child asked for it.
pub(super) fn is_focus_wanted(opened: bool, child_focus: bool) -> bool {
    opened && !child_focus
}

/// How the card of a modal looks: the room between its border and its content, its border colour and its shadow.
pub(super) struct CardLook {
    /// Inner margin of the card's frame.
    pub margin: Margin,
    /// Colour of the 1 px border.
    pub border: Color32,
    /// The shadow under the card.
    pub shadow: Shadow,
}

/// Draws a modal dialog on a scrim.
pub fn dialog<R>(
    ctx: &Context,
    theme: &Theme,
    spec: &DialogSpec<'_>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> DialogOutcome<R> {
    // A dialog has 20 px of room all round, the plain border and no shadow
    let look = CardLook {
        margin: Margin::same(SPACE_20 as i8),
        border: theme.palette().border,
        shadow: Shadow::NONE,
    };
    show_modal(ctx, theme, spec, &look, add_contents)
}

/// Draws a modal card of `look` on a scrim: focus moves in on open, Tab stays inside, Escape and a scrim press cancel when
/// allowed.
pub(super) fn show_modal<R>(
    ctx: &Context,
    theme: &Theme,
    spec: &DialogSpec<'_>,
    look: &CardLook,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> DialogOutcome<R> {
    // The card is an elevated surface with a border and the large radius, drawn over the theme's scrim
    let p = theme.palette();
    let opened = mark_shown(ctx, Id::unique((spec.id, "shown")));
    let frame = Frame::new()
        .fill(p.bg_elevated)
        .stroke(Stroke::new(1.0, look.border))
        .corner_radius(RADIUS_LG)
        .shadow(look.shadow)
        .inner_margin(look.margin);
    let shown = Modal::new(Id::unique(spec.id))
        .frame(frame)
        .backdrop_color(p.scrim)
        .show(ctx, |ui| {
            ui.set_width(spec.width);
            // The content sits in a focusable container that carries the dialog role and name
            let container =
                ui.scope_builder(UiBuilder::new().sense(Sense::focusable_noninteractive()), |ui| {
                    a11y::describe_ui(ui, spec.role, spec.title, spec.id);
                    add_contents(ui)
                });
            (container.inner, container.response.id)
        });
    let (inner, container) = shown.inner;
    let layer = shown.response.layer_id;
    // Focus moves in on open, Tab stays inside, Escape and a scrim press cancel when allowed
    focus_on_open(ctx, layer, container, is_focus_wanted(opened, spec.child_focus));
    trap_focus(ctx, layer, container);
    let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    DialogOutcome {
        inner,
        cancelled: get_cancelled(spec.dismissable, escape, shown.backdrop_response.clicked()),
    }
}

/// Draws the content of a dedicated dialog window: it fills the window; focus, Escape and Tab behave like a modal.
pub fn window_frame<R>(
    ui: &mut Ui,
    id: &str,
    title: &str,
    dismissable: bool,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> DialogOutcome<R> {
    // Same surface as a modal, minus the scrim: the window is the dialog
    let ctx = ui.ctx().clone();
    let opened = mark_shown(&ctx, Id::unique((id, "shown")));
    let container = ui.scope_builder(UiBuilder::new().sense(Sense::focusable_noninteractive()), |ui| {
        a11y::describe_ui(ui, accesskit::Role::Dialog, title, id);
        add_contents(ui)
    });
    let layer = ui.layer_id();
    focus_on_open(&ctx, layer, container.response.id, opened);
    trap_focus(&ctx, layer, container.response.id);
    let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    DialogOutcome {
        inner: container.inner,
        cancelled: get_cancelled(dismissable, escape, false),
    }
}

/// The severity of a message dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// Information.
    Info,
    /// A warning.
    Warning,
    /// An error.
    Error,
}

/// A button of a message dialog.
#[derive(Debug, Clone, Copy)]
pub struct DialogButton<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Visible text and accessible name.
    pub label: &'a str,
    /// Drawn as the main action.
    pub primary: bool,
}

/// A ready-made message dialog.
#[derive(Debug, Clone, Copy)]
pub struct MessageDialogSpec<'a> {
    /// Stable `s-…` id.
    pub id: &'a str,
    /// Title (the dialog's accessible name).
    pub title: &'a str,
    /// The message.
    pub message: &'a str,
    /// Severity (picks the glyph).
    pub kind: MessageKind,
    /// The buttons, left to right.
    pub buttons: &'a [DialogButton<'a>],
    /// The button Enter presses (it takes the focus on open).
    pub default: usize,
    /// The button Escape and a scrim press report; `None` makes the dialog dismiss-proof.
    pub cancel: Option<usize>,
}

/// The status kind of a message kind.
fn get_status_kind(kind: MessageKind) -> StatusKind {
    // One glyph per severity
    match kind {
        MessageKind::Info => StatusKind::Info,
        MessageKind::Warning => StatusKind::Warning,
        MessageKind::Error => StatusKind::Error,
    }
}

/// The look of a dialog button.
fn get_button_variant(primary: bool) -> ButtonVariant {
    // The main action stands out
    if primary {
        ButtonVariant::Default
    } else {
        ButtonVariant::Picker
    }
}

/// Draws the message and the button row; returns the clicked button.
fn message_body(ui: &mut Ui, theme: &Theme, spec: &MessageDialogSpec<'_>, opened: bool) -> Option<usize> {
    // Head: severity glyph and title; then the message and the button row
    ui.horizontal(|ui| {
        let icon_id = format!("{}-icon", spec.id);
        status_icon(ui, theme, &icon_id, get_status_kind(spec.kind), spec.title);
        ui.heading(spec.title);
    });
    ui.add_space(SPACE_8);
    ui.label(spec.message);
    ui.add_space(SPACE_20);
    ui.horizontal(|ui| {
        spec.buttons
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let r = button(
                    ui,
                    theme,
                    b.id,
                    b.label,
                    get_button_variant(b.primary),
                    false,
                    true,
                );
                focus_default(&r, is_default_to_focus(opened, i, spec.default));
                r
            })
            .collect::<Vec<_>>()
            .iter()
            .position(egui::Response::clicked)
    })
    .inner
}

/// Whether button `index` is the default one of a freshly opened dialog.
fn is_default_to_focus(opened: bool, index: usize, default: usize) -> bool {
    opened && index == default
}

/// Gives the default button the focus when the dialog just opened.
fn focus_default(response: &egui::Response, wanted: bool) {
    // Only the default button of a freshly opened dialog asks
    if wanted {
        response.request_focus();
    }
}

/// Draws a message dialog and returns the index of the button pressed this frame (click, Enter on the default,
/// Escape or a scrim press on the cancel button).
pub fn message_dialog(ctx: &Context, theme: &Theme, spec: &MessageDialogSpec<'_>) -> Option<usize> {
    let opened = mark_shown(ctx, Id::unique((spec.id, "message-shown")));
    let dialog_spec = DialogSpec {
        id: spec.id,
        title: spec.title,
        width: 380.0,
        dismissable: spec.cancel.is_some(),
        role: accesskit::Role::AlertDialog,
        child_focus: true,
    };
    let outcome = dialog(ctx, theme, &dialog_spec, |ui| {
        message_body(ui, theme, spec, opened)
    });
    // A cancel request reports the cancel button
    outcome.inner.or(spec.cancel.filter(|_| outcome.cancelled))
}
