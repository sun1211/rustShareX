//! Keyboard events → the editor's key names (Avalonia `Key` members, as `EditorCore::key_down` and the toolbar hotkeys use them).
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/keys.ts`. The editor and the task settings window's toolbar dialog
//! record hotkeys with the same names, so the table lives here.

use crate::KeyModifiers;

/// A key press as the editor receives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent<'a> {
    /// The physical key code (`KeyV`, `Digit5`, `ArrowLeft`).
    pub code: &'a str,
    /// Control held.
    pub ctrl: bool,
    /// Shift held.
    pub shift: bool,
    /// Alt held.
    pub alt: bool,
    /// Command (macOS) or Windows key held.
    pub meta: bool,
}

/// The key name of a press, or `None` for keys the editor never handles (modifiers alone, media keys).
#[must_use]
pub fn editor_key_name(code: &str, mac: bool) -> Option<String> {
    // Keys without a name in the table
    let name = sx_hotkeys_model::input_key_from_code(code)?;
    // macOS: the delete key deletes the selection (Mac laptops have no forward Delete key)
    if mac && name == "Back" {
        return Some("Delete".to_owned());
    }
    // The WinForms table (global hotkeys) and Avalonia differ in case for three names
    let avalonia = match name.as_str() {
        "Oemplus" => "OemPlus",
        "Oemcomma" => "OemComma",
        "Oemtilde" => "OemTilde",
        other => other,
    };
    Some(avalonia.to_owned())
}

/// Modifiers as the editor sees them: ⌘ counts as Ctrl on macOS, so one shortcut table serves every platform.
#[must_use]
pub const fn editor_modifiers(event: &KeyEvent<'_>, mac: bool) -> KeyModifiers {
    KeyModifiers {
        // Command plays Ctrl on macOS
        ctrl: if mac { event.meta || event.ctrl } else { event.ctrl },
        shift: event.shift,
        alt: event.alt,
        // The original has no Windows-key shortcuts
        meta: false,
    }
}
