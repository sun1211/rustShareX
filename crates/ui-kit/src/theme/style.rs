//! Mapping from tokens to `egui::Style`.

use super::generated::{self, TEXT_TOKENS, TextToken};
use super::{Palette, Theme};
use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Vec2};
use std::collections::BTreeMap;

/// The egui text style of a token name (`body-lg`, `caption`, …).
pub fn get_text_style(name: &str) -> TextStyle {
    TextStyle::Name(text_style_name(name).into())
}

/// Registry name of a token's text style, prefixed so it never clashes with egui's own.
pub fn text_style_name(name: &str) -> String {
    format!("sx-{name}")
}

/// The font family of a token: the monospace stack for `mono`, otherwise the UI face at the token's own weight
/// (`--sx-text-<name>-weight`).
fn get_family(token: &TextToken) -> FontFamily {
    // Only the `mono` token uses the code face
    match token.name {
        "mono" => FontFamily::Monospace,
        _ => crate::fonts::weight_family(token.weight),
    }
}

/// All text styles: egui's built-ins mapped onto tokens, plus one named style per token.
pub(crate) fn get_text_styles() -> BTreeMap<TextStyle, FontId> {
    let mut styles = BTreeMap::new();
    // One named style per design token
    for token in TEXT_TOKENS {
        styles.insert(
            get_text_style(token.name),
            FontId::new(token.size, get_family(token)),
        );
    }
    // egui's built-ins point at the closest design steps
    for (builtin, name) in [
        (TextStyle::Small, "small"),
        (TextStyle::Body, "body"),
        (TextStyle::Button, "label"),
        (TextStyle::Heading, "heading"),
        (TextStyle::Monospace, "mono"),
    ] {
        // A missing token leaves the built-in at egui's default
        if let Some(token) = TEXT_TOKENS.iter().find(|t| t.name == name) {
            styles.insert(builtin, FontId::new(token.size, get_family(token)));
        }
    }
    styles
}

/// The egui visuals of a theme.
pub(crate) fn get_visuals(theme: &Theme) -> egui::Visuals {
    let p: &Palette = theme.palette();
    // Start from egui's own dark or light set and override what the tokens define
    let mut v = get_base_visuals(theme.is_dark());
    let radius = CornerRadius::same(generated::RADIUS_SM as u8);
    // Panel, window and text colours come straight from the palette
    v.panel_fill = p.bg_panel;
    v.window_fill = p.bg_elevated;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.extreme_bg_color = p.bg_inset;
    v.faint_bg_color = p.bg_card;
    v.hyperlink_color = p.text_link;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.error;
    v.override_text_color = Some(p.text);
    // Selection follows the accent
    v.selection.bg_fill = theme.accent.subtle_hover;
    v.selection.stroke = Stroke::new(1.0, theme.accent.start);
    v.window_corner_radius = CornerRadius::same(generated::RADIUS_LG as u8);
    v.menu_corner_radius = radius;
    // One call per widget state: fill, border, text
    set_widget(
        &mut v.widgets.noninteractive,
        p.bg_card,
        p.separator,
        p.text_secondary,
        radius,
    );
    set_widget(
        &mut v.widgets.inactive,
        p.control_bg,
        p.control_border,
        p.text,
        radius,
    );
    set_widget(
        &mut v.widgets.hovered,
        p.control_hover,
        p.control_border_hover,
        p.text,
        radius,
    );
    set_widget(
        &mut v.widgets.active,
        p.control_pressed,
        p.control_border_hover,
        p.text,
        radius,
    );
    set_widget(
        &mut v.widgets.open,
        p.control_hover,
        p.control_border_hover,
        p.text,
        radius,
    );
    v
}

/// egui's dark or light visuals as the base.
fn get_base_visuals(dark: bool) -> egui::Visuals {
    // The two sets differ in shadows and defaults the tokens do not cover
    match dark {
        true => egui::Visuals::dark(),
        false => egui::Visuals::light(),
    }
}

/// Fills one widget state.
fn set_widget(
    w: &mut egui::style::WidgetVisuals,
    fill: Color32,
    border: Color32,
    text: Color32,
    radius: CornerRadius,
) {
    // Fill both the filled and the weak (button) background, then border, text and corners
    w.bg_fill = fill;
    w.weak_bg_fill = fill;
    w.bg_stroke = Stroke::new(1.0, border);
    w.fg_stroke = Stroke::new(1.0, text);
    w.corner_radius = radius;
}

/// Installs visuals, spacing and text styles.
pub(crate) fn apply(ctx: &egui::Context, theme: &Theme) {
    // Visuals first, then the text styles and spacing on every style (light and dark)
    ctx.set_visuals(get_visuals(theme));
    ctx.all_styles_mut(|style| {
        style.text_styles = get_text_styles();
        style.spacing.item_spacing = Vec2::splat(generated::SPACE_8);
        style.spacing.button_padding = Vec2::new(generated::SPACE_12, generated::SPACE_6);
        style.spacing.interact_size = Vec2::new(generated::H_MD, generated::H_MD);
        // The old windows are Chromium's: a scrolled list cuts a row at its edge without fading it (egui fades the edge by default)
        style.spacing.scroll.fade.strength = 0.0;
    });
}
