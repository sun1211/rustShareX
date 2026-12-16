//! Pieces the start screen and the About window share: the look of the brand panel of the two old windows (the accent glow, the
//! gradient mark) and the styled text line. Ported from: `$TS packages/ui-dom/src/theme/shell-styles.ts`
//! (`.sx-start-mark`, `.sx-about-mark`, the radial gradients of `.sx-start-hero` and `.sx-about-brand`).

use eframe::egui::{self, Color32, RichText, Ui};
use sx_ui_kit::a11y::{annotate, set_bounds};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;

/// The side of the glyph in a mark (`.sx-start-mark .ic { font-size: 16px }`).
const MARK_GLYPH: f32 = 16.0;

/// The accent glow of a brand panel: `radial-gradient(<radii> at 0% 0%, accent <strength>, transparent <reach>)`.
#[derive(Clone, Copy)]
pub(super) struct Glow {
    /// The two radii as shares of the panel's width and height.
    pub radii: (f32, f32),
    /// Where the glow has faded out, as a share of the radii.
    pub reach: f32,
    /// The accent's share at the corner.
    pub strength: f32,
}

/// A line of text with the size, weight, line height and tracking of a style of the design.
pub(super) fn styled(
    text: &str,
    size: f32,
    weight: u16,
    line: f32,
    tracking: f32,
    color: Color32,
) -> RichText {
    RichText::new(text)
        .size(size)
        .family(sx_ui_kit::fonts::weight_family(weight))
        .line_height(Some(line))
        .extra_letter_spacing(tracking)
        .color(color)
}

/// A brand panel's ground: the panel colour, the accent glow from the top-left corner and the 1 px line at its right edge.
pub(super) fn render_brand_ground(ui: &Ui, theme: &Theme, rect: egui::Rect, glow: Glow) {
    let p = theme.palette();
    ui.painter().rect_filled(rect, 0.0, p.bg_panel);
    // The glow fades from the accent in the corner to nothing
    ui.painter().add(sx_ui_kit::gradient::glow_mesh(
        rect,
        theme.accent.start,
        glow.radii,
        glow.reach,
        glow.strength,
    ));
    // The line at the right edge
    ui.painter().rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.right() - 1.0, rect.top()), rect.max),
        0.0,
        p.border,
    );
}

/// The product mark: the accent gradient in a rounded square (`side`, `radius`) with the share glyph; a named group with bounds.
pub(super) fn render_brand_mark(ui: &mut Ui, theme: &Theme, id: &str, side: f32, radius: f32) {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
    // The mark is a named group with its bounds; the tests and the readers find it by id
    annotate(ui.ctx(), &response, id);
    set_bounds(ui.ctx(), response.id, rect);
    // The accent gradient fills the rounded square, the share glyph sits in its middle in the accent's foreground
    ui.painter().add(sx_ui_kit::gradient::gradient_rect(
        ui.ctx(),
        rect,
        radius,
        theme.accent.start,
        theme.accent.end,
    ));
    let glyph = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(MARK_GLYPH));
    Icon::Share2
        .image(MARK_GLYPH)
        .tint(theme.accent.foreground)
        .paint_at(ui, glyph);
}
