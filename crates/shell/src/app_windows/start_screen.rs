//! The start screen (S-SHELL-05): a welcome, language and look, then "Get started".
//!
//! Original: `StartupForm` / `StartScreenViewModel`. Ported from: `$TS packages/ui-dom/src/app-windows/start-screen.tsx`.
//! Every `if` and `match` arm in a drawing function is one `render_*` call; the rules are in [`super::model`].

use super::model::{StartupRow, accent_of, get_hero_note, get_startup_row};
use crate::host::{AppHost, HostOs};
use crate::intents::{Intent, Intents};
use crate::kinds::ViewportKind;
use crate::windows::{WindowContent, WindowCx};
use eframe::egui::{self, Color32, RichText, Ui, UiBuilder, accesskit};
use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::ReadView;
use sx_kernel::Request;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, set_bounds, set_label};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_LG, RADIUS_LG};
use sx_ui_kit::widgets::logic::{format_hex_color, parse_hex_color};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, SegmentSpec, SelectOption, SelectSpec, accent_swatch,
    button_trailing, color_input, field, form_row, icon_tile, segmented_fit, select, switch_row,
};

/// The design's preset accent colours.
pub const ACCENTS: [&str; 6] = ["#09AAFF", "#3E83F2", "#7C5CFF", "#10B981", "#F59E0B", "#EF4444"];

/// The languages of the original with their native and English names; `Automatic` is translated.
pub const LANGUAGES: [(&str, &str); 30] = [
    ("Automatic", ""),
    ("Arabic", "العربية (Arabic)"),
    ("Czech", "Čeština (Czech)"),
    ("Danish", "Dansk (Danish)"),
    ("Dutch", "Nederlands (Dutch)"),
    ("English", "English"),
    ("French", "Français (French)"),
    ("German", "Deutsch (German)"),
    ("Hebrew", "עִברִית (Hebrew)"),
    ("Hindi", "हिन्दी (Hindi)"),
    ("Hungarian", "Magyar (Hungarian)"),
    ("Indonesian", "Bahasa Indonesia (Indonesian)"),
    ("Italian", "Italiano (Italian)"),
    ("Japanese", "日本語 (Japanese)"),
    ("Korean", "한국어 (Korean)"),
    ("MexicanSpanish", "Español mexicano (Mexican Spanish)"),
    ("Persian", "فارسی (Persian)"),
    ("Polish", "Polski (Polish)"),
    ("Portuguese", "Português (Portuguese)"),
    ("PortugueseBrazil", "Português-Brasil (Portuguese-Brazil)"),
    ("Romanian", "Română (Romanian)"),
    ("Russian", "Русский (Russian)"),
    ("SimplifiedChinese", "简体中文 (Simplified Chinese)"),
    ("Spanish", "Español (Spanish)"),
    ("Swedish", "Svenska (Swedish)"),
    ("Thai", "ไทย (Thai)"),
    ("TraditionalChinese", "繁體中文 (Traditional Chinese)"),
    ("Turkish", "Türkçe (Turkish)"),
    ("Ukrainian", "Українська (Ukrainian)"),
    ("Vietnamese", "Tiếng Việt (Vietnamese)"),
];

/// The application setting each control writes (document paths).
pub mod path {
    /// `Language`.
    pub const LANGUAGE: &str = "Language";
    /// `ThemeOptions.Theme`.
    pub const THEME: &str = "ThemeOptions.Theme";
    /// `ThemeOptions.UseSystemTheme`.
    pub const FOLLOW_THEME: &str = "ThemeOptions.UseSystemTheme";
    /// `ThemeOptions.UseSystemAccentColor`.
    pub const FOLLOW_ACCENT: &str = "ThemeOptions.UseSystemAccentColor";
    /// `ThemeOptions.AccentColorHex`.
    pub const ACCENT: &str = "ThemeOptions.AccentColorHex";
}

/// What the user did in the window.
#[derive(Clone, Debug, PartialEq)]
pub enum StartAction {
    /// A setting changed.
    Set(&'static str, Value),
    /// The startup switch was flipped.
    Startup(bool),
    /// "Get started": close the window.
    GetStarted,
}

/// What one frame of the window reads.
pub struct StartDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The system the app runs on.
    pub os: HostOs,
    /// The startup switch.
    pub startup: StartupRow,
    /// The stored language (`Automatic`, `German`…).
    pub language: String,
    /// The stored theme (`Dark` or `Light`).
    pub theme_name: String,
    /// The theme follows the system.
    pub follow_theme: bool,
    /// The accent follows the system.
    pub follow_accent: bool,
    /// The stored accent as `#RRGGBB`.
    pub accent: String,
}

