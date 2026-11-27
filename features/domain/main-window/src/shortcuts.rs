//! Keyboard shortcuts of the main window (Original: `MainWindow.axaml.cs` 1779-1800; Cmd replaces Ctrl on macOS).
//!
//! Ported from: `$TS packages/ui-dom/src/main-window/shortcuts.ts`.

/// What a shortcut asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shortcut {
    /// Open the default target of the selection.
    DefaultOpen,
    /// Copy the default text (short URL, URL, path).
    DefaultCopy,
    /// Upload the clipboard.
    ClipboardUpload,
    /// Select every tile.
    SelectAll,
    /// A task action by id.
    Action(String),
}

/// One key press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    /// The key (`Enter`, `Delete`, or one character).
    pub key: String,
    /// Ctrl held.
    pub ctrl: bool,
    /// Cmd (meta) held.
    pub meta: bool,
    /// Shift held.
    pub shift: bool,
    /// Alt held.
    pub alt: bool,
}

/// An action shortcut.
fn action(id: &str) -> Option<Shortcut> {
    Some(Shortcut::Action(id.to_owned()))
}

/// The command of a key press, or `None` when the key is not a shortcut.
pub fn shortcut_for(input: &KeyInput, mac: bool) -> Option<Shortcut> {
    // The platform's command key: Cmd on macOS, Ctrl elsewhere
    let modifier = if mac { input.meta } else { input.ctrl };
    // Single characters compare lower-case so Shift does not change the letter
    let key = if input.key.chars().count() == 1 {
        input.key.to_lowercase()
    } else {
        input.key.clone()
    };
    // Guards pick the modifier family; the first matching arm wins
    match key.as_str() {
        // Enter family: plain = default open, command = file, Shift = folder
        "Enter" if modifier => action("open-file"),
        "Enter" if input.shift => action("open-folder"),
        "Enter" => Some(Shortcut::DefaultOpen),
        // Delete family: plain removes the item, Shift deletes the file
        "Delete" if input.shift => action("delete-file"),
        "Delete" => action("delete-item"),
        // Copy family
        "c" if modifier && input.shift => action("copy-file-path"),
        "c" if modifier => Some(Shortcut::DefaultCopy),
        "c" if input.alt => action("copy-image"),
        "c" if input.shift => action("copy-file"),
        "c" => None,
        // The remaining shortcuts need the command key and nothing else
        _ if !modifier || input.shift || input.alt => None,
        "v" => Some(Shortcut::ClipboardUpload),
        "u" => action("upload"),
        "d" => action("download"),
        "e" => action("edit-image"),
        "p" => action("pin"),
        "a" => Some(Shortcut::SelectAll),
        _ => None,
    }
}
