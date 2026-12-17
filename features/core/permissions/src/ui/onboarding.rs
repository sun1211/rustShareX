//! Draws the onboarding window: the permission rows, the restart banner and the Skip and Continue buttons.
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/onboarding/onboarding.tsx`. Every `if` and `match` arm below
//! is one `render_*` call or a `get_*` helper.

use super::checklist::{ChecklistAction, RowLook, RowStyle, show_plain_list};
use super::model::Row;
use crate::rules::PermissionName;
use egui::{Align, Key, Layout, RichText, Stroke, Ui, Vec2, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::describe_ui;
use sx_ui_kit::fonts;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{ButtonVariant, button, card};

/// What the user did in the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnboardingAction {
    /// A row's button asked for the OS page of a permission.
    OpenPane(PermissionName),
    /// Continue, Skip or Escape: the window is done.
    Finish,
    /// The restart banner's button.
    Restart,
}

/// What one frame of the window reads.
pub struct OnboardingDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The permission rows.
    pub rows: &'a [Row],
    /// Screen Recording was granted while the window was open.
    pub restart_needed: bool,
}

/// The ids of the window's rows; only the buttons open panes.
const STYLE: RowStyle = RowStyle {
    prefix: "onboarding",
    row_click: false,
    look: RowLook::Plain,
};

/// The padding of the window (`.p20`) and the space between its blocks (`.g16`).
const PAD: i8 = 20;
const GAP: f32 = 16.0;
/// The height of the footer band: its 1 px line, 12 px of padding above and below the 34 px buttons.
const FOOTER_HEIGHT: f32 = 1.0 + 12.0 + H_MD + 12.0;
/// The size of the title and its line (`.title`), its tracking (`letter-spacing: -0.01em`) and the line of the subtitle (`.small`).
const TITLE: (f32, f32, f32) = (18.0, 24.0, -0.18);
const SUBTITLE_LINE: f32 = 16.0;

/// The action a checklist action becomes.
fn get_action(action: ChecklistAction) -> Option<OnboardingAction> {
    // Only the pane request exists in this window; Refresh has no button here
    match action {
        ChecklistAction::OpenPane(permission) => Some(OnboardingAction::OpenPane(permission)),
        ChecklistAction::Refresh => None,
    }
}

/// Whether Escape went down this frame.
fn get_escape(ui: &Ui) -> bool {
    ui.input(|i| i.key_pressed(Key::Escape))
}

/// A button of the window, the accent one when `primary`; reports a press.
fn pressed(ui: &mut Ui, draw: &OnboardingDraw<'_>, id: &str, key: &str, primary: bool) -> bool {
    let variant = match primary {
        true => ButtonVariant::Primary,
        false => ButtonVariant::Default,
    };
    button(ui, draw.theme, id, &draw.i18n.tr(key), variant, false, true).clicked()
}

/// The restart banner with its button; reports a press.
fn render_banner(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Option<OnboardingAction> {
    card(ui, draw.theme, |ui| {
        // The banner text is a status for screen readers, then the text and its button share a line
        let text = draw.i18n.tr("perm-onb-restart-banner");
        describe_ui(ui, accesskit::Role::Status, &text, "s-onboarding-restart");
        ui.horizontal(|ui| {
            ui.label(text);
            pressed(ui, draw, "s-onboarding-restart-now", "perm-onb-restart", true)
                .then_some(OnboardingAction::Restart)
        })
        .inner
    })
    .inner
}

/// The Skip and Continue buttons at the right end of their row, 8 px apart; either one finishes.
fn render_buttons(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Option<OnboardingAction> {
    let size = Vec2::new(ui.available_width(), H_MD);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        // From the right edge: Continue, then Skip
        let go = pressed(ui, draw, "s-onboarding-continue", "perm-onb-continue", true);
        let skip = pressed(ui, draw, "s-onboarding-skip", "perm-onb-skip", false);
        (skip || go).then_some(OnboardingAction::Finish)
    })
    .inner
}

/// The footer band (`.footer`): the panel colour, a 1 px line along its top, 12 px / 16 px of padding.
fn render_footer(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Option<OnboardingAction> {
    // The band holds one row of buttons; its line is painted over the top edge
    let p = draw.theme.palette();
    let width = ui.available_width();
    let band = egui::Frame::new()
        .fill(p.bg_panel)
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 13,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(width - 32.0);
            render_buttons(ui, draw)
        });
    let rect = band.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, p.border));
    band.inner
}

/// The title (18 px, 600, a 24 px line, a little closer) and the subtitle (12 px, secondary).
fn render_head(ui: &mut Ui, draw: &OnboardingDraw<'_>) {
    // The title first, then the subtitle under it
    let p = draw.theme.palette();
    let title = RichText::new(draw.i18n.tr("perm-onb-title"))
        .font(fonts::font(TITLE.0, 600))
        .line_height(Some(TITLE.1))
        .extra_letter_spacing(TITLE.2)
        .color(p.text);
    ui.label(title);
    let subtitle = RichText::new(draw.i18n.tr("perm-onb-subtitle"))
        .size(12.0)
        .line_height(Some(SUBTITLE_LINE))
        .color(p.text_secondary);
    ui.label(subtitle);
}

/// The rows of the permissions in their list.
fn render_rows(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Vec<OnboardingAction> {
    show_plain_list(ui, draw.theme, draw.i18n, (STYLE, draw.rows))
        .into_iter()
        .filter_map(get_action)
        .collect()
}

/// The room between the last block and the footer, so that the footer sits on the window's bottom edge.
fn render_gap(ui: &mut Ui) {
    ui.add_space((ui.available_height() - FOOTER_HEIGHT).max(0.0));
}

/// The body: head, rows, the restart banner when it is needed, and the footer.
fn render_body(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Vec<OnboardingAction> {
    // The blocks are 16 px apart
    ui.spacing_mut().item_spacing.y = GAP;
    render_head(ui, draw);
    let mut actions = render_rows(ui, draw);
    // The banner shows only after a grant that needs a restart
    actions.extend(draw.restart_needed.then(|| render_banner(ui, draw)).flatten());
    render_gap(ui);
    actions.extend(render_footer(ui, draw));
    actions
}

/// Draws the window body and returns what the user did.
pub fn show_onboarding(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Vec<OnboardingAction> {
    let mut actions = Vec::new();
    // Escape is the same as Skip
    actions.extend(get_escape(ui).then_some(OnboardingAction::Finish));
    ui.scope(|ui| {
        describe_ui(
            ui,
            accesskit::Role::Group,
            &draw.i18n.tr("perm-onb-title"),
            "s-new-01",
        );
        // 20 px of padding round everything
        let padded = egui::Frame::new()
            .inner_margin(PAD)
            .show(ui, |ui| render_body(ui, draw));
        actions.extend(padded.inner);
    });
    actions
}
