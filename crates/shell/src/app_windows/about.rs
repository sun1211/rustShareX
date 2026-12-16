//! The About window (S-SHELL-06): product name and version, the update panel, copyright, team and links.
//!
//! Original: `AboutForm`. Ported from: `$TS packages/ui-dom/src/app-windows/about.tsx`. Every `if` and `match` arm in
//! a drawing function is one `render_*` call; the rules are in [`super::model`].

use super::model::{
    ABOUT_SECTIONS, AboutSection, AboutUpdateState, copyright_text, link_slug, to_about_update_state,
};
use super::parts::{Glow, render_brand_ground, render_brand_mark, styled};
use crate::host::{AboutLink, AppHost, AppInfo, os_label};
use crate::intents::{Intent, Intents};
use crate::windows::{WindowContent, WindowCx};
use eframe::egui::{self, Color32, Ui, UiBuilder, accesskit};
use serde_json::json;
use std::cell::Cell;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, set_bounds, set_label};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{card, classic_scroll_area, progress_bar};

/// The width of the brand column on the left (`.sx-about-brand { width: 320px }`).
const BRAND_WIDTH: f32 = 320.0;
/// The padding of the brand column: 28 px at the sides, 36 px above and below.
const BRAND_PAD: egui::Vec2 = egui::vec2(28.0, 36.0);
/// The space between the blocks of the brand column (`gap: 14px`).
const BRAND_GAP: f32 = 14.0;
/// The glow of the brand column: `radial-gradient(120% 70% at 0% 0%, accent 24%, transparent 65%)`.
const BRAND_GLOW: Glow = Glow {
    radii: (1.2, 0.7),
    reach: 0.65,
    strength: 0.24,
};
/// The side and the corner radius of the product mark (`.sx-about-mark`).
const MARK_SIDE: f32 = 64.0;
/// The corner radius of the product mark.
const MARK_RADIUS: f32 = 18.0;
/// The product name (`.sx-about-name`: 22 px / 700, tracking -.015em); its line is the one the old picture measures.
const NAME_SIZE: f32 = 22.0;
/// The line height of the product name.
const NAME_LINE: f32 = 17.0;
/// The space above the versions list (`.sx-versions { margin: 4px 0 0 }`).
const VERSIONS_TOP: f32 = 4.0;
/// The space between the name and the value of a version (`gap: 0 10px`).
const VERSIONS_GAP: f32 = 10.0;
/// The size and the line height of the small texts (`.small`: 12 / 16).
const SMALL: (f32, f32) = (12.0, 16.0);
/// The padding of the sections column: 32 px at the sides, 28 px above and below.
const SECTIONS_PAD: egui::Margin = egui::Margin {
    left: 32,
    right: 32,
    top: 28,
    bottom: 28,
};
/// The space between sections (`.sx-about-sections { gap: 20px }`).
const SECTIONS_GAP: f32 = 20.0;
/// The space between a section's heading and its items (`.mb8`).
const HEADING_GAP: f32 = 8.0;
/// The space between team members: 24 px across, 6 px down (`.sx-about-team`).
const TEAM_GAP: egui::Vec2 = egui::vec2(24.0, 6.0);
/// The space between links (`.v.g6`).
const LINKS_GAP: f32 = 6.0;
/// The space between a link's icon, label and arrow (`.h.g10`).
const LINK_GAP: f32 = 10.0;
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
fn render_fact(ui: &mut Ui, id: &str, text: &str, color: Color32) {
    let response =
        ui.add(egui::Label::new(styled(text, SMALL.0, 400, SMALL.1, 0.0, color)).selectable(false));
    annotate(ui.ctx(), &response, id);
    set_label(ui.ctx(), &response, text);
}

