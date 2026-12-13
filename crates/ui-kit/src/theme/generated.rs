//! @generated from `docs/design/v2/sharex-design.html` by `theme::generator`. Do not edit by hand:
//! regenerate with `SX_UPDATE_THEME=1 cargo test -p sx-ui-kit generated_theme`.

use egui::Color32;

/// `--sx-duration-base`: `180ms`.
pub const DURATION_BASE: f32 = 0.18;
/// `--sx-duration-fast`: `120ms`.
pub const DURATION_FAST: f32 = 0.12;
/// `--sx-duration-slow`: `240ms`.
pub const DURATION_SLOW: f32 = 0.24;
/// `--sx-h-lg`: `40px`.
pub const H_LG: f32 = 40.0;
/// `--sx-h-md`: `34px`.
pub const H_MD: f32 = 34.0;
/// `--sx-h-sm`: `28px`.
pub const H_SM: f32 = 28.0;
/// `--sx-icon-hero`: `40px`.
pub const ICON_HERO: f32 = 40.0;
/// `--sx-icon-lg`: `18px`.
pub const ICON_LG: f32 = 18.0;
/// `--sx-icon-md`: `16px`.
pub const ICON_MD: f32 = 16.0;
/// `--sx-icon-sm`: `14px`.
pub const ICON_SM: f32 = 14.0;
/// `--sx-icon-stroke`: `1.75`.
pub const ICON_STROKE: f32 = 1.75;
/// `--sx-icon-xl`: `20px`.
pub const ICON_XL: f32 = 20.0;
/// `--sx-icon-xs`: `12px`.
pub const ICON_XS: f32 = 12.0;
/// `--sx-icon-xxl`: `24px`.
pub const ICON_XXL: f32 = 24.0;
/// `--sx-nav-item-h`: `36px`.
pub const NAV_ITEM_H: f32 = 36.0;
/// `--sx-radius-lg`: `12px`.
pub const RADIUS_LG: f32 = 12.0;
/// `--sx-radius-md`: `8px`.
pub const RADIUS_MD: f32 = 8.0;
/// `--sx-radius-pill`: `999px`.
pub const RADIUS_PILL: f32 = 999.0;
/// `--sx-radius-sm`: `6px`.
pub const RADIUS_SM: f32 = 6.0;
/// `--sx-radius-xl`: `16px`.
pub const RADIUS_XL: f32 = 16.0;
/// `--sx-radius-xs`: `3px`.
pub const RADIUS_XS: f32 = 3.0;
/// `--sx-settings-nav-w`: `240px`.
pub const SETTINGS_NAV_W: f32 = 240.0;
/// `--sx-sidebar-w`: `282px`.
pub const SIDEBAR_W: f32 = 282.0;
/// `--sx-space-0`: `0px`.
pub const SPACE_0: f32 = 0.0;
/// `--sx-space-10`: `10px`.
pub const SPACE_10: f32 = 10.0;
/// `--sx-space-12`: `12px`.
pub const SPACE_12: f32 = 12.0;
/// `--sx-space-16`: `16px`.
pub const SPACE_16: f32 = 16.0;
/// `--sx-space-2`: `2px`.
pub const SPACE_2: f32 = 2.0;
/// `--sx-space-20`: `20px`.
pub const SPACE_20: f32 = 20.0;
/// `--sx-space-24`: `24px`.
pub const SPACE_24: f32 = 24.0;
/// `--sx-space-32`: `32px`.
pub const SPACE_32: f32 = 32.0;
/// `--sx-space-4`: `4px`.
pub const SPACE_4: f32 = 4.0;
/// `--sx-space-40`: `40px`.
pub const SPACE_40: f32 = 40.0;
/// `--sx-space-6`: `6px`.
pub const SPACE_6: f32 = 6.0;
/// `--sx-space-8`: `8px`.
pub const SPACE_8: f32 = 8.0;
/// `--sx-tile`: `44px`.
pub const TILE: f32 = 44.0;
/// `--sx-titlebar-h`: `38px`.
pub const TITLEBAR_H: f32 = 38.0;
/// `--sx-toolbar-button`: `36px`.
pub const TOOLBAR_BUTTON: f32 = 36.0;
/// `--sx-weight-bold`: `700`.
pub const WEIGHT_BOLD: f32 = 700.0;
/// `--sx-weight-medium`: `500`.
pub const WEIGHT_MEDIUM: f32 = 500.0;
/// `--sx-weight-regular`: `400`.
pub const WEIGHT_REGULAR: f32 = 400.0;
/// `--sx-weight-semibold`: `600`.
pub const WEIGHT_SEMIBOLD: f32 = 600.0;

