//! What the hotkey window remembers between frames and the commands its actions become.
//!
//! Original: `HotkeySettingsControl`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/hotkey-settings.tsx`.
use sx_hotkeys_model::{HotkeyBinding, RecorderKeyEvent, RecorderResult, record_hotkey};

/// One thing the user did in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyAction {
    /// A row was chosen.
    Select(usize),
    /// Add was pressed.
    Add,
    /// Remove was pressed.
    Remove,
    /// Edit task… was pressed.
    EditTask,
    /// Duplicate was pressed.
    Duplicate,
    /// Up was pressed.
    MoveUp,
    /// Down was pressed.
    MoveDown,
    /// Reset… was pressed.
    AskReset,
    /// The reset was confirmed.
    ConfirmReset,
    /// The reset was cancelled.
    CancelReset,
    /// The job button of a row was pressed.
    OpenJobMenu(usize),
    /// A category of the job menu was pressed.
    OpenCategory(&'static str),
    /// A job was chosen.
    PickJob(String),
    /// The key button of a row was pressed.
    StartRecording(usize),
    /// A key went down while recording.
    Key(RecorderKeyEvent),
    /// The key button lost the focus.
    Blur,
    /// "Enable hotkeys" was pressed.
    EnableHotkeys,
}

/// A change the window asks the feature for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyCommand {
    /// Append a workflow.
    Add,
    /// Remove the workflow at the position.
    Remove(usize),
    /// Duplicate the workflow at the position.
    Duplicate(usize),
    /// Move a workflow.
    Move {
        /// Where it is.
        from: usize,
        /// Where it goes.
        to: usize,
    },
    /// Change a job.
    SetJob {
        /// The workflow.
        index: usize,
        /// The job name.
        job: String,
    },
    /// Give a workflow a hotkey.
    Bind {
        /// The workflow.
        index: usize,
        /// The hotkey.
        binding: HotkeyBinding,
    },
    /// Remove the hotkey of a workflow.
    Clear(usize),
    /// Rebuild the default list.
    Reset,
    /// Tell the hotkey service to ignore (true) or handle (false) hotkeys: recording a key must not run a job.
    Ignore(bool),
    /// Open the task settings of a workflow.
    EditTask(usize),
    /// Switch the hotkeys on again.
    EnableHotkeys,
}

/// The open job menu of a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobMenu {
    /// The row the menu changes.
    pub row: usize,
    /// The category on show, if any.
    pub category: Option<&'static str>,
}

/// The window's memory.
#[derive(Clone, Debug, Default)]
pub struct HotkeyState {
    /// The chosen row.
    pub selected: Option<usize>,
    /// The row whose hotkey is being recorded.
    pub recording: Option<usize>,
    /// The job menu, when open.
    pub menu: Option<JobMenu>,
    /// The reset confirmation is up.
    pub confirm_reset: bool,
}

impl HotkeyState {
    /// Applies an action to the memory over a list of `len` rows and returns the changes it asks for.
    pub fn apply(&mut self, action: HotkeyAction, len: usize) -> Vec<HotkeyCommand> {
        // One handler per action
        match action {
            HotkeyAction::Select(row) => {
                self.selected = Some(row);
                Vec::new()
            }
            HotkeyAction::Add => {
                // The new workflow lands last and is chosen
                self.selected = Some(len);
                vec![HotkeyCommand::Add]
            }
            HotkeyAction::Remove => self.remove(),
            HotkeyAction::EditTask => self.selected.map(HotkeyCommand::EditTask).into_iter().collect(),
            HotkeyAction::Duplicate => self.selected.map(HotkeyCommand::Duplicate).into_iter().collect(),
            HotkeyAction::MoveUp => self.shift(-1, len),
            HotkeyAction::MoveDown => self.shift(1, len),
            HotkeyAction::AskReset => {
                self.confirm_reset = true;
                Vec::new()
            }
            HotkeyAction::ConfirmReset => {
                self.confirm_reset = false;
                self.selected = None;
                vec![HotkeyCommand::Reset]
            }
            HotkeyAction::CancelReset => {
                self.confirm_reset = false;
                Vec::new()
            }
            HotkeyAction::OpenJobMenu(row) => {
                // A second press on the same row closes its menu
                let same = self.menu.as_ref().is_some_and(|m| m.row == row);
                self.menu = (!same).then_some(JobMenu { row, category: None });
                Vec::new()
            }
            HotkeyAction::OpenCategory(id) => {
                // Only one category shows at a time
                if let Some(menu) = self.menu.as_mut() {
                    menu.category = Some(id);
                }
                Vec::new()
            }
            HotkeyAction::PickJob(job) => self.pick(job),
            HotkeyAction::StartRecording(row) => self.start(row),
            HotkeyAction::Key(event) => self.record(&event),
            HotkeyAction::Blur => self.stop(),
            HotkeyAction::EnableHotkeys => vec![HotkeyCommand::EnableHotkeys],
        }
    }

    /// Removes the chosen row; nothing is chosen afterwards.
    fn remove(&mut self) -> Vec<HotkeyCommand> {
        // After a removal the position is stale, so the choice is dropped
        let removed = self.selected.take();
        removed.map(HotkeyCommand::Remove).into_iter().collect()
    }

    /// Moves the chosen row by `step` and keeps it chosen at its new place.
    fn shift(&mut self, step: isize, len: usize) -> Vec<HotkeyCommand> {
        // Nothing chosen, nothing to move
        let Some(from) = self.selected else {
            return Vec::new();
        };
        let to = from.checked_add_signed(step).filter(|to| *to < len);
        // The selection follows the row
        self.selected = to.or(self.selected);
        to.map(|to| HotkeyCommand::Move { from, to })
            .into_iter()
            .collect()
    }

    /// Changes the job of the row whose menu is open and closes the menu.
    fn pick(&mut self, job: String) -> Vec<HotkeyCommand> {
        let menu = self.menu.take();
        menu.map(|m| HotkeyCommand::SetJob { index: m.row, job })
            .into_iter()
            .collect()
    }

    /// Starts recording on a row; the hotkey service stops running jobs meanwhile.
    fn start(&mut self, row: usize) -> Vec<HotkeyCommand> {
        self.selected = Some(row);
        // Switching rows keeps the service silent: one `Ignore(true)` is enough
        let was = self.recording.replace(row);
        was.is_none()
            .then_some(HotkeyCommand::Ignore(true))
            .into_iter()
            .collect()
    }

    /// Stops recording and lets the hotkey service run jobs again.
    fn stop(&mut self) -> Vec<HotkeyCommand> {
        let was = self.recording.take();
        was.map(|_| HotkeyCommand::Ignore(false)).into_iter().collect()
    }

    /// Handles a key while recording: a hotkey binds, Esc clears, a lone modifier keeps waiting.
    fn record(&mut self, event: &RecorderKeyEvent) -> Vec<HotkeyCommand> {
        // Not recording, nothing to do
        let Some(index) = self.recording else {
            return Vec::new();
        };
        // What the recorder makes of the key
        let change = match record_hotkey(event) {
            RecorderResult::Binding(binding) | RecorderResult::ModifierOnly(binding) => {
                HotkeyCommand::Bind { index, binding }
            }
            RecorderResult::Clear => HotkeyCommand::Clear(index),
            // A key the recorder ignores changes nothing
            RecorderResult::Ignored => return Vec::new(),
        };
        // The change comes first, then the service is let loose again
        let mut commands = vec![change];
        commands.extend(self.stop());
        commands
    }
}