/// The share of the window the hero panel takes (`.sx-start-hero { width: 46% }`).
const HERO_SHARE: f32 = 0.46;
/// The padding of the hero panel: 40 px at the sides, 44 px above and below.
const HERO_PAD: egui::Vec2 = egui::vec2(40.0, 44.0);
/// The space between the blocks of the hero panel (`.sx-start-hero { gap: 20px }`).
const HERO_GAP: f32 = 20.0;
/// The side and the corner radius of the product mark (`.sx-start-mark`).
const MARK_SIDE: f32 = 56.0;
/// The corner radius of the product mark.
const MARK_RADIUS: f32 = 16.0;
/// The side of the glyph in the mark (`.sx-start-mark .ic { font-size: 16px }`).
const MARK_GLYPH: f32 = 16.0;
/// The space between the three feature cards (`.v.g8`).
const FEATURE_GAP: f32 = 8.0;
/// The padding of a feature card (`.sx-start-feature { padding: 10px 12px }`).
const FEATURE_PAD: egui::Margin = egui::Margin {
    left: 12,
    right: 12,
    top: 10,
    bottom: 10,
};
/// The space between the tile and the texts of a card (`.g12`).
const FEATURE_TILE_GAP: f32 = 12.0;
/// The side of the card's tile (`.tile.sm`).
const FEATURE_TILE: f32 = 32.0;
/// The padding of the settings panel: 44 px at the right and above, 28 px below. At the left the old picture `s-shell-05` has
/// its rows start at x = 512, 52 px from the panel (the CSS says 44); the picture is the spec.
const SETTINGS_PAD: egui::Margin = egui::Margin {
    left: 52,
    right: 44,
    top: 44,
    bottom: 28,
};
/// The space between the rows of the settings panel (`.sx-start-settings { gap: 16px }`).
const SETTINGS_GAP: f32 = 16.0;
/// The space between swatches and the colour input (`.h.g8.wrap`).
const SWATCH_GAP: f32 = 8.0;
/// The width the six swatches take (`6 * 26 + 5 * 8`).
const SWATCHES_W: f32 = 6.0 * 26.0 + 5.0 * SWATCH_GAP;
/// The width of the custom colour input: its swatch, the 84 px edit and its frame.
const PICKER_W: f32 = 140.0;

/// The layout of the accent control: the colour input follows the swatches on their row while both fit in `width`, else it wraps
/// to the row under them (`.h.g8.wrap`; the input is one block, so it wraps as a whole).
fn get_accent_layout(width: f32) -> egui::Layout {
    // Both on one row only when the room holds the swatches, a gap and the input
    if width >= SWATCHES_W + SWATCH_GAP + PICKER_W {
        egui::Layout::left_to_right(egui::Align::Center)
    } else {
        egui::Layout::top_down(egui::Align::Min)
    }
}

/// The two panels' rectangles: the hero on the left (46 % of the window), the settings on the rest.
fn get_panels(window: egui::Rect) -> (egui::Rect, egui::Rect) {
    let hero_width = (window.width() * HERO_SHARE).round();
    let hero = egui::Rect::from_min_size(window.min, egui::vec2(hero_width, window.height()));
    let settings = egui::Rect::from_min_max(egui::pos2(hero.right(), window.top()), window.max);
    (hero, settings)
}

/// A line of text with the size, weight, line height and tracking of a style of the design.
fn styled(text: &str, size: f32, weight: u16, line: f32, tracking: f32, color: Color32) -> RichText {
    RichText::new(text)
        .size(size)
        .family(sx_ui_kit::fonts::weight_family(weight))
        .line_height(Some(line))
        .extra_letter_spacing(tracking)
        .color(color)
}

/// The hero panel's ground: the panel colour, the accent glow from the top-left corner and the 1 px line at its right edge.
fn render_hero_ground(ui: &Ui, theme: &Theme, rect: egui::Rect) {
    let p = theme.palette();
    ui.painter().rect_filled(rect, 0.0, p.bg_panel);
    // `radial-gradient(120% 90% at 0% 0%, accent 28%, transparent 60%)`
    ui.painter().add(sx_ui_kit::gradient::glow_mesh(
        rect,
        theme.accent.start,
        (1.2, 0.9),
        0.6,
        0.28,
    ));
    ui.painter().rect_filled(
        egui::Rect::from_min_max(egui::pos2(rect.right() - 1.0, rect.top()), rect.max),
        0.0,
        p.border,
    );
}