/// One step of the type scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextToken {
    /// Token name, e.g. `body-lg`.
    pub name: &'static str,
    /// Font size in points.
    pub size: f32,
    /// Line height in points.
    pub line: f32,
    /// CSS weight (400, 500, 600, 700).
    pub weight: u16,
    /// Letter spacing in em.
    pub tracking: f32,
}

/// Every text style of the design system.
pub const TEXT_TOKENS: &[TextToken] = &[
    TextToken { name: "body-lg", size: 14.0, line: 20.0, weight: 400, tracking: 0.0 },
    TextToken { name: "body", size: 13.0, line: 18.0, weight: 400, tracking: 0.0 },
    TextToken { name: "caption", size: 11.0, line: 14.0, weight: 500, tracking: 0.02 },
    TextToken { name: "display", size: 30.0, line: 36.0, weight: 700, tracking: -0.02 },
    TextToken { name: "heading", size: 15.0, line: 20.0, weight: 600, tracking: -0.005 },
    TextToken { name: "headline", size: 22.0, line: 28.0, weight: 600, tracking: -0.015 },
    TextToken { name: "label", size: 13.0, line: 18.0, weight: 500, tracking: 0.0 },
    TextToken { name: "mono", size: 12.0, line: 18.0, weight: 400, tracking: 0.0 },
    TextToken { name: "small", size: 12.0, line: 16.0, weight: 400, tracking: 0.0 },
    TextToken { name: "title", size: 18.0, line: 24.0, weight: 600, tracking: -0.01 },
];

/// `--sx-accent` of the design file.
pub const ACCENT_DEFAULT: Color32 = Color32::from_rgb(9, 170, 255);
/// `--sx-accent-end` of the design file.
pub const ACCENT_END_DEFAULT: Color32 = Color32::from_rgb(8, 153, 230);
/// `--sx-accent-fg` of the design file.
pub const ACCENT_FG_DEFAULT: Color32 = Color32::from_rgb(18, 24, 31);
/// Share of the accent in `--sx-accent-hover`.
pub const ACCENT_HOVER_PERCENT: u32 = 88;
/// Share of the accent in `--sx-accent-subtle`.
pub const ACCENT_SUBTLE_PERCENT: u32 = 15;
/// Share of the accent in `--sx-accent-subtle-hover`.
pub const ACCENT_SUBTLE_HOVER_PERCENT: u32 = 24;
/// Share of the accent in `--sx-accent-border`.
pub const ACCENT_BORDER_PERCENT: u32 = 55;

/// One drop shadow (`--sx-shadow-*`): offset, blur radius and spread in points. The spread can be negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowToken {
    /// Horizontal offset.
    pub dx: f32,
    /// Vertical offset.
    pub dy: f32,
    /// Blur radius.
    pub blur: f32,
    /// Spread; negative shrinks the shadow.
    pub spread: f32,
    /// Colour with its alpha.
    pub color: Color32,
}

/// The four elevations of a theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadows {
    /// `--sx-shadow-xs`.
    pub xs: ShadowToken,
    /// `--sx-shadow-sm`.
    pub sm: ShadowToken,
    /// `--sx-shadow-md`.
    pub md: ShadowToken,
    /// `--sx-shadow-lg`.
    pub lg: ShadowToken,
}

