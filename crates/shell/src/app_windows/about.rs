//! The About window (S-SHELL-06): product name and version, the update panel, copyright, team and links.
//!
//! Original: `AboutForm`. Ported from: `$TS packages/ui-dom/src/app-windows/about.tsx`. Every `if` and `match` arm in
//! a drawing function is one `render_*` call; the rules are in [`super::model`].

use super::model::{
    ABOUT_SECTIONS, AboutSection, AboutUpdateState, copyright_text, link_slug, to_about_update_state,
};
use crate::host::{AboutLink, AppHost, AppInfo, os_label};
use crate::intents::{Intent, Intents};
use crate::windows::{WindowContent, WindowCx};
use eframe::egui::{self, RichText, Ui, accesskit};
use serde_json::json;
use std::cell::Cell;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, set_label};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, button, card, progress_bar};

/// The width of the indeterminate bar while checking.
const BAR_WIDTH: f32 = 220.0;

/// What the user did in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutAction {
    /// The "newer version" link: offer the update.
    OfferUpdate,
    /// A link of the sections.
    OpenLink(AboutLink),
}

/// What one frame of the window reads.
pub struct AboutDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// Build facts.
    pub info: &'a AppInfo,
    /// The update panel's state.
    pub update: AboutUpdateState,
    /// The year the copyright range ends in.
    pub year: i32,
}

/// A text of the window that tests and screen readers find by id.
fn render_fact(ui: &mut Ui, id: &str, text: &str) {
    let response = ui.add(egui::Label::new(text).selectable(false));
    annotate(ui.ctx(), &response, id);
    set_label(ui.ctx(), &response, text);
}

/// One `name: value` line of the versions list.
fn render_version_line(ui: &mut Ui, draw: &AboutDraw<'_>, key: &str, id: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(draw.i18n.tr(key)).weak());
        render_fact(ui, id, value);
    });
}

/// The versions: build number, commit and platform.
fn render_versions(ui: &mut Ui, draw: &AboutDraw<'_>) {
    render_version_line(ui, draw, "about-version", "s-about-version", &draw.info.version);
    render_version_line(ui, draw, "about-commit", "s-about-commit", &draw.info.commit);
    let platform = format!("{} {}", os_label(draw.info.os), draw.info.arch);
    render_version_line(ui, draw, "about-platform", "s-about-platform", &platform);
}

/// The glyph and its status text of a finished or running check.
fn render_update_status(ui: &mut Ui, draw: &AboutDraw<'_>, icon: Icon, key: &str) {
    ui.horizontal(|ui| {
        icons::show(ui, icon, 16.0, draw.theme.accent.start);
        render_fact(ui, "s-about-update-status", &draw.i18n.tr(key));
    });
}

/// The link that offers the newer version; reports a press.
fn render_update_link(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    let label = draw.i18n.tr("about-new-version");
    let pressed = button(
        ui,
        draw.theme,
        "s-about-update-link",
        &label,
        ButtonVariant::Transparent,
        false,
        true,
    )
    .clicked();
    pressed.then_some(AboutAction::OfferUpdate)
}

/// The running check: status line and an indeterminate bar.
fn render_update_checking(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    render_update_status(ui, draw, Icon::Loader, "about-checking");
    progress_bar(ui, draw.theme, "s-about-update-progress", None, BAR_WIDTH);
    None
}

/// A finished check: the status line only.
fn render_update_done(ui: &mut Ui, draw: &AboutDraw<'_>, icon: Icon, key: &str) -> Option<AboutAction> {
    render_update_status(ui, draw, icon, key);
    None
}

/// The inside of the update card for a state.
fn render_update_body(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    // One body per state; the progress bar runs only while checking
    match draw.update {
        AboutUpdateState::Checking => render_update_checking(ui, draw),
        AboutUpdateState::Failed => render_update_done(ui, draw, Icon::TriangleAlert, "about-update-failed"),
        AboutUpdateState::UpToDate => render_update_done(ui, draw, Icon::CircleCheck, "about-up-to-date"),
        AboutUpdateState::UpdateAvailable => render_update_link(ui, draw),
        AboutUpdateState::Disabled => None,
    }
}

