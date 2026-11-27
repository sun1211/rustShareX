//! The start screen (S-SHELL-05): a welcome, language and look, then "Get started".
//!
//! Original: `StartupForm` / `StartScreenViewModel`. Ported from: `$TS packages/ui-dom/src/app-windows/start-screen.tsx`.
//! Every `if` and `match` arm in a drawing function is one `render_*` call; the rules are in [`super::model`].

use super::model::{StartupRow, accent_of, get_hero_note, get_startup_row};
use crate::host::{AppHost, HostOs};
use crate::intents::{Intent, Intents};
use crate::kinds::ViewportKind;
use crate::windows::{WindowContent, WindowCx};
use eframe::egui::{self, Color32, RichText, Ui, accesskit};
use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::ReadView;
use sx_kernel::Request;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, set_label};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::logic::{format_hex_color, parse_hex_color};
use sx_ui_kit::widgets::{
    ButtonVariant, ColorInputSpec, SelectOption, SelectSpec, ToggleKind, button, color_input, radio, select,
    tile, toggle,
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

/// A text of the window that tests and screen readers find by id.
fn render_fact(ui: &mut Ui, id: &str, text: &str) {
    let response = ui.add(egui::Label::new(text).selectable(false));
    annotate(ui.ctx(), &response, id);
    set_label(ui.ctx(), &response, text);
}

/// One of the three feature cards of the hero panel.
fn render_feature(ui: &mut Ui, draw: &StartDraw<'_>, icon: Icon, key: &str) {
    // The icon tile on the left, the name and its text stacked on the right
    ui.horizontal(|ui| {
        tile(
            ui,
            draw.theme,
            &format!("s-start-{key}"),
            icon,
            &draw.i18n.tr(key),
            false,
            false,
        );
        ui.vertical(|ui| {
            ui.label(RichText::new(draw.i18n.tr(key)).strong());
            ui.label(draw.i18n.tr(&format!("{key}-text")));
        });
    });
}

/// The hero panel: product mark, welcome, the feature cards and the note.
fn render_hero(ui: &mut Ui, draw: &StartDraw<'_>) {
    // Version, welcome and tagline, the three cards, then the OS note
    ui.label(RichText::new(draw.i18n.tr("start-version")).weak());
    ui.heading(draw.i18n.tr("start-welcome"));
    ui.label(draw.i18n.tr("start-tagline"));
    render_feature(ui, draw, Icon::Camera, "start-capture");
    render_feature(ui, draw, Icon::WandSparkles, "start-workflows");
    render_feature(ui, draw, Icon::Zap, "start-tools");
    render_fact(ui, "s-start-hero-note", &get_hero_note(draw.i18n, draw.os));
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

/// The language picker; reports a new language.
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
    let spec = SelectSpec {
        id: "s-start-language",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 280.0,
    };
    select(ui, draw.theme, &spec, &mut selected);
    let changed = selected != before;
    let value = selected.map(|i| LANGUAGES[i].0);
    value
        .filter(|_| changed)
        .map(|v| StartAction::Set(path::LANGUAGE, json!(v)))
}

/// A switch row; reports the new value.
fn render_switch(
    ui: &mut Ui,
    draw: &StartDraw<'_>,
    id: &str,
    label: &str,
    value: bool,
    enabled: bool,
) -> Option<bool> {
    let mut on = value;
    toggle(ui, draw.theme, id, label, &mut on, ToggleKind::Switch, enabled);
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

/// One theme option; reports a pick (a followed system theme ignores it).
fn render_theme_option(
    ui: &mut Ui,
    draw: &StartDraw<'_>,
    value: &'static str,
    key: &str,
) -> Option<StartAction> {
    let id = format!("s-start-theme-{}", value.to_lowercase());
    let selected = draw.theme_name == value;
    let pressed = radio(
        ui,
        draw.theme,
        &id,
        &draw.i18n.tr(key),
        selected,
        !draw.follow_theme,
    )
    .clicked();
    pressed.then(|| StartAction::Set(path::THEME, json!(value)))
}

/// The theme options, greyed out while the system theme is followed.
fn render_theme(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    ui.label(draw.i18n.tr("start-theme"));
    let dark = render_theme_option(ui, draw, "Dark", "start-theme-dark");
    let light = render_theme_option(ui, draw, "Light", "start-theme-light");
    dark.into_iter().chain(light).collect()
}

/// One accent swatch; reports a pick.
fn render_swatch(ui: &mut Ui, draw: &StartDraw<'_>, hex: &'static str) -> Option<StartAction> {
    let id = format!("s-start-accent-{}", &hex[1..]);
    let selected = draw.accent.eq_ignore_ascii_case(hex);
    let pressed = radio(ui, draw.theme, &id, hex, selected, !draw.follow_accent).clicked();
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

/// The accent swatches and the custom input.
fn render_accent(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    ui.label(draw.i18n.tr("start-accent"));
    let mut actions: Vec<StartAction> = ACCENTS
        .iter()
        .filter_map(|hex| render_swatch(ui, draw, hex))
        .collect();
    actions.extend(render_custom_accent(ui, draw));
    actions
}

/// "Get started"; reports a press.
fn render_get_started(ui: &mut Ui, draw: &StartDraw<'_>) -> Option<StartAction> {
    let label = draw.i18n.tr("start-get-started");
    let pressed = button(
        ui,
        draw.theme,
        "s-start-get-started",
        &label,
        ButtonVariant::Default,
        true,
        true,
    )
    .clicked();
    pressed.then_some(StartAction::GetStarted)
}

/// The settings panel: language, startup, theme and accent, the note and the button.
fn render_settings(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    // Heading, then each row of the panel in the original's order; every row reports what the user changed
    ui.heading(draw.i18n.tr("start-title"));
    ui.label(draw.i18n.tr("start-subtitle"));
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
    ui.label(RichText::new(draw.i18n.tr("start-note")).weak());
    actions.extend(render_get_started(ui, draw));
    actions
}

/// The two panels side by side: the hero and the settings; the settings report what the user did.
fn render_columns(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    ui.columns(2, |columns| {
        render_hero(&mut columns[0], draw);
        render_settings(&mut columns[1], draw)
    })
}

/// Draws the window and returns what the user did.
pub fn show_start_screen(ui: &mut Ui, draw: &StartDraw<'_>) -> Vec<StartAction> {
    describe_ui(
        ui,
        accesskit::Role::Group,
        &draw.i18n.tr("start-welcome"),
        "s-shell-05",
    );
    // The window is short: the content scrolls
    egui::ScrollArea::vertical()
        .show(ui, |ui| render_columns(ui, draw))
        .inner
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
