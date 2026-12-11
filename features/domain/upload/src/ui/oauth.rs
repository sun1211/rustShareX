//! The authorization window (S-DEST-02): "ShareX - Authorization", shown while the browser sign-in of a Google account runs. It says
//! it is waiting, shows an indeterminate bar and offers Cancel; it closes when the sign-in ends (success, failure or cancel).
//!
//! Original: `OAuthListenerWindow`. Ported from: `$TS editors.tsx` (`renderWaiting`, a dialog over the destination settings page).

use crate::state::UploadState;
use egui::{Ui, ViewportBuilder};
use serde_json::Value;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::ViewportKind;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, DialogOutcome, button, progress_bar, window_frame};

/// The title of the OS window (`configure` has no translations at hand, so this is the English text of the design).
const TITLE: &str = "ShareX - Authorization";

/// Margin between the window's edge and its content, in points.
const MARGIN: f32 = 16.0;

/// Width of the indeterminate bar: the 500 point window less the margin on both sides.
const BAR_WIDTH: f32 = 468.0;

/// Space between the text, the bar and Cancel, in points.
const GAP: f32 = 12.0;

/// The id of a part of the window (`s-dest-02-<part>`).
fn part_id(part: &str) -> String {
    a11y::make_id(&["dest", "02", part])
}

/// The waiting text.
fn render_waiting_text(ui: &mut Ui, i18n: &I18n) {
    let text = ui.label(i18n.tr("dest-waiting-text"));
    a11y::annotate(ui.ctx(), &text, &part_id("text"));
}

/// The indeterminate bar.
fn render_waiting_bar(ui: &mut Ui, theme: &Theme) {
    progress_bar(ui, theme, &part_id("progress"), None, BAR_WIDTH);
}

/// Cancel; true when pressed.
fn render_cancel(ui: &mut Ui, theme: &Theme, i18n: &I18n) -> bool {
    button(
        ui,
        theme,
        &part_id("cancel"),
        &i18n.tr("common-cancel"),
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
}

/// The frame of the window with its text, bar and Cancel; true when Cancel was pressed.
fn render_frame(ui: &mut Ui, theme: &Theme, i18n: &I18n) -> DialogOutcome<bool> {
    let title = i18n.tr("dest-waiting-title");
    // The frame is the whole window: it publishes the root id and takes Escape as a cancel
    window_frame(
        ui,
        ViewportKind::OauthListener.root_a11y_id(),
        &title,
        true,
        |ui| {
            // The text, then the bar, then Cancel, a gap apart
            render_waiting_text(ui, i18n);
            ui.add_space(GAP);
            render_waiting_bar(ui, theme);
            ui.add_space(GAP);
            render_cancel(ui, theme, i18n)
        },
    )
}

/// Draws the window and says whether the user asked to cancel (the button or Escape).
pub fn show_authorization(ui: &mut Ui, theme: &Theme, i18n: &I18n) -> bool {
    // The content keeps its distance from the window's edge
    let outcome = egui::Frame::new()
        .inner_margin(MARGIN)
        .show(ui, |ui| render_frame(ui, theme, i18n))
        .inner;
    // Either the button or Escape cancels
    outcome.inner || outcome.cancelled
}

/// Whether the store says a browser sign-in is being waited for.
fn is_waiting(view: &ReadView) -> bool {
    view.get::<UploadState>().is_some_and(|s| s.authorizing.is_some())
}

/// The request that stops the wait.
fn cancel_intent() -> Intent {
    Intent::Run(Request::new("upload.account.cancel", Origin::Ui).params(Value::Null))
}

/// The window content: open while a sign-in waits, Cancel and the close button stop it.
#[derive(Default)]
pub struct OAuthListenerWindow;

impl WindowContent for OAuthListenerWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // The sign-in ended: the shell closes the window on its next frame, so nothing is drawn meanwhile
        if !is_waiting(cx.view) {
            return;
        }
        // The OS close button is a Cancel too
        let closed = ui.ctx().input(|i| i.viewport().close_requested());
        let cancelled = show_authorization(ui, cx.theme, cx.i18n);
        // One cancel request per press
        if cancelled || closed {
            cx.intents.push(cancel_intent());
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        Some(is_waiting(view))
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        // A fixed window: the design gives only its width, the height follows the content
        builder.with_title(TITLE).with_resizable(false)
    }
}
