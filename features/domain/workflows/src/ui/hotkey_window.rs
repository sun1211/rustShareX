//! The hotkey settings window as the shell's window content: reads the list, draws it, reports the changes.
//!
//! Original: `HotkeySettingsControl`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/hotkey-settings.tsx`.
use super::hotkey_render::{HotkeyDraw, show_hotkeys};
use super::hotkey_rows::{HotkeyRow, build_hotkey_rows};
use super::hotkey_state::{HotkeyAction, HotkeyCommand, HotkeyState};
use super::job_picker::{JobCategory, job_categories};
use crate::state::WorkflowsState;
use serde_json::{Value, json};
use sx_contracts::origin::Origin;
use sx_contracts::shared::hotkey_status::HotkeyStatus;
use sx_hotkeys_model::HotkeyPlatform;
use sx_kernel::Request;
use sx_shell::intents::{Intent, Intents};
use sx_shell::kinds::ViewportKind;
use sx_shell::windows::{WindowContent, WindowCx};

/// The window content registered for `ViewportKind::HotkeySettings`.
pub struct HotkeySettingsWindow {
    state: HotkeyState,
    categories: Vec<JobCategory>,
    platform: HotkeyPlatform,
    job_enabled: Box<dyn Fn(&str) -> bool>,
}

impl HotkeySettingsWindow {
    /// A window for a platform; `job_enabled` answers whether a job can run there.
    pub fn new(platform: HotkeyPlatform, job_enabled: Box<dyn Fn(&str) -> bool>) -> Self {
        Self {
            state: HotkeyState::default(),
            categories: job_categories(),
            platform,
            job_enabled,
        }
    }
}

/// The command and parameters of a change.
pub fn request_of(command: &HotkeyCommand) -> (&'static str, Value) {
    // One command id per change
    match command {
        HotkeyCommand::Add => ("workflows.add", json!({ "job": null })),
        HotkeyCommand::Remove(index) => ("workflows.remove", json!({ "index": index })),
        HotkeyCommand::Duplicate(index) => ("workflows.duplicate", json!({ "index": index })),
        HotkeyCommand::Move { from, to } => ("workflows.move", json!({ "from": from, "to": to })),
        HotkeyCommand::SetJob { index, job } => ("workflows.set_job", json!({ "index": index, "job": job })),
        HotkeyCommand::Bind { index, binding } => (
            "workflows.set_binding",
            json!({
                "index": index,
                "key": binding.key,
                "ctrl": binding.modifiers.ctrl,
                "shift": binding.modifiers.shift,
                "alt": binding.modifiers.alt,
                "meta": binding.modifiers.meta,
            }),
        ),
        HotkeyCommand::Clear(index) => ("workflows.clear_binding", json!({ "index": index })),
        // The command takes no params: an empty map is refused, `null` is "none"
        HotkeyCommand::Reset => ("workflows.reset_defaults", json!(null)),
        HotkeyCommand::Ignore(ignore) => ("hotkeys.set_ignore", json!({ "ignore": ignore })),
        HotkeyCommand::EditTask(index) => ("workflows.edit_task", json!({ "index": index })),
        HotkeyCommand::EnableHotkeys => ("hotkeys.toggle_disabled", json!(null)),
    }
}

/// Pushes the intents of `commands`, in order.
pub fn push_commands(commands: &[HotkeyCommand], intents: &mut Intents) {
    // One round per change, in the order the user made them
    for command in commands {
        let (id, params) = request_of(command);
        intents.push(Intent::Run(Request::new(id, Origin::Ui).params(params)));
        // Editing a task also opens its window
        if matches!(command, HotkeyCommand::EditTask(_)) {
            intents.push(Intent::OpenViewport(ViewportKind::TaskSettings));
        }
    }
}

impl WindowContent for HotkeySettingsWindow {
    fn show(&mut self, ui: &mut egui::Ui, cx: &mut WindowCx<'_>) {
        // The list and the registration results in the store
        let list = cx.view.get::<WorkflowsState>().map(|s| s.workflows.clone());
        let status = cx.view.get::<HotkeyStatus>();
        let outcomes = status.map(|s| s.outcomes.clone()).unwrap_or_default();
        let rows: Vec<HotkeyRow> = build_hotkey_rows(&list.unwrap_or_default(), &outcomes, self.platform);
        // What one frame reads
        let draw = HotkeyDraw {
            theme: cx.theme,
            i18n: cx.i18n,
            rows: &rows,
            state: &self.state,
            categories: &self.categories,
            job_enabled: &*self.job_enabled,
            hotkeys_enabled: status.is_none_or(|s| s.enabled),
        };
        // Draw, then apply the actions to the memory and send the changes on
        let actions: Vec<HotkeyAction> = show_hotkeys(ui, &draw);
        let commands: Vec<HotkeyCommand> = actions
            .into_iter()
            .flat_map(|a| self.state.apply(a, rows.len()))
            .collect();
        push_commands(&commands, cx.intents);
    }
}
