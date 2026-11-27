//! The rows of the hotkey list: label, status, custom marker and conflict flag of every workflow.
//!
//! Original: `HotkeySettingsControl` rows. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/hotkey-rows.ts`.
use crate::rules;
use sx_config::workflows::list::is_edited_workflow;
use sx_contracts::shared::hotkey_status::HotkeyOutcome;
use sx_hotkeys_model::{
    HotkeyBinding, HotkeyEntry, HotkeyModifiers, HotkeyPlatform, display_binding, find_conflicts,
    is_valid_binding,
};
use sx_sharex_json::Value;

/// Whether a workflow's hotkey is live.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowStatus {
    /// The OS accepted it.
    Registered,
    /// The OS refused it.
    Failed,
    /// No usable key, or not registered yet.
    NotConfigured,
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyRow {
    /// Position in the workflow list.
    pub index: usize,
    /// The job name.
    pub job: String,
    /// The hotkey.
    pub binding: HotkeyBinding,
    /// The key button text ("None" when unset).
    pub label: String,
    /// Registration state.
    pub status: RowStatus,
    /// The workflow overrides some default.
    pub custom: bool,
    /// Another enabled workflow uses the same hotkey.
    pub conflict: bool,
}

/// The text of a hotkey button: the platform label, "None" when there is no hotkey.
pub fn hotkey_label(binding: &HotkeyBinding, platform: HotkeyPlatform) -> String {
    // A Windows/Command key alone is a hotkey too
    if binding.key.is_empty() && binding.modifiers.meta {
        return if platform == HotkeyPlatform::Macos {
            "⌘"
        } else {
            "Win"
        }
        .to_owned();
    }
    let label = display_binding(binding, platform);
    // No usable key reads "None"
    if label.is_empty() {
        "None".to_owned()
    } else {
        label
    }
}

/// The binding stored in a workflow.
fn binding_of(workflow: &Value) -> HotkeyBinding {
    let b = rules::binding_in(workflow);
    HotkeyBinding {
        key: b.key,
        modifiers: HotkeyModifiers {
            ctrl: b.ctrl,
            shift: b.shift,
            alt: b.alt,
            meta: b.meta,
        },
    }
}

/// The rows of the list. `outcomes` is the registration result per workflow (the hotkeys feature's view).
pub fn build_hotkey_rows(
    list: &[Value],
    outcomes: &[HotkeyOutcome],
    platform: HotkeyPlatform,
) -> Vec<HotkeyRow> {
    let bindings: Vec<HotkeyBinding> = list.iter().map(binding_of).collect();
    // Conflicts are found over the whole list at once
    let entries: Vec<HotkeyEntry> = list
        .iter()
        .zip(&bindings)
        .enumerate()
        .map(|(i, (w, b))| HotkeyEntry {
            id: i.to_string(),
            job: rules::job_of(w).to_owned(),
            binding: b.clone(),
            enabled: true,
        })
        .collect();
    let clashing: Vec<String> = find_conflicts(&entries).into_iter().flat_map(|c| c.ids).collect();
    list.iter()
        .zip(bindings)
        .enumerate()
        .map(|(index, (workflow, binding))| {
            // An unusable binding is never registered, whatever the host said
            let status = match outcomes.get(index) {
                _ if !is_valid_binding(&binding) => RowStatus::NotConfigured,
                Some(HotkeyOutcome::Registered) => RowStatus::Registered,
                Some(HotkeyOutcome::Failed) => RowStatus::Failed,
                _ => RowStatus::NotConfigured,
            };
            HotkeyRow {
                index,
                job: rules::job_of(workflow).to_owned(),
                label: hotkey_label(&binding, platform),
                binding,
                status,
                custom: is_edited_workflow(workflow),
                conflict: clashing.contains(&index.to_string()),
            }
        })
        .collect()
}
