//! The shell's window content of the update question (S-COM-08).
//!
//! Original: `UpdateMessageWindow`. Ported from: `$TS update-message-window.tsx` and `update-host.ts`: the store says when
//! the window is open (the whole question and install); Yes, No and the changelog link run commands; closing the OS
//! window is the answer No (original `Closing`: `DialogResult.None` becomes `No`).

use super::model::view_of;
use super::render::{Look, UpdateAction, render_update};
use crate::state::UpdateState;
use egui::Ui;
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};

/// The window content registered for the update-available window.
#[derive(Default)]
pub struct UpdateWindow;

impl UpdateWindow {
    /// The content of a closed window.
    pub fn new() -> Self {
        Self
    }
}

/// The command an action runs, and its params.
fn get_command(action: UpdateAction) -> (&'static str, serde_json::Value) {
    // Yes and No answer the question; the link asks for the page of the question on screen
    match action {
        UpdateAction::Yes => ("update.answer", json!({ "yes": true })),
        UpdateAction::No => ("update.answer", json!({ "yes": false })),
        UpdateAction::OpenChangelog => ("update.open_changelog", json!({})),
    }
}

/// Asks the update manager for what the user did.
fn push_action(intents: &mut Intents, action: UpdateAction) {
    let (id, params) = get_command(action);
    intents.push(Intent::Run(Request::new(id, Origin::Ui).params(params)));
}

impl WindowContent for UpdateWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // The OS close button is the answer No
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            push_action(cx.intents, UpdateAction::No);
        }
        let state = cx.view.get::<UpdateState>();
        // Nothing asked (the flow ended): the shell closes the window, there is nothing to draw
        let Some(view) = state.and_then(view_of) else {
            return;
        };
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // One action per frame at most
        if let Some(action) = render_update(ui, &look, &view) {
            push_action(cx.intents, action);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        // Open for the whole question and the install that follows; closed when the flow ends
        Some(view.get::<UpdateState>().is_some_and(|s| s.window_open))
    }
}