/// The dark shadows.
pub const DARK_SHADOWS: Shadows = Shadows {
    xs: ShadowToken { dx: 0.0, dy: 1.0, blur: 2.0, spread: 0.0, color: Color32::from_rgba_premultiplied(0, 0, 0, 71) },
    sm: ShadowToken { dx: 0.0, dy: 2.0, blur: 8.0, spread: 0.0, color: Color32::from_rgba_premultiplied(0, 0, 0, 87) },
    md: ShadowToken { dx: 0.0, dy: 8.0, blur: 24.0, spread: -4.0, color: Color32::from_rgba_premultiplied(0, 0, 0, 128) },
    lg: ShadowToken { dx: 0.0, dy: 18.0, blur: 48.0, spread: -8.0, color: Color32::from_rgba_premultiplied(0, 0, 0, 153) },
};

/// The light shadows.
pub const LIGHT_SHADOWS: Shadows = Shadows {
    xs: ShadowToken { dx: 0.0, dy: 1.0, blur: 2.0, spread: 0.0, color: Color32::from_rgba_premultiplied(2, 2, 3, 20) },
    sm: ShadowToken { dx: 0.0, dy: 2.0, blur: 8.0, spread: 0.0, color: Color32::from_rgba_premultiplied(2, 2, 4, 26) },
    md: ShadowToken { dx: 0.0, dy: 8.0, blur: 24.0, spread: -6.0, color: Color32::from_rgba_premultiplied(3, 4, 6, 41) },
    lg: ShadowToken { dx: 0.0, dy: 18.0, blur: 48.0, spread: -10.0, color: Color32::from_rgba_premultiplied(4, 5, 9, 56) },
};

/// Every `--sx-color-*` token of one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// `--sx-color-bg-app`.
    pub bg_app: Color32,
    /// `--sx-color-bg-card`.
    pub bg_card: Color32,
    /// `--sx-color-bg-elevated`.
    pub bg_elevated: Color32,
    /// `--sx-color-bg-inset`.
    pub bg_inset: Color32,
    /// `--sx-color-bg-panel`.
    pub bg_panel: Color32,
    /// `--sx-color-bg-toolbar`.
    pub bg_toolbar: Color32,
    /// `--sx-color-border`.
    pub border: Color32,
    /// `--sx-color-border-strong`.
    pub border_strong: Color32,
    /// `--sx-color-checker-a`.
    pub checker_a: Color32,
    /// `--sx-color-checker-b`.
    pub checker_b: Color32,
    /// `--sx-color-control-bg`.
    pub control_bg: Color32,
    /// `--sx-color-control-border`.
    pub control_border: Color32,
    /// `--sx-color-control-border-hover`.
    pub control_border_hover: Color32,
    /// `--sx-color-control-disabled`.
    pub control_disabled: Color32,
    /// `--sx-color-control-hover`.
    pub control_hover: Color32,
    /// `--sx-color-control-pressed`.
    pub control_pressed: Color32,
    /// `--sx-color-error`.
    pub error: Color32,
    /// `--sx-color-info`.
    pub info: Color32,
    /// `--sx-color-scrim`.
    pub scrim: Color32,
    /// `--sx-color-scrim-soft`.
    pub scrim_soft: Color32,
    /// `--sx-color-separator`.
    pub separator: Color32,
    /// `--sx-color-success`.
    pub success: Color32,
    /// `--sx-color-task-cancel`.
    pub task_cancel: Color32,
    /// `--sx-color-task-continue`.
    pub task_continue: Color32,
    /// `--sx-color-text`.
    pub text: Color32,
    /// `--sx-color-text-disabled`.
    pub text_disabled: Color32,
    /// `--sx-color-text-link`.
    pub text_link: Color32,
    /// `--sx-color-text-secondary`.
    pub text_secondary: Color32,
    /// `--sx-color-text-tertiary`.
    pub text_tertiary: Color32,
    /// `--sx-color-warning`.
    pub warning: Color32,
}

