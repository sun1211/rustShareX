//! Dialogs: the modal `dialog` on a scrim and the whole-window `window_frame`; confirmations are `confirm_dialog` (`confirm.rs`).
//! A dialog moves focus in when it opens, keeps Tab inside, cancels on Escape or a press on the scrim (unless it is
//! dismiss-proof) and never lets a press inside it count as a scrim press.

use super::logic;
use crate::a11y;
use crate::theme::Theme;
use crate::theme::generated::{RADIUS_LG, SPACE_12};
use egui::{
    Color32, Context, EventFilter, Frame, Id, Key, LayerId, Margin, Modal, Modifiers, Sense, Shadow, Stroke,
    Ui, UiBuilder, accesskit,
};

/// The 1 px border of the card and of the popup.
const BORDER: f32 = 1.0;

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

/// Draws a modal `.popup` on a scrim (`sharex-design.html:424`): the same surface as a menu or a tooltip card, with 12 px of room
/// all round, the strong border and the medium shadow; the larger `.overlay-card` is `overlay_card`.
pub fn popup_dialog<R>(
    ctx: &Context,
    theme: &Theme,
    spec: &DialogSpec<'_>,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> DialogOutcome<R> {
    // A popup is padded 12 px, has the strong border and `--sx-shadow-md`
    let look = CardLook {
        margin: Margin::same(SPACE_12 as i8),
        border: theme.palette().border_strong,
        shadow: crate::shadow::get_frame_shadow(crate::shadow::get_shadow_token(
            theme,
            crate::shadow::Elevation::Md,
        )),
    };
    // The design is `box-sizing: border-box`: the width is the outer one, so the padding and the two borders come off it
    let inner = DialogSpec {
        width: spec.width - 2.0 * SPACE_12 - 2.0 * BORDER,
        ..*spec
    };
    show_modal(ctx, theme, &inner, &look, add_contents)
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
    // The dialog's node carries the card's rectangle, so a picture can be cropped to the card
    a11y::set_bounds(ctx, container, shown.response.rect);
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
