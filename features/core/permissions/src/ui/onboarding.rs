//! Draws the onboarding window: the permission rows, the restart banner and the Skip and Continue buttons.
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/onboarding/onboarding.tsx`. Every `if` and `match` arm below
//! is one `render_*` call or a `get_*` helper.

use super::checklist::{ChecklistAction, RowCx, RowStyle, render_row};
use super::model::Row;
use crate::rules::PermissionName;
use egui::{Key, RichText, Ui, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::describe_ui;
use sx_ui_kit::theme::Theme;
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
    list: false,
};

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

/// A plain button of the window; reports a press.
fn pressed(ui: &mut Ui, draw: &OnboardingDraw<'_>, id: &str, key: &str, primary: bool) -> bool {
    let variant = ButtonVariant::Default;
    button(ui, draw.theme, id, &draw.i18n.tr(key), variant, primary, true).clicked()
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

/// The Skip and Continue buttons; either one finishes.
fn render_footer(ui: &mut Ui, draw: &OnboardingDraw<'_>) -> Option<OnboardingAction> {
    ui.horizontal(|ui| {
        let skip = pressed(ui, draw, "s-onboarding-skip", "perm-onb-skip", false);
        let go = pressed(ui, draw, "s-onboarding-continue", "perm-onb-continue", true);
        (skip || go).then_some(OnboardingAction::Finish)
    })
    .inner
}

/// The title and the subtitle.
fn render_head(ui: &mut Ui, draw: &OnboardingDraw<'_>) {
    let p = draw.theme.palette();
    ui.heading(draw.i18n.tr("perm-onb-title"));
    ui.label(RichText::new(draw.i18n.tr("perm-onb-subtitle")).color(p.text_secondary));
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
        render_head(ui, draw);
        let cx = RowCx {
            theme: draw.theme,
            i18n: draw.i18n,
            style: STYLE,
        };
        // One card per permission
        for row in draw.rows {
            actions.extend(render_row(ui, &cx, row).and_then(get_action));
        }
        // The banner shows only after a grant that needs a restart
        actions.extend(draw.restart_needed.then(|| render_banner(ui, draw)).flatten());
        actions.extend(render_footer(ui, draw));
    });
    actions
}
