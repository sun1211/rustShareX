//! The onboarding window as the shell's window content (S-NEW-01).
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/onboarding/onboarding.tsx` and the start-up decision of
//! `apps/desktop/src/main/index.ts`: the store says when the window opens; Continue, Skip and Escape finish it.

use super::model::{ScreenWatch, onboarding_rows};
use super::onboarding::{OnboardingAction, OnboardingDraw, show_onboarding};
use super::panel::{Memory, open_event, refresh_event};
use crate::state::PermissionsState;
use serde_json::json;
use std::cell::Cell;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::{Intent, Intents};
use sx_shell::panels::PanelEvent;
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};

/// The window content registered for `ViewportKind::Onboarding`.
#[derive(Default)]
pub struct OnboardingWindow {
    memory: Memory,
    watch: ScreenWatch,
    /// The user finished: the window stays closed until the store stops asking, so it does not reopen at once.
    dismissed: Cell<bool>,
}

/// The intent of a panel event.
fn intent_of(event: PanelEvent) -> Intent {
    // One intent per kind of event
    match event {
        PanelEvent::Run { id, params } => Intent::Run(Request::new(id, Origin::Ui).params(params)),
        PanelEvent::Open(kind) => Intent::OpenViewport(kind),
    }
}

impl OnboardingWindow {
    /// Pushes what an action asks for.
    fn apply(&self, action: OnboardingAction, intents: &mut Intents) {
        // One round per action
        match action {
            OnboardingAction::OpenPane(permission) => intents.push(intent_of(open_event(permission))),
            OnboardingAction::Finish => self.finish(intents),
            OnboardingAction::Restart => {
                self.finish(intents);
                intents.push(Intent::Restart);
            }
        }
    }

    /// Marks the onboarding done and lets the window close.
    fn finish(&self, intents: &mut Intents) {
        self.dismissed.set(true);
        intents.push(Intent::Run(
            Request::new("permissions.mark_onboarding_done", Origin::Ui).params(json!({})),
        ));
    }
}

impl WindowContent for OnboardingWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        let state = cx
            .view
            .get::<PermissionsState>()
            .map(|s| (*s).clone())
            .unwrap_or_default();
        // Coming back from System Settings reads again
        if self.memory.focus_gained(ui) {
            cx.intents.push(intent_of(refresh_event(&state)));
        }
        let rows = onboarding_rows(&state.items);
        let draw = OnboardingDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            rows: &rows,
            restart_needed: self.watch.observe(&state.items),
        };
        // One round per action
        for action in show_onboarding(ui, &draw) {
            self.apply(action, cx.intents);
        }
        // The OS close button finishes the onboarding like the Finish button, so it does not come back
        if is_close_requested(ui) {
            self.finish(cx.intents);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let asked = view.get::<PermissionsState>().is_some_and(|s| s.show_onboarding);
        // The store stopped asking: the next ask is a new one
        if !asked {
            self.dismissed.set(false);
        }
        Some(asked && !self.dismissed.get())
    }
}
