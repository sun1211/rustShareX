//! Duplicate detection between hotkeys.
//!
//! Ported from: `$TS packages/core/src/features/hotkeys/conflicts.ts`.
use crate::binding::HotkeyBinding;
use crate::binding::is_valid_binding;

/// One hotkey of the settings list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyEntry {
    /// Workflow id or any stable key.
    pub id: String,
    /// The job name the hotkey runs ("PrintScreen", "RectangleRegion"...).
    pub job: String,
    /// The hotkey.
    pub binding: HotkeyBinding,
    /// Disabled entries never conflict.
    pub enabled: bool,
}

/// A binding used by more than one enabled entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyConflict {
    /// The shared binding.
    pub binding: HotkeyBinding,
    /// The entries that use it, in list order.
    pub ids: Vec<String>,
}

/// Bindings used by more than one enabled entry. Unset and invalid bindings never conflict.
pub fn find_conflicts(entries: &[HotkeyEntry]) -> Vec<HotkeyConflict> {
    let mut groups: Vec<HotkeyConflict> = Vec::new();
    // Group enabled, valid bindings; entries sharing a binding end up in the same group
    for entry in entries {
        // Disabled entries and unset/invalid bindings can never conflict
        if !entry.enabled || !is_valid_binding(&entry.binding) {
            continue;
        }
        // The first entry with a binding opens a group; later ones join it
        match groups.iter_mut().find(|g| g.binding == entry.binding) {
            Some(group) => group.ids.push(entry.id.clone()),
            None => groups.push(HotkeyConflict {
                binding: entry.binding.clone(),
                ids: vec![entry.id.clone()],
            }),
        }
    }
    // Only groups with more than one entry are conflicts
    groups.retain(|g| g.ids.len() > 1);
    groups
}

/// The entry that would clash if `candidate` were assigned to `self_id` (for the hotkey dialog).
pub fn find_conflict_for<'a>(
    entries: &'a [HotkeyEntry],
    self_id: &str,
    candidate: &HotkeyBinding,
) -> Option<&'a HotkeyEntry> {
    // An unset or invalid candidate clashes with nothing
    if !is_valid_binding(candidate) {
        return None;
    }
    // Another enabled entry with the same binding
    entries
        .iter()
        .find(|e| e.id != self_id && e.enabled && e.binding == *candidate)
}