/// The dark palette.
pub const DARK: Palette = Palette {
    bg_app: Color32::from_rgb(19, 20, 23),
    bg_card: Color32::from_rgb(31, 32, 37),
    bg_elevated: Color32::from_rgb(38, 39, 45),
    bg_inset: Color32::from_rgb(16, 17, 20),
    bg_panel: Color32::from_rgb(25, 26, 30),
    bg_toolbar: Color32::from_rgb(22, 23, 26),
    border: Color32::from_rgb(42, 43, 50),
    border_strong: Color32::from_rgb(64, 66, 76),
    checker_a: Color32::from_rgb(27, 28, 32),
    checker_b: Color32::from_rgb(36, 37, 42),
    control_bg: Color32::from_rgb(36, 37, 43),
    control_border: Color32::from_rgb(52, 53, 61),
    control_border_hover: Color32::from_rgb(74, 76, 86),
    control_disabled: Color32::from_rgb(28, 29, 33),
    control_hover: Color32::from_rgb(45, 46, 53),
    control_pressed: Color32::from_rgb(54, 55, 64),
    error: Color32::from_rgb(242, 116, 116),
    info: Color32::from_rgb(91, 196, 255),
    scrim: Color32::from_rgba_premultiplied(4, 4, 6, 117),
    scrim_soft: Color32::from_rgba_premultiplied(2, 2, 2, 51),
    separator: Color32::from_rgb(42, 43, 50),
    success: Color32::from_rgb(76, 195, 138),
    task_cancel: Color32::from_rgb(220, 38, 38),
    task_continue: Color32::from_rgb(16, 185, 129),
    text: Color32::from_rgb(236, 237, 240),
    text_disabled: Color32::from_rgb(87, 90, 100),
    text_link: Color32::from_rgb(91, 196, 255),
    text_secondary: Color32::from_rgb(167, 170, 179),
    text_tertiary: Color32::from_rgb(122, 125, 136),
    warning: Color32::from_rgb(242, 178, 64),
};

/// The light palette.
pub const LIGHT: Palette = Palette {
    bg_app: Color32::from_rgb(242, 243, 246),
    bg_card: Color32::from_rgb(255, 255, 255),
    bg_elevated: Color32::from_rgb(255, 255, 255),
    bg_inset: Color32::from_rgb(236, 238, 242),
    bg_panel: Color32::from_rgb(250, 250, 252),
    bg_toolbar: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(227, 229, 234),
    border_strong: Color32::from_rgb(201, 205, 214),
    checker_a: Color32::from_rgb(255, 255, 255),
    checker_b: Color32::from_rgb(231, 233, 238),
    control_bg: Color32::from_rgb(255, 255, 255),
    control_border: Color32::from_rgb(213, 216, 223),
    control_border_hover: Color32::from_rgb(185, 189, 200),
    control_disabled: Color32::from_rgb(241, 242, 245),
    control_hover: Color32::from_rgb(240, 241, 245),
    control_pressed: Color32::from_rgb(229, 231, 236),
    error: Color32::from_rgb(210, 64, 63),
    info: Color32::from_rgb(8, 102, 166),
    scrim: Color32::from_rgba_premultiplied(6, 7, 9, 77),
    scrim_soft: Color32::from_rgba_premultiplied(2, 3, 4, 31),
    separator: Color32::from_rgb(232, 234, 238),
    success: Color32::from_rgb(23, 122, 75),
    task_cancel: Color32::from_rgb(220, 38, 38),
    task_continue: Color32::from_rgb(16, 185, 129),
    text: Color32::from_rgb(23, 24, 28),
    text_disabled: Color32::from_rgb(179, 182, 191),
    text_link: Color32::from_rgb(8, 102, 166),
    text_secondary: Color32::from_rgb(87, 91, 103),
    text_tertiary: Color32::from_rgb(130, 134, 146),
    warning: Color32::from_rgb(143, 90, 0),
};

