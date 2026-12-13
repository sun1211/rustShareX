//! The card whose heading carries an action slot (Electron `CardAction` / `CardActionSlot`).
//!
//! Original: none (a design-kit surface). Ported from: `$TS packages/ui-dom/src/settings/kit/card-action.tsx`. The Electron kit
//! leaves an empty slot at the right end of a settings card's heading and lets the editor inside the card portal its button
//! into it. Immediate-mode egui has no portal, so the caller hands the slot's drawing as a closure: the heading is laid out
//! first, with the title (and an accent icon) on the left and `action` on the right, then `body` fills the card.

use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::{ICON_MD, SPACE_8};
use egui::{Align, InnerResponse, Layout, RichText, Ui, WidgetInfo, accesskit};

/// The heading of an action card.
#[derive(Debug, Clone, Copy)]
pub struct CardActionSpec<'a> {
    /// Stable `s-…` id of the heading.
    pub id: &'a str,
    /// Visible heading text and accessible name.
    pub title: &'a str,
    /// Accent icon before the title, when the design gives the card one.
    pub icon: Option<Icon>,
}

/// Draws the accent icon of a heading, when it has one.
fn render_icon(ui: &mut Ui, theme: &Theme, icon: Option<Icon>) {
    // A heading without an icon starts with its title
    if let Some(icon) = icon {
        ui.add(icon.image(ICON_MD).tint(theme.accent.start));
    }
}

/// Draws a card with a heading (icon, title, then `action` at the right end) above `body`; returns what both returned.
pub fn card_action<A, B>(
    ui: &mut Ui,
    theme: &Theme,
    spec: &CardActionSpec<'_>,
    action: impl FnOnce(&mut Ui) -> A,
    body: impl FnOnce(&mut Ui) -> B,
) -> InnerResponse<(A, B)> {
    let text = theme.palette().text;
    super::card(ui, theme, |ui| {
        // The card spans the width the page gives it
        ui.set_width(ui.available_width());
        // Heading row: icon and title on the left, the action slot at the right
        let slot = ui.horizontal(|ui| {
            render_icon(ui, theme, spec.icon);
            let title = ui.label(
                RichText::new(spec.title)
                    .family(crate::fonts::weight_family(600))
                    .color(text),
            );
            title.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, spec.title));
            a11y::annotate(ui.ctx(), &title, spec.id);
            ui.with_layout(Layout::right_to_left(Align::Center), action).inner
        });
        ui.add_space(SPACE_8);
        (slot.inner, body(ui))
    })
}