/// One `name value` line of the versions list.
fn render_version_line(ui: &mut Ui, draw: &AboutDraw<'_>, key: &str, id: &str, value: &str) {
    let p = draw.theme.palette();
    ui.label(styled(
        &draw.i18n.tr(key),
        SMALL.0,
        400,
        SMALL.1,
        0.0,
        p.text_secondary,
    ));
    render_fact(ui, id, value, p.text_secondary);
    ui.end_row();
}

/// The versions: build number, commit and platform, in two columns (`.sx-versions`: `auto 1fr`).
fn render_versions(ui: &mut Ui, draw: &AboutDraw<'_>) {
    egui::Grid::new("s-about-versions")
        .num_columns(2)
        .spacing([VERSIONS_GAP, 0.0])
        // A row is as high as its small text line, not as a control
        .min_row_height(SMALL.1)
        .show(ui, |ui| {
            render_version_line(ui, draw, "about-version", "s-about-version", &draw.info.version);
            render_version_line(ui, draw, "about-commit", "s-about-commit", &draw.info.commit);
            let platform = format!("{} {}", os_label(draw.info.os), draw.info.arch);
            render_version_line(ui, draw, "about-platform", "s-about-platform", &platform);
        });
}

/// The tone of the glyph of a status line (`UPDATE_ICON`): the accent while running, the status colours when finished.
fn get_status_tone(theme: &Theme, state: AboutUpdateState) -> Color32 {
    let p = theme.palette();
    // One tone per state of the card
    match state {
        AboutUpdateState::UpToDate => p.success,
        AboutUpdateState::Failed => p.error,
        AboutUpdateState::Checking | AboutUpdateState::UpdateAvailable | AboutUpdateState::Disabled => {
            theme.accent.start
        }
    }
}

/// The height of a line of body text (`--sx-text-body-line`).
const TEXT_ROW: f32 = 18.0;

/// A row of items `gap` apart that is as high as a line of text, not as a control (egui's rows take the height of a button).
fn render_text_row<R>(ui: &mut Ui, gap: f32, add_items: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        // The row's height is read from the spacing when it starts
        ui.spacing_mut().interact_size.y = TEXT_ROW;
        ui.horizontal(add_items)
    })
    .inner
}

/// The glyph and its bold status text of a finished or running check.
fn render_update_status(ui: &mut Ui, draw: &AboutDraw<'_>, icon: Icon, key: &str) {
    let p = draw.theme.palette();
    // The glyph, then the bold text 8 px after it
    render_text_row(ui, 8.0, |ui| {
        icons::show(ui, icon, 16.0, get_status_tone(draw.theme, draw.update));
        let text = draw.i18n.tr(key);
        let response =
            ui.add(egui::Label::new(styled(&text, 13.0, 600, 18.0, 0.0, p.text)).selectable(false));
        // Tests and readers find the status by its id
        annotate(ui.ctx(), &response, "s-about-update-status");
        set_label(ui.ctx(), &response, &text);
    });
}

