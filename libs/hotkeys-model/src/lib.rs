//! Hotkey model: the original's key codes, bindings, accelerator and `global-hotkey` conversion, per-OS defaults,
//! conflict detection, the hotkey recorder and the editor's tool-hotkey rules. Registration is not here (R4-04).
//!
//! Original: `HotkeyManager.GetDefaultHotkeyList`, `InputKey`, `HotkeySelectionControl`, `ToolbarHotkeyHelper`.
//! Ported from: `$TS packages/core/src/features/hotkeys/` and `features/editor/hotkeys.ts`.
#![forbid(unsafe_code)]

mod accelerator;
mod binding;
mod conflicts;
mod defaults;
mod editor_shortcuts;
mod keys;
mod recorder;
mod tool_hotkeys;

pub use accelerator::{
    HotkeyPlatform, display_binding, from_accelerator, global_hotkey_code, to_accelerator,
};
pub use binding::{
    HotkeyBinding, HotkeyModifiers, NO_MODIFIERS, binding_from_input_key, format_input_key,
    input_key_from_binding, is_valid_binding, parse_input_key,
};
pub use conflicts::{HotkeyConflict, HotkeyEntry, find_conflict_for, find_conflicts};
pub use defaults::{DefaultHotkey, default_hotkeys};
pub use editor_shortcuts::{
    EDITOR_ACTIONS, EditorAction, EditorKey, EditorShortcuts, FixedAction, KeyOwner, SHORTCUTS_VERSION,
    fixed_keys,
};
pub use keys::{
    INPUT_KEY_ALT, INPUT_KEY_CODE_MASK, INPUT_KEY_CONTROL, INPUT_KEY_SHIFT, INPUT_KEYS, key_code_of,
    key_name_of,
};
pub use recorder::{RecorderKeyEvent, RecorderResult, input_key_from_code, record_hotkey};
pub use tool_hotkeys::{
    HotkeyIssue, ParsedHotkey, ToolHotkeyItem, format_hotkey, hotkey_matches, normalize_hotkey, parse_hotkey,
    validate_toolbar_hotkeys,
};
