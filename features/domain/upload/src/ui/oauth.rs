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
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, DialogHead, DialogWindowSpec, HeadTile, TileTone, dialog_window,
    footer_buttons, progress_bar,
};

/// The title of the OS window (`configure` has no translations at hand, so this is the English text of the design).
const TITLE: &str = "ShareX - Authorization";

/// The id of a part of the window (`s-dest-02-<part>`).
fn part_id(part: &str) -> String {
    a11y::make_id(&["dest", "02", part])
}

/// The line height of the dialog's text (`.dlg-body`).
const TEXT_LINE: f32 = 18.0;

/// The waiting text, on the dialog's 18 px line.
fn render_waiting_text(ui: &mut Ui, i18n: &I18n) {
    let words = egui::RichText::new(i18n.tr("dest-waiting-text")).line_height(Some(TEXT_LINE));
    let text = ui.label(words);
    a11y::annotate(ui.ctx(), &text, &part_id("text"));
}

/// The indeterminate bar, as wide as the body.
fn render_waiting_bar(ui: &mut Ui, theme: &Theme) {
    let width = ui.available_width();
    progress_bar(ui, theme, &part_id("progress"), None, width);
}

/// Cancel at the right of the footer; true when pressed.
fn render_cancel(ui: &mut Ui, theme: &Theme, i18n: &I18n, opened: bool) -> bool {
    let (id, label) = (part_id("cancel"), i18n.tr("common-cancel"));
    let cancel = ConfirmButton {
        id: &id,
        label: &label,
        icon: None,
        variant: ButtonVariant::Default,
    };
    footer_buttons(ui, theme, &[cancel], None, opened).is_some()
}

/// Draws the window as the old dialog (a shield tile and "Authorization", the text over the bar, Cancel in the footer) and
/// says whether the user asked to cancel (the button or Escape).
pub fn show_authorization(ui: &mut Ui, theme: &Theme, i18n: &I18n) -> bool {
    let (title, head, tile) = (
        i18n.tr("dest-waiting-title"),
        i18n.tr("dest-waiting-head"),
        part_id("tile"),
    );
    // The frame is the whole window: it publishes the root id and takes Escape as a cancel
    let spec = DialogWindowSpec {
        id: ViewportKind::OauthListener.root_a11y_id(),
        title: &title,
        head: Some(DialogHead {
            text: &head,
            text_id: None,
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::ShieldCheck,
                tone: TileTone::Accent,
                id: Some(&tile),
                label: "shield",
            }),
        }),
        dismissable: true,
        footer: true,
    };
    // The window is the old dialog card, so it has the card's colour, not the colour of a page
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, theme.palette().bg_elevated);
    let outcome = dialog_window(
        ui,
        theme,
        &spec,
        |ui, _| {
            render_waiting_text(ui, i18n);
            render_waiting_bar(ui, theme);
        },
        |ui, opened| render_cancel(ui, theme, i18n, opened),
    );
    // Either the button or Escape cancels
    outcome.foot == Some(true) || outcome.cancelled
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
