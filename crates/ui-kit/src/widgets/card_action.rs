//! The card whose heading carries an action slot (Electron `CardAction` / `CardActionSlot`).
//!
//! Original: none (a design-kit surface). Ported from: `$TS packages/ui-dom/src/settings/kit/card-action.tsx`. The Electron kit
//! leaves an empty slot at the right end of a settings card's heading and lets the editor inside the card portal its button
//! into it. Immediate-mode egui has no portal, so the caller hands the slot's drawing as a closure: the heading is laid out
//! first, with the title (and an accent icon) on the left and `action` on the right, then `body` fills the card.

use crate::a11y;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::ICON_LG;

/// The line height of a card heading.
const HEADING_LINE: f32 = 20.0;
/// The margin under a card heading.
const HEADING_MARGIN: f32 = 2.0;
/// The height of a heading row that carries an action: a small button (`IconButton size="sm"`).
const ACTION_ROW: f32 = crate::theme::generated::H_SM;
use egui::{Align, InnerResponse, Layout, RichText, Sense, TextStyle, Ui, WidgetInfo, WidgetText, accesskit};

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

/// The title of a plain card (`.card-h`: 15 px, 600, a 20 px line, 2 px of margin under it before the card's own 12 px gap).
pub fn card_heading(ui: &mut Ui, theme: &Theme, title: &str) -> egui::Response {
    let heading = ui.add(egui::Label::new(
        RichText::new(title)
            .size(15.0)
            .family(crate::fonts::weight_family(600))
            .color(theme.palette().text)
            .line_height(Some(HEADING_LINE)),
    ));
    heading.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, title));
    // The margin under the heading comes before the card's gap to the first row
    ui.add_space(HEADING_MARGIN);
    heading
}

/// The title of a plain card with an action at the right end of its row (the slot `CardActionSlot` leaves in `card-action.tsx`): the
/// row is as high as the action needs, the title is centred on it, and what follows still starts 2 px under the row.
pub fn card_heading_action<R>(
    ui: &mut Ui,
    theme: &Theme,
    title: &str,
    action: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    // The row is as high as the small button of the slot, whatever height the window's style gives a control, so the title and the
    // action share a middle line (the style's own height would make the row 34 px)
    let row = ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = ACTION_ROW;
        ui.horizontal(|ui| {
            let heading = ui.add(egui::Label::new(
                RichText::new(title)
                    .size(15.0)
                    .family(crate::fonts::weight_family(600))
                    .color(theme.palette().text)
                    .line_height(Some(HEADING_LINE)),
            ));
            heading.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, title));
            // The action sits at the right end, centred on the row
            ui.with_layout(Layout::right_to_left(Align::Center), action).inner
        })
        .inner
    });
    // The margin under the heading comes before the card's gap to the first row
    ui.add_space(HEADING_MARGIN);
    row
}

/// A hint line (`.hint`: 12 px text in the tertiary colour on a 16 px line): a note in a card, the line under a control.
pub fn hint_label(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let ink = theme.palette().text_tertiary;
    let words = WidgetText::from(RichText::new(text).size(12.0).color(ink).line_height(Some(16.0)));
    let galley = words.into_galley(ui, Some(ui.wrap_mode()), ui.available_width(), TextStyle::Body);
    let (rect, response) = ui.allocate_exact_size(galley.size(), Sense::hover());
    // egui sets the glyphs on the bottom of their 16 px line, CSS in its middle: the glyphs are painted a pixel higher while the line
    // keeps its place in the layout (a move of the cursor would change the spacing round it)
    let lift = get_hint_lift(ui.layout().is_vertical());
    ui.painter().galley(rect.min - egui::vec2(0.0, lift), galley, ink);
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Label, true, text));
    response
}

/// How far a hint is lifted: in a row the space would move it sideways instead.
fn get_hint_lift(vertical: bool) -> f32 {
    // Only a column can take the pixel back
    if vertical { 1.0 } else { 0.0 }
}

/// The size of a caption's text (`.caption`).
const CAPTION_SIZE: f32 = 11.0;
/// Its line height.
const CAPTION_LINE: f32 = 14.0;
/// Its letter spacing (`.06em`).
const CAPTION_SPACING: f32 = CAPTION_SIZE * 0.06;

/// A section caption (`.caption`: 11 px, 600, uppercase, spaced, tertiary). The accessible name is the text as given; the
/// uppercase is only what is painted.
pub fn caption_label(ui: &mut Ui, theme: &Theme, text: &str) -> egui::Response {
    let ink = theme.palette().text_tertiary;
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_uppercase(),
        crate::fonts::font(CAPTION_SIZE, 600),
        ink,
    );
    // One section holds the whole caption
    job.sections.iter_mut().for_each(|s| {
        s.format.extra_letter_spacing = CAPTION_SPACING;
        s.format.line_height = Some(CAPTION_LINE);
    });
    let galley = ui.painter().layout_job(job);
    let size = egui::Vec2::new(galley.size().x, CAPTION_LINE);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().galley(rect.min, galley, ink);
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, text));
    response
}

/// Draws the accent icon of a heading, when it has one.
fn render_icon(ui: &mut Ui, theme: &Theme, icon: Option<Icon>) {
    // A heading without an icon starts with its title
    if let Some(icon) = icon {
        ui.add(icon.image(ICON_LG).tint(theme.accent.start));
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
        // The heading line is 20 px high (`.card-h { line-height: 20px }`); the row takes its height from the spacing set here
        let slot = ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = HEADING_LINE;
            ui.horizontal(|ui| {
                render_icon(ui, theme, spec.icon);
                let title = ui.label(
                    RichText::new(spec.title)
                        .size(15.0)
                        .family(crate::fonts::weight_family(600))
                        .color(text),
                );
                title.widget_info(|| WidgetInfo::labeled(accesskit::Role::Heading, true, spec.title));
                a11y::annotate(ui.ctx(), &title, spec.id);
                ui.with_layout(Layout::right_to_left(Align::Center), action).inner
            })
            .inner
        });
        // 2 px of margin under the heading, then the card gap (`.card-h { margin-bottom: 2px }`)
        ui.add_space(HEADING_MARGIN);
        (slot.inner, body(ui))
    })
}