/// The product mark: the accent gradient in a 56 px square with the logo.
fn render_mark(ui: &mut Ui, draw: &StartDraw<'_>) {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(MARK_SIDE), egui::Sense::hover());
    // The mark is a named group with its bounds; the tests and the readers find it by id
    annotate(ui.ctx(), &response, "s-start-mark");
    set_bounds(ui.ctx(), response.id, rect);
    // The accent gradient fills the rounded square, the share glyph sits in its middle in the accent's foreground
    ui.painter().add(sx_ui_kit::gradient::gradient_rect(
        ui.ctx(),
        rect,
        MARK_RADIUS,
        draw.theme.accent.start,
        draw.theme.accent.end,
    ));
    let glyph = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(MARK_GLYPH));
    Icon::Share2
        .image(MARK_GLYPH)
        .tint(draw.theme.accent.foreground)
        .paint_at(ui, glyph);
}

/// The version caption, the welcome title and the tagline (`.sx-start-version`, `.sx-start-title`, `.sx-start-tagline`).
fn render_welcome(ui: &mut Ui, draw: &StartDraw<'_>) {
    let p = draw.theme.palette();
    // The caption: 11 px / 600, spaced, upper case, in the accent colour
    ui.label(styled(
        &draw.i18n.tr("start-version").to_uppercase(),
        11.0,
        600,
        14.0,
        0.66,
        draw.theme.accent.start,
    ));
    ui.add_space(6.0);
    // The title: 30 px on a 36 px line, bold, tight
    ui.label(styled(
        &draw.i18n.tr("start-welcome"),
        30.0,
        700,
        36.0,
        -0.6,
        p.text,
    ));
    ui.add_space(8.0);
    // The tagline: 15 px on the 18 px body line, muted
    ui.label(styled(
        &draw.i18n.tr("start-tagline"),
        15.0,
        400,
        18.0,
        0.0,
        p.text_secondary,
    ));
}

/// One of the three feature cards of the hero panel: a tile and two lines in a popup card.
fn render_feature(ui: &mut Ui, draw: &StartDraw<'_>, icon: Icon, key: &str) {
    let p = draw.theme.palette();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 0.0), egui::Sense::hover());
    // A slot below the card, filled with its shadow once the card's size is known
    let slot = ui.painter().add(egui::Shape::Noop);
    let card = egui::Frame::new()
        .fill(p.bg_elevated.gamma_multiply(0.7))
        .stroke(egui::Stroke::new(1.0, p.border_strong))
        .corner_radius(RADIUS_LG)
        .inner_margin(FEATURE_PAD)
        .show(ui, |ui| {
            // The card is a named group of the screen
            describe_ui(
                ui,
                accesskit::Role::Group,
                &draw.i18n.tr(key),
                &format!("s-start-feature-{}", &key["start-".len()..]),
            );
            // The card is as wide as the panel
            ui.set_width(rect.width() - 2.0 - 24.0);
            ui.spacing_mut().item_spacing = egui::vec2(FEATURE_TILE_GAP, 0.0);
            ui.horizontal(|ui| {
                icon_tile(ui, draw.theme, icon, FEATURE_TILE);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(styled(&draw.i18n.tr(key), 13.0, 500, 18.0, 0.0, p.text));
                    ui.label(styled(
                        &draw.i18n.tr(&format!("{key}-text")),
                        12.0,
                        400,
                        16.0,
                        0.0,
                        p.text_secondary,
                    ));
                });
            });
            ui.unique_id()
        });
    // The group's node covers the card
    set_bounds(ui.ctx(), card.inner, card.response.rect);
    // The shadow of the popup card (`--sx-shadow-md`)
    let token = sx_ui_kit::shadow::get_shadow_token(draw.theme, sx_ui_kit::shadow::Elevation::Md);
    ui.painter().set(
        slot,
        sx_ui_kit::shadow::get_shadow_shape(token, card.response.rect, RADIUS_LG),
    );
}