/// The update card; the policy hides it entirely.
fn render_update_panel(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    // The policy hides the whole panel
    match draw.update {
        AboutUpdateState::Disabled => None,
        AboutUpdateState::Checking
        | AboutUpdateState::Failed
        | AboutUpdateState::UpToDate
        | AboutUpdateState::UpdateAvailable => render_update_card(ui, draw),
    }
}

/// The card around the update body.
fn render_update_card(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    card(ui, draw.theme, |ui| {
        describe_ui(ui, accesskit::Role::Group, "Update", "s-about-update");
        render_update_body(ui, draw)
    })
    .inner
}

/// One link of a section; reports a press.
fn render_link(ui: &mut Ui, draw: &AboutDraw<'_>, label: &str, link: AboutLink) -> Option<AboutAction> {
    let id = format!("s-about-link-{}", link_slug(link));
    let pressed = button(
        ui,
        draw.theme,
        &id,
        label,
        ButtonVariant::Transparent,
        false,
        true,
    )
    .clicked();
    pressed.then_some(AboutAction::OpenLink(link))
}

/// A section: its heading and its links.
fn render_section(ui: &mut Ui, draw: &AboutDraw<'_>, section: &AboutSection) -> Vec<AboutAction> {
    let key = format!("about-{}", section.id);
    ui.heading(draw.i18n.tr(&key));
    section
        .items
        .iter()
        .filter_map(|(label, link)| render_link(ui, draw, label, *link))
        .collect()
}

/// The content of the window, top to bottom.
fn render_body(ui: &mut Ui, draw: &AboutDraw<'_>) -> Vec<AboutAction> {
    ui.heading(draw.i18n.tr("about-title"));
    render_versions(ui, draw);
    let mut actions: Vec<AboutAction> = render_update_panel(ui, draw).into_iter().collect();
    render_fact(ui, "s-about-copyright", &copyright_text(draw.i18n, draw.year));
    // One round per section
    for section in &ABOUT_SECTIONS {
        actions.extend(render_section(ui, draw, section));
    }
    actions
}

/// Draws the window and returns what the user did.
pub fn show_about(ui: &mut Ui, draw: &AboutDraw<'_>) -> Vec<AboutAction> {
    describe_ui(
        ui,
        accesskit::Role::Group,
        &draw.i18n.tr("about-title"),
        "s-shell-06",
    );
    // The window is short: the content scrolls
    egui::ScrollArea::vertical()
        .show(ui, |ui| render_body(ui, draw))
        .inner
}

/// The window content registered for `ViewportKind::About`.
pub struct AboutWindow {
    host: Arc<dyn AppHost>,
    year: i32,
    probed: Cell<bool>,
}

impl AboutWindow {
    /// The window over the application's host; the copyright range ends in `year`.
    pub fn new(host: Arc<dyn AppHost>, year: i32) -> Self {
        Self {
            host,
            year,
            probed: Cell::new(false),
        }
    }

    /// Does what an action asks for.
    fn apply(&self, action: AboutAction, intents: &mut Intents) {
        // The update link goes through the update feature, the sections through the host
        match action {
            AboutAction::OfferUpdate => intents.push(run("update.offer_found")),
            AboutAction::OpenLink(link) => self.host.open_link(link),
        }
    }
}

/// An intent that runs a command without parameters.
fn run(id: &'static str) -> Intent {
    Intent::Run(Request::new(id, Origin::Ui).params(json!({})))
}

impl WindowContent for AboutWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // The quiet probe starts as the window first draws
        if !self.probed.replace(true) {
            cx.intents.push(run("update.probe"));
        }
        let info = self.host.info();
        let draw = AboutDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            info: &info,
            update: to_about_update_state(self.host.update_status(cx.view)),
            year: self.year,
        };
        // One round per action
        for action in show_about(ui, &draw) {
            self.apply(action, cx.intents);
        }
    }
}
