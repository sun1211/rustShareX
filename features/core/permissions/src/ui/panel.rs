//! The checklist inside the settings window's Checklist page, and the commands both permission windows send.
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/checklist/checklist-page.tsx` and `checklist.tsx`
//! (`useChecklist`: one refresh at a time, a read when the window regains focus).

use super::checklist::{ChecklistAction, ChecklistDraw, show_checklist, show_checklist_action};
use super::model::{Spin, checklist_rows, gained_focus};
use crate::rules::PermissionName;
use crate::state::PermissionsState;
use serde_json::json;
use std::cell::Cell;
use sx_kernel::ReadView;
use sx_kernel::i18n::I18n;
use sx_shell::panels::{PagePanel, PanelEvent};
use sx_ui_kit::theme::Theme;

/// What a window remembers between frames: the refresh spin and whether it had the focus.
#[derive(Default)]
pub struct Memory {
    spin: Cell<Spin>,
    focused: Cell<bool>,
    /// The page has been drawn once: it asked for its first read (plan v6 card S1, decision D15).
    drawn: Cell<bool>,
}

/// The `permissions.refresh` request built from the state's own inputs, so a re-read keeps the checklist's shape.
pub fn refresh_event(state: &PermissionsState) -> PanelEvent {
    PanelEvent::Run {
        id: "permissions.refresh".to_owned(),
        params: json!({ "os": state.os, "inputs": state.inputs }),
    }
}

/// The `permissions.open_settings` request of one permission.
pub fn open_event(permission: PermissionName) -> PanelEvent {
    PanelEvent::Run {
        id: "permissions.open_settings".to_owned(),
        params: json!({ "permission": permission }),
    }
}

/// The current time in milliseconds on the UI clock.
pub fn now_ms(ui: &egui::Ui) -> u64 {
    ui.input(|i| (i.time * 1000.0) as u64)
}

impl Memory {
    /// True on the first frame the page is drawn, false after: the page asks for a read then, whether or not its window has the
    /// focus (the start-up read leaves the FFmpeg lookup out, so the page that shows the FFmpeg row asks for it).
    pub fn first_draw(&self) -> bool {
        !self.drawn.replace(true)
    }

    /// Whether the window came back to the front this frame; remembers the answer for the next.
    pub fn focus_gained(&self, ui: &egui::Ui) -> bool {
        // A window that does not report its focus counts as focused
        let is_focused = ui.input(|i| i.viewport().focused.unwrap_or(true));
        let gained = gained_focus(self.focused.get(), is_focused);
        self.focused.set(is_focused);
        gained
    }

    /// Whether the refresh icon turns at `now`; keeps the frames coming while it does.
    pub fn spinning(&self, ui: &egui::Ui, revision: u64) -> bool {
        let mut spin = self.spin.get();
        let on = spin.spinning(now_ms(ui), revision);
        self.spin.set(spin);
        // The icon turns on its own clock: ask for the next frame
        if on {
            sx_ui_kit::repaint::animate(ui.ctx(), sx_ui_kit::repaint::SPINNER_PERIOD);
        }
        on
    }

    /// Notes a press of Refresh: true when a read must start.
    pub fn press(&self, ui: &egui::Ui, revision: u64) -> bool {
        let mut spin = self.spin.get();
        let start = spin.press(now_ms(ui), revision);
        self.spin.set(spin);
        start
    }
}

/// The permissions panel of the settings window.
#[derive(Default)]
pub struct ChecklistPanel {
    memory: Memory,
}

impl ChecklistPanel {
    /// The events one action becomes.
    fn events_of(
        &self,
        ui: &egui::Ui,
        state: &PermissionsState,
        action: ChecklistAction,
    ) -> Option<PanelEvent> {
        // Refresh reads once per spin; a pane request opens the OS page
        match action {
            ChecklistAction::Refresh => self
                .memory
                .press(ui, state.revision)
                .then(|| refresh_event(state)),
            ChecklistAction::OpenPane(permission) => Some(open_event(permission)),
        }
    }
}

/// The permissions state a frame reads, or the empty one before the first read.
fn get_state(view: &ReadView) -> PermissionsState {
    view.get::<PermissionsState>()
        .map(|s| (*s).clone())
        .unwrap_or_default()
}

impl PagePanel for ChecklistPanel {
    fn show(&self, ui: &mut egui::Ui, theme: &Theme, i18n: &I18n, view: &ReadView) -> Vec<PanelEvent> {
        // Nothing to show before the first read
        let state = get_state(view);
        let mut events = Vec::new();
        // The first draw reads (it brings the FFmpeg row), and coming back to the window reads again, both without a spin; both
        // questions are asked every frame so neither memory is skipped
        let (first, gained) = (self.memory.first_draw(), self.memory.focus_gained(ui));
        events.extend((first || gained).then(|| refresh_event(&state)));
        let rows = checklist_rows(&state.items);
        // The Refresh icon is the heading's: the body never spins
        let draw = ChecklistDraw {
            theme,
            i18n,
            rows: &rows,
            spinning: false,
        };
        // One event per action the list reported
        for action in show_checklist(ui, &draw) {
            events.extend(self.events_of(ui, &state, action));
        }
        events
    }

    fn action(&self, ui: &mut egui::Ui, theme: &Theme, i18n: &I18n, view: &ReadView) -> Vec<PanelEvent> {
        let state = get_state(view);
        let draw = ChecklistDraw {
            theme,
            i18n,
            rows: &[],
            spinning: self.memory.spinning(ui, state.revision),
        };
        // The Refresh button sits in the card's heading
        show_checklist_action(ui, &draw)
            .into_iter()
            .flat_map(|action| self.events_of(ui, &state, action))
            .collect()
    }
}