/// The hero panel: product mark, welcome, the feature cards and, at the bottom, the OS note.
fn render_hero(ui: &mut Ui, draw: &StartDraw<'_>, rect: egui::Rect) {
    render_hero_ground(ui, draw.theme, rect);
    let content = rect.shrink2(HERO_PAD);
    // The blocks from the top, 20 px apart
    let mut top = ui.new_child(UiBuilder::new().max_rect(content));
    top.spacing_mut().item_spacing = egui::Vec2::ZERO;
    render_mark(&mut top, draw);
    top.add_space(HERO_GAP);
    render_welcome(&mut top, draw);
    top.add_space(HERO_GAP);
    render_feature(&mut top, draw, Icon::Camera, "start-capture");
    top.add_space(FEATURE_GAP);
    render_feature(&mut top, draw, Icon::WandSparkles, "start-workflows");
    top.add_space(FEATURE_GAP);
    render_feature(&mut top, draw, Icon::Zap, "start-tools");
    // The note sits at the bottom (`margin-top: auto`)
    let mut bottom = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(egui::Layout::bottom_up(egui::Align::Min)),
    );
    let note = get_hero_note(draw.i18n, draw.os);
    let response = bottom.add(
        egui::Label::new(styled(
            &note,
            12.0,
            400,
            16.0,
            0.0,
            draw.theme.palette().text_tertiary,
        ))
        .selectable(false),
    );
    annotate(bottom.ctx(), &response, "s-start-hero-note");
    set_label(bottom.ctx(), &response, &note);
}

/// The visible name of a language.
fn get_language_name(i18n: &I18n, index: usize) -> String {
    let (value, name) = LANGUAGES[index];
    // Automatic is the only name that is translated
    match value {
        "Automatic" => i18n.tr("start-language-automatic"),
        _ => name.to_owned(),
    }
}

/// The language picker under its label; reports a new language.
fn render_language(ui: &mut Ui, draw: &StartDraw<'_>) -> Option<StartAction> {
    // The names, the options over them and the current position, then the picker
    let names: Vec<String> = (0..LANGUAGES.len())
        .map(|i| get_language_name(draw.i18n, i))
        .collect();
    let options: Vec<SelectOption<'_>> = names
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let before = LANGUAGES.iter().position(|(value, _)| *value == draw.language);
    let mut selected = before;
    let label = draw.i18n.tr("start-language");
    let width = ui.available_width();
    field(ui, draw.theme, &label, None, |ui| {
        let spec = SelectSpec {
            id: "s-start-language",
            label: &label,
            options: &options,
            placeholder: "",
            enabled: true,
            width,
        };
        select(ui, draw.theme, &spec, &mut selected);
    });
    let changed = selected != before;
    let value = selected.map(|i| LANGUAGES[i].0);
    value
        .filter(|_| changed)
        .map(|v| StartAction::Set(path::LANGUAGE, json!(v)))
}

/// A bordered switch row; reports the new value.
fn render_switch(
    ui: &mut Ui,
    draw: &StartDraw<'_>,
    id: &str,
    label: &str,
    value: bool,
    enabled: bool,
) -> Option<bool> {
    let mut on = value;
    switch_row(ui, draw.theme, id, label, &mut on, enabled);
    (on != value).then_some(on)
}

/// The run-at-startup switch.
fn render_startup(ui: &mut Ui, draw: &StartDraw<'_>) -> Option<StartAction> {
    let row = &draw.startup;
    render_switch(ui, draw, "s-start-startup", &row.label, row.checked, row.enabled).map(StartAction::Startup)
}

/// A switch bound to a setting.
fn render_setting_switch(
    ui: &mut Ui,
    draw: &StartDraw<'_>,
    id: &str,
    key: &str,
    value: bool,
    setting: &'static str,
) -> Option<StartAction> {
    render_switch(ui, draw, id, &draw.i18n.tr(key), value, true)
        .map(|on| StartAction::Set(setting, json!(on)))
}

