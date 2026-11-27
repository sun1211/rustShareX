//! Maps egui's physical keys to the W3C key names the hotkey recorder reads.
//!
//! Original: `KeyEventArgs.KeyCode`. Ported from: `$TS packages/ui-dom/src/settings/hotkeys/hotkey-settings.tsx`
//! (`KeyboardEvent.code`).
use egui::Key;

/// The W3C `KeyboardEvent.code` of an egui key ("KeyA", "Digit1", "F5", "PrintScreen", "MetaLeft").
pub fn code_of(key: Key) -> String {
    // egui names its keys like the variants: "A", "Num1", "ArrowUp", "SuperLeft"
    let name = format!("{key:?}");
    let mut chars = name.chars();
    // A single letter is a letter key
    if let (Some(letter), None) = (chars.next(), chars.next()) {
        return format!("Key{letter}");
    }
    // Num0..Num9 are the digit row
    if let Some(digit) = name.strip_prefix("Num").filter(|d| d.len() == 1) {
        return format!("Digit{digit}");
    }
    // The names that differ from the W3C ones
    match name.as_str() {
        "SuperLeft" => "MetaLeft".to_owned(),
        "SuperRight" => "MetaRight".to_owned(),
        "Equals" => "Equal".to_owned(),
        "OpenBracket" => "BracketLeft".to_owned(),
        "Menu" => "ContextMenu".to_owned(),
        // Every other key already has its W3C name
        _ => name,
    }
}