/// The link that offers the newer version, with its download glyph; reports a press.
fn render_update_link(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    let label = draw.i18n.tr("about-new-version");
    let pressed = render_link_row(ui, draw, "s-about-update-link", Icon::Download, &label, false);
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

/// The card around the update body, as wide as the column.
fn render_update_card(ui: &mut Ui, draw: &AboutDraw<'_>) -> Option<AboutAction> {
    let shown = card(ui, draw.theme, |ui| {
        describe_ui(ui, accesskit::Role::Group, "Update", "s-about-update");
        // The card spans the column whatever its text
        ui.set_width(ui.available_width());
        (render_update_body(ui, draw), ui.unique_id())
    });
    // The group's node covers the card
    set_bounds(ui.ctx(), shown.inner.1, shown.response.rect);
    shown.inner.0
}

/// The glyph of a link or team member (`LINK_ICONS`).
fn get_link_icon(link: AboutLink) -> Icon {
    // One glyph per link of the sections
    match link {
        AboutLink::Website => Icon::Globe,
        AboutLink::Github => Icon::CodeXml,
        AboutLink::Changelog => Icon::ScrollText,
        AboutLink::Privacy => Icon::ShieldCheck,
        AboutLink::Donate => Icon::Heart,
        AboutLink::X => Icon::Share2,
        AboutLink::Discord => Icon::MessageCircle,
        AboutLink::Reddit => Icon::MessageSquare,
        AboutLink::Jaex | AboutLink::McoreD => Icon::UserRound,
    }
}

/// One row of a section: the glyph, the label in the link colour and, for a link, the "open" arrow; reports a press.
fn render_link_row(
    ui: &mut Ui,
    draw: &AboutDraw<'_>,
    id: &str,
    icon: Icon,
    label: &str,
    arrow: bool,
) -> bool {
    let p = draw.theme.palette();
    let row = render_text_row(ui, LINK_GAP, |ui| {
        icons::show(ui, icon, 16.0, p.text_tertiary);
        ui.add(egui::Label::new(styled(label, 13.0, 400, 18.0, 0.0, p.text_link)).selectable(false));
        // The arrow marks a link that leaves the window
        if arrow {
            icons::show(ui, Icon::ExternalLink, 14.0, p.text_tertiary);
        }
    });
    // The whole row is the target
    let response = ui.interact(row.response.rect, ui.make_persistent_id(id), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    annotate(ui.ctx(), &response, id);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One link of a section; reports a press.
fn render_link(
    ui: &mut Ui,
    draw: &AboutDraw<'_>,
    label: &str,
    link: AboutLink,
    arrow: bool,
) -> Option<AboutAction> {
    let id = format!("s-about-link-{}", link_slug(link));
    let pressed = render_link_row(ui, draw, &id, get_link_icon(link), label, arrow);
    pressed.then_some(AboutAction::OpenLink(link))
}

/// The heading of a section (`.heading`: 15 / 20, 600) and the space under it.
fn render_section_heading(ui: &mut Ui, draw: &AboutDraw<'_>, section: &AboutSection) {
    let key = format!("about-{}", section.id);
    let text = draw.i18n.tr(&key);
    let response = ui.add(
        egui::Label::new(styled(&text, 15.0, 600, 20.0, -0.075, draw.theme.palette().text)).selectable(false),
    );
    // Tests and readers find the heading by its id
    annotate(ui.ctx(), &response, &format!("s-about-heading-{}", section.id));
    set_label(ui.ctx(), &response, &text);
    ui.add_space(HEADING_GAP);
}

/// The team: members two to a row, 24 px apart across and 6 px down (`.grid.cols2.sx-about-team`), no arrow.
fn render_team(ui: &mut Ui, draw: &AboutDraw<'_>, section: &AboutSection) -> Vec<AboutAction> {
    ui.spacing_mut().item_spacing.y = TEAM_GAP.y;
    // One row per two members
    section
        .items
        .chunks(2)
        .flat_map(|pair| {
            render_text_row(ui, TEAM_GAP.x, |ui| {
                pair.iter()
                    .filter_map(|(label, link)| render_link(ui, draw, label, *link, false))
                    .collect::<Vec<_>>()
            })
            .inner
        })
        .collect()
}

/// The links: one under the other (`.v.g6`), each with the arrow that marks a link leaving the window.
fn render_links(ui: &mut Ui, draw: &AboutDraw<'_>, section: &AboutSection) -> Vec<AboutAction> {
    ui.spacing_mut().item_spacing.y = LINKS_GAP;
    section
        .items
        .iter()
        .filter_map(|(label, link)| render_link(ui, draw, label, *link, true))
        .collect()
}

/// A section: its heading and its items.
fn render_section(ui: &mut Ui, draw: &AboutDraw<'_>, section: &AboutSection) -> Vec<AboutAction> {
    // The heading and the items are set by their own spaces, not by the column's gap
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        render_section_heading(ui, draw, section);
        // Members are told from links by the section's id
        match section.id {
            "team" => render_team(ui, draw, section),
            _ => render_links(ui, draw, section),
        }
    })
    .inner
}

/// The brand column: ground, mark, name with the versions, the update card and the copyright pinned to the bottom.
fn render_brand(ui: &mut Ui, draw: &AboutDraw<'_>, rect: egui::Rect) -> Vec<AboutAction> {
    let p = draw.theme.palette();
    render_brand_ground(ui, draw.theme, rect, BRAND_GLOW);
    let content = rect.shrink2(BRAND_PAD);
    // The blocks from the top, 14 px apart
    let mut top = ui.new_child(UiBuilder::new().max_rect(content));
    top.spacing_mut().item_spacing = egui::Vec2::ZERO;
    render_brand_mark(&mut top, draw.theme, "s-about-mark", MARK_SIDE, MARK_RADIUS);
    top.add_space(BRAND_GAP);
    // The name, then the versions 4 px under it
    top.label(styled(
        &draw.i18n.tr("about-title"),
        NAME_SIZE,
        700,
        NAME_LINE,
        -0.33,
        p.text,
    ));
    top.add_space(VERSIONS_TOP);
    render_versions(&mut top, draw);
    top.add_space(BRAND_GAP);
    let actions: Vec<AboutAction> = render_update_panel(&mut top, draw).into_iter().collect();
    // The copyright sits at the bottom (`margin-top: auto`)
    let mut bottom = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(egui::Layout::bottom_up(egui::Align::Min)),
    );
    render_fact(
        &mut bottom,
        "s-about-copyright",
        &copyright_text(draw.i18n, draw.year),
        p.text_tertiary,
    );
    actions
}