/// The theme row: the *Dark | Light* control, dimmed while the system theme is followed; reports a pick.
fn render_theme(ui: &mut Ui, draw: &StartDraw<'_>) -> Option<StartAction> {
    // The two choices are greyed out together while the system theme is followed
    let names = [
        draw.i18n.tr("start-theme-dark"),
        draw.i18n.tr("start-theme-light"),
    ];
    let specs = [
        SegmentSpec {
            id: "s-start-theme-dark",
            label: &names[0],
            icon: Some(Icon::Moon),
            enabled: !draw.follow_theme,
        },
        SegmentSpec {
            id: "s-start-theme-light",
            label: &names[1],
            icon: Some(Icon::Sun),
            enabled: !draw.follow_theme,
        },
    ];
    // The control edits a copy of the stored choice and says whether it changed
    let mut selected = get_theme_index(&draw.theme_name);
    let label = draw.i18n.tr("start-theme");
    let changed = form_row(ui, draw.theme, &label, |ui| {
        segmented_fit(ui, draw.theme, "s-start-theme", &label, &specs, &mut selected)
    })
    .inner;
    changed.then(|| StartAction::Set(path::THEME, json!(THEMES[selected])))
}

/// The two themes, in the order of the segments.
const THEMES: [&str; 2] = ["Dark", "Light"];

/// The position of the stored theme in [`THEMES`]; an unknown name counts as the first.
fn get_theme_index(name: &str) -> usize {
    THEMES.iter().position(|t| *t == name).unwrap_or(0)
}

/// One accent swatch; reports a pick.
fn render_swatch(ui: &mut Ui, draw: &StartDraw<'_>, hex: &'static str) -> Option<StartAction> {
    // The id carries the hex without the `#`; the swatch of the stored accent wears the ring
    let id = format!("s-start-accent-{}", &hex[1..]);
    let selected = draw.accent.eq_ignore_ascii_case(hex);
    let color = parse_hex_color(hex).unwrap_or(Color32::WHITE);
    // A press saves the preset
    let pressed = accent_swatch(ui, draw.theme, &id, hex, color, selected, !draw.follow_accent).clicked();
    pressed.then(|| StartAction::Set(path::ACCENT, json!(hex)))
}

/// The custom accent input; reports a valid new colour.
fn render_custom_accent(ui: &mut Ui, draw: &StartDraw<'_>) -> Option<StartAction> {
    // The input edits a copy; an unreadable stored colour starts from white
    let before = parse_hex_color(&draw.accent).unwrap_or(Color32::WHITE);
    let mut color = before;
    let label = draw.i18n.tr("start-accent");
    let spec = ColorInputSpec {
        id: "s-start-accent",
        label: &label,
        enabled: !draw.follow_accent,
    };
    color_input(ui, draw.theme, &spec, &mut color);
    let hex = format_hex_color(color);
    (color != before).then(|| StartAction::Set(path::ACCENT, json!(hex)))
}

/// The accent row: the swatches and the custom input, wrapping at the width of the control column.
fn render_accent(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    let label = draw.i18n.tr("start-accent");
    form_row(ui, draw.theme, &label, |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(SWATCH_GAP, SWATCH_GAP);
        let layout = get_accent_layout(ui.available_width());
        ui.with_layout(layout, |ui| {
            // The swatches share one row, whatever the layout of the block
            let mut actions: Vec<StartAction> = ui
                .horizontal(|ui| {
                    ACCENTS
                        .iter()
                        .filter_map(|hex| render_swatch(ui, draw, hex))
                        .collect()
                })
                .inner;
            actions.extend(render_custom_accent(ui, draw));
            actions
        })
        .inner
    })
    .inner
}

/// The hint under the rows (`.hint`: 12 px on a 16 px line, tertiary).
fn render_note(ui: &mut Ui, draw: &StartDraw<'_>) {
    ui.label(styled(
        &draw.i18n.tr("start-note"),
        12.0,
        400,
        16.0,
        0.0,
        draw.theme.palette().text_tertiary,
    ));
}

/// "Get started →"; reports a press.
fn render_get_started(ui: &mut Ui, draw: &StartDraw<'_>) -> Option<StartAction> {
    let label = draw.i18n.tr("start-get-started");
    let spec = ButtonSpec {
        id: "s-start-get-started",
        label: &label,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: true,
        enabled: true,
        height: H_LG,
    };
    let pressed = button_trailing(ui, draw.theme, &spec, Icon::ArrowRight).clicked();
    pressed.then_some(StartAction::GetStarted)
}

