//! Elevation shadows of the design: `--sx-shadow-xs|sm|md|lg` (`sharex-design.html:139-142`, `:177-180`).
//!
//! egui's own `Shadow` has an unsigned spread, but the medium and large shadows have a negative one
//! (`0 8px 24px -4px`), so the shape is built here from the generated tokens.

use crate::theme::Theme;
use crate::theme::generated::{DARK_SHADOWS, LIGHT_SHADOWS, ShadowToken, Shadows};
use egui::epaint::RectShape;
use egui::{CornerRadius, Painter, Rect, Shadow, Vec2};

/// Which of the four shadows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    /// `--sx-shadow-xs`: a slider thumb, the selected segment.
    Xs,
    /// `--sx-shadow-sm`.
    Sm,
    /// `--sx-shadow-md`: menus and pop-ups.
    Md,
    /// `--sx-shadow-lg`: dialogs.
    Lg,
}

/// The token of `level` in the theme's mode.
pub fn get_shadow_token(theme: &Theme, level: Elevation) -> ShadowToken {
    // The dark and the light theme have their own shadow values
    let set: &Shadows = if theme.is_dark() {
        &DARK_SHADOWS
    } else {
        &LIGHT_SHADOWS
    };
    // One field per level
    match level {
        Elevation::Xs => set.xs,
        Elevation::Sm => set.sm,
        Elevation::Md => set.md,
        Elevation::Lg => set.lg,
    }
}

/// The shape of the shadow `token` casts under a box of `rect` with the corner `radius`: the box moved by the offset and grown
/// by the spread (shrunk when it is negative), blurred over the blur radius.
pub fn get_shadow_shape(token: ShadowToken, rect: Rect, radius: f32) -> RectShape {
    let grown = rect.translate(Vec2::new(token.dx, token.dy)).expand(token.spread);
    // CSS rounds the shadow by the radius plus the spread, never below square
    let corner = (radius + token.spread).max(0.0).round().clamp(0.0, 255.0) as u8;
    RectShape::filled(grown, CornerRadius::same(corner), token.color).with_blur_width(token.blur)
}

/// The shadow of `token` as an egui frame shadow. egui's spread is unsigned, so a negative CSS spread is folded into the blur:
/// the shadow reaches `blur + spread` past the box (`0 18px 48px -8px` reaches 40 px), and a positive spread is kept.
pub fn get_frame_shadow(token: ShadowToken) -> Shadow {
    // The reach past the box, which a negative spread shortens; egui's fields are small integers
    let reach = (token.blur + token.spread.min(0.0))
        .max(0.0)
        .round()
        .clamp(0.0, 255.0) as u8;
    let grow = token.spread.max(0.0).round().clamp(0.0, 255.0) as u8;
    Shadow {
        offset: [token.dx.round() as i8, token.dy.round() as i8],
        blur: reach,
        spread: grow,
        color: token.color,
    }
}

/// Paints the shadow of `level` behind a box; call it before the box itself.
pub fn render_shadow(painter: &Painter, theme: &Theme, level: Elevation, rect: Rect, radius: f32) {
    painter.add(get_shadow_shape(get_shadow_token(theme, level), rect, radius));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::theme::{Accent, Mode};
    use egui::Pos2;

    /// Covers: [F-SHADOW] `--sx-shadow-md: 0 8px 24px -4px`: the shadow is the box moved 8 down, shrunk by 4 on every side and
    /// blurred over 24, with the radius reduced by the spread.
    #[test]
    fn a_negative_spread_shrinks_the_shadow() {
        // The medium shadow on a 100 px box with an 8 px radius
        // The shape is the box moved down by 8 and shrunk by the 4 px spread
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        let rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 100.0));
        let shape = get_shadow_shape(get_shadow_token(&theme, Elevation::Md), rect, 8.0);
        assert_eq!(
            shape.rect,
            Rect::from_min_max(Pos2::new(4.0, 12.0), Pos2::new(96.0, 104.0))
        );
        assert_eq!(shape.blur_width, 24.0);
        assert_eq!(shape.corner_radius, CornerRadius::same(4));
    }

    /// Covers: [F-SHADOW] egui's frame shadow cannot shrink, so `0 18px 48px -8px` becomes a 40 px blur at the same offset: the
    /// shadow reaches 40 px past the card either way (48 - 8), and keeps the token's colour.
    #[test]
    fn a_frame_shadow_keeps_the_visible_extent() {
        let theme = Theme::new(Mode::Dark, Accent::default_accent());
        let token = get_shadow_token(&theme, Elevation::Lg);
        let shadow = get_frame_shadow(token);
        assert_eq!((shadow.offset, shadow.blur, shadow.spread), ([0, 18], 40, 0));
        assert_eq!(shadow.color, token.color);
        // A shadow without a negative spread keeps its blur: `0 2px 8px` stays 8
        let sm = get_frame_shadow(get_shadow_token(&theme, Elevation::Sm));
        assert_eq!((sm.offset, sm.blur), ([0, 2], 8));
    }

    /// Covers: [F-SHADOW] the light theme has lighter shadows than the dark one (`rgba(20,24,40,.16)` against `rgba(0,0,0,.50)`).
    #[test]
    fn the_light_theme_uses_its_own_shadows() {
        let dark = get_shadow_token(&Theme::new(Mode::Dark, Accent::default_accent()), Elevation::Md);
        let light = get_shadow_token(&Theme::new(Mode::Light, Accent::default_accent()), Elevation::Md);
        assert!(light.color.a() < dark.color.a(), "{light:?} vs {dark:?}");
        assert_eq!(light.spread, -6.0);
    }
}