/// The sections column: Team and Links one under the other, scrolling when the window is too short for them.
fn render_sections(ui: &mut Ui, draw: &AboutDraw<'_>, rect: egui::Rect) -> Vec<AboutAction> {
    let mut column = ui.new_child(UiBuilder::new().max_rect(rect));
    classic_scroll_area(&mut column, draw.theme, rect.height(), |ui| {
        egui::Frame::NONE
            .inner_margin(SECTIONS_PAD)
            .show(ui, |ui| {
                // The sections are set apart by their own gap, not by egui's
                ui.spacing_mut().item_spacing.y = 0.0;
                // The sections fill the column's width, so the scroll bar sits at its edge
                ui.set_width(ui.available_width());
                let mut actions = Vec::new();
                // One round per section, 20 px apart
                for (index, section) in ABOUT_SECTIONS.iter().enumerate() {
                    actions.extend(render_section(ui, draw, section));
                    ui.add_space(get_gap_after(index, ABOUT_SECTIONS.len()));
                }
                actions
            })
            .inner
    })
}

/// The space under the section at `index` of `count`: the sections' gap, none after the last.
fn get_gap_after(index: usize, count: usize) -> f32 {
    // The last section has nothing under it
    if index + 1 < count { SECTIONS_GAP } else { 0.0 }
}

/// The two columns' rectangles: the brand column on the left (320 px), the sections on the rest.
fn get_columns(window: egui::Rect) -> (egui::Rect, egui::Rect) {
    let brand = egui::Rect::from_min_size(window.min, egui::vec2(BRAND_WIDTH, window.height()));
    let sections = egui::Rect::from_min_max(egui::pos2(brand.right(), window.top()), window.max);
    (brand, sections)
}

/// Draws the window and returns what the user did.
pub fn show_about(ui: &mut Ui, draw: &AboutDraw<'_>) -> Vec<AboutAction> {
    describe_ui(
        ui,
        accesskit::Role::Group,
        &draw.i18n.tr("about-title"),
        "s-shell-06",
    );
    // The brand column, then the sections, each reporting what the user did
    let (brand, sections) = get_columns(ui.max_rect());
    let mut actions = render_brand(ui, draw, brand);
    actions.extend(render_sections(ui, draw, sections));
    actions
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