/// The settings panel's rows in the original's order: heading, language, startup, theme and accent, the hint; every row
/// reports what the user changed.
fn render_settings_rows(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    let p = draw.theme.palette();
    // The heading and its subtitle form one block
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(styled(
            &draw.i18n.tr("start-title"),
            22.0,
            600,
            28.0,
            -0.33,
            p.text,
        ));
        ui.label(styled(
            &draw.i18n.tr("start-subtitle"),
            13.0,
            400,
            18.0,
            0.0,
            p.text_secondary,
        ));
    });
    // Then the rows one after the other, each reporting what the user changed
    let mut actions: Vec<StartAction> = render_language(ui, draw).into_iter().collect();
    actions.extend(render_startup(ui, draw));
    actions.extend(render_setting_switch(
        ui,
        draw,
        "s-start-follow-theme",
        "start-follow-theme",
        draw.follow_theme,
        path::FOLLOW_THEME,
    ));
    actions.extend(render_theme(ui, draw));
    actions.extend(render_setting_switch(
        ui,
        draw,
        "s-start-follow-accent",
        "start-follow-accent",
        draw.follow_accent,
        path::FOLLOW_ACCENT,
    ));
    actions.extend(render_accent(ui, draw));
    // The hint closes the panel's rows
    render_note(ui, draw);
    actions
}

/// The settings panel: the rows from the top and "Get started" at the bottom right.
fn render_settings(ui: &mut Ui, draw: &StartDraw<'_>, rect: egui::Rect) -> Vec<StartAction> {
    let content = rect - SETTINGS_PAD;
    let mut top = ui.new_child(UiBuilder::new().max_rect(content));
    top.spacing_mut().item_spacing.y = SETTINGS_GAP;
    let mut actions = render_settings_rows(&mut top, draw);
    // The button is pinned to the bottom right (`margin-top: auto`, `justify-content: flex-end`)
    let mut bottom = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(egui::Layout::bottom_up(egui::Align::Max)),
    );
    actions.extend(render_get_started(&mut bottom, draw));
    actions
}

/// Draws the window and returns what the user did.
pub fn show_start_screen(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    describe_ui(
        ui,
        accesskit::Role::Group,
        &draw.i18n.tr("start-welcome"),
        "s-shell-05",
    );
    // The two panels side by side: the hero, then the settings that report what the user did
    let (hero, settings) = get_panels(ui.max_rect());
    render_hero(ui, draw, hero);
    render_settings(ui, draw, settings)
}

/// The window content registered for `ViewportKind::StartScreen`.
pub struct StartScreenWindow {
    host: Arc<dyn AppHost>,
}

impl StartScreenWindow {
    /// The window over the application's host.
    pub fn new(host: Arc<dyn AppHost>) -> Self {
        Self { host }
    }

    /// A boolean setting of the application.
    fn flag(&self, view: &ReadView, path: &str) -> bool {
        self.host
            .setting(view, path)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    /// A text setting of the application.
    fn text(&self, view: &ReadView, path: &str, default: &str) -> String {
        let value = self.host.setting(view, path);
        value
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| default.to_owned())
    }

    /// Does what an action asks for.
    fn apply(&self, action: StartAction, intents: &mut Intents) {
        // Settings go through the settings command, the startup switch through the host
        match action {
            StartAction::Set(path, value) => intents.push(set_setting(path, value)),
            StartAction::Startup(on) => self.host.set_startup(on),
            StartAction::GetStarted => {
                // The screen never opens again, then closes
                intents.push(set_setting("ShowStartScreen", Value::Bool(false)));
                intents.push(Intent::CloseViewport(ViewportKind::StartScreen));
            }
        }
    }
}

/// The intent that writes one application setting.
fn set_setting(path: &str, value: Value) -> Intent {
    let params = json!({ "section": "application", "path": path, "value": value });
    Intent::Run(Request::new("settings.set", Origin::Ui).params(params))
}

impl WindowContent for StartScreenWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let os = self.host.info().os;
        let accent = self.host.setting(cx.view, path::ACCENT);
        let draw = StartDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            os,
            startup: get_startup_row(cx.i18n, self.host.startup(), os),
            language: self.text(cx.view, path::LANGUAGE, "Automatic"),
            theme_name: self.text(cx.view, path::THEME, "Dark"),
            follow_theme: self.flag(cx.view, path::FOLLOW_THEME),
            follow_accent: self.flag(cx.view, path::FOLLOW_ACCENT),
            accent: accent_of(accent.as_ref().and_then(Value::as_str)),
        };
        // One round per action
        for action in show_start_screen(ui, &draw) {
            self.apply(action, cx.intents);
        }
    }
}
