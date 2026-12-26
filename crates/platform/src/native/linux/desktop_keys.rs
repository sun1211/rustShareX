//! Whether the desktop itself holds a key combination.
//!
//! Original: none (`RegisterHotKey` refuses a taken combination). GNOME and its relatives hold their keys through the X input
//! extension. The plain grab of a hotkey does not collide with that: it "succeeds", and the key never arrives.

use super::input::{key_code, key_symbol};
use super::x11::{X11, lost, refused};
use crate::error::PlatformResult;
use global_hotkey::hotkey::{HotKey, Modifiers};
use x11rb::protocol::xinput::{ConnectionExt as _, GrabMode22, GrabOwner, GrabType};
use x11rb::protocol::xproto::{GrabMode, ModMask};

/// The number of the X device that stands for every keyboard ("virtual core keyboard").
const CORE_KEYBOARD: u16 = 3;
/// The key press in the event mask of the extension (`XI_KeyPress` is event 2).
const KEY_PRESS_MASK: u32 = 1 << 2;

/// The symbols (`keysymdef.h`) of the keys a hotkey can use and the input backend does not press.
const HOTKEY_ONLY_SYMBOLS: &[(&str, u32)] = &[
    ("PrintScreen", 0xff61),
    ("Insert", 0xff63),
    ("Pause", 0xff13),
    ("ScrollLock", 0xff14),
    ("CapsLock", 0xffe5),
    ("NumLock", 0xff7f),
    ("ContextMenu", 0xff67),
    ("Minus", 0x2d),
    ("Equal", 0x3d),
    ("BracketLeft", 0x5b),
    ("BracketRight", 0x5d),
    ("Backslash", 0x5c),
    ("Semicolon", 0x3b),
    ("Quote", 0x27),
    ("Comma", 0x2c),
    ("Period", 0x2e),
    ("Slash", 0x2f),
    ("Backquote", 0x60),
    ("NumpadMultiply", 0xffaa),
    ("NumpadAdd", 0xffab),
    ("NumpadSubtract", 0xffad),
    ("NumpadDecimal", 0xffae),
    ("NumpadDivide", 0xffaf),
    ("NumpadEnter", 0xff8d),
    ("F21", 0xffd2),
    ("F22", 0xffd3),
    ("F23", 0xffd4),
    ("F24", 0xffd5),
];

/// The key symbol of the hotkey's key, `None` for a key this layer does not name.
pub(super) fn symbol(hotkey: &HotKey) -> Option<u32> {
    let code = hotkey.key.to_string();
    // The keys the input backend does not know
    if let Some((_, symbol)) = HOTKEY_ONLY_SYMBOLS.iter().find(|(name, _)| *name == code) {
        return Some(*symbol);
    }
    // `Numpad0` to `Numpad9` are consecutive
    if let Some(digit) = code.strip_prefix("Numpad").and_then(|d| d.parse::<u8>().ok()) {
        return (digit <= 9).then(|| 0xffb0 + u32::from(digit));
    }
    // `KeyA`, `Digit1` and `ArrowUp` are `A`, `1` and `Up` there
    let name = ["Key", "Digit", "Arrow"]
        .iter()
        .find_map(|prefix| code.strip_prefix(prefix))
        .unwrap_or(&code);
    key_symbol(name)
}

/// The modifiers of the hotkey in the X modifier mask.
pub(super) fn modifier_mask(hotkey: &HotKey) -> ModMask {
    let pairs = [
        (Modifiers::SHIFT, ModMask::SHIFT),
        (Modifiers::CONTROL, ModMask::CONTROL),
        (Modifiers::ALT, ModMask::M1),
        (Modifiers::META, ModMask::M4),
    ];
    pairs
        .into_iter()
        .filter(|(held, _)| hotkey.mods.contains(*held))
        .fold(ModMask::default(), |mask, (_, bit)| mask | bit)
}

/// Asks for the combination the way a desktop does and gives it back at once; `true` when somebody has it already.
fn ask(hotkey: &HotKey) -> PlatformResult<bool> {
    // A key without a name here is left to the plain grab
    let Some(symbol) = symbol(hotkey) else {
        return Ok(false);
    };
    let x = X11::shared()?;
    let key = u32::from(key_code(&x, symbol)?);
    let modifiers = [u32::from(u16::from(modifier_mask(hotkey)))];
    // The server wants to know that this connection speaks version 2
    let version = x.conn.xinput_xi_query_version(2, 2).map_err(lost)?;
    version.reply().map_err(refused)?;
    let grab = x
        .conn
        .xinput_xi_passive_grab_device(
            x11rb::CURRENT_TIME,
            x.root,
            x11rb::NONE,
            key,
            CORE_KEYBOARD,
            GrabType::KEYCODE,
            GrabMode22::ASYNC,
            GrabMode::ASYNC,
            GrabOwner::NO_OWNER,
            &[KEY_PRESS_MASK],
            &modifiers,
        )
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    // The answer lists the modifiers that could not be had
    if !grab.modifiers.is_empty() {
        return Ok(true);
    }
    x.conn
        .xinput_xi_passive_ungrab_device(x.root, key, CORE_KEYBOARD, GrabType::KEYCODE, &modifiers)
        .map_err(lost)?;
    x.sync()?;
    Ok(false)
}

/// Whether the desktop holds the combination. A server that cannot answer leaves the decision to the plain grab.
pub fn is_held(hotkey: &HotKey) -> bool {
    ask(hotkey).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    // The test-only allowance of a test module
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::symbol;
    use global_hotkey::hotkey::HotKey;
    use std::str::FromStr as _;

    /// Covers: [F-HOTKEYS-CONTRACT] every key the hotkey field can record has a symbol, so none is refused on X11.
    #[test]
    fn every_key_of_the_hotkey_field_has_a_symbol() {
        let letters = ('A'..='Z').map(|c| format!("Key{c}"));
        let digits = (0..=9).flat_map(|d| [format!("Digit{d}"), format!("Numpad{d}")]);
        let functions = (1..=24).map(|n| format!("F{n}"));
        // The W3C names of `SPECIAL_CODES` in `libs/hotkeys-model/src/recorder.rs`
        let named = "Enter Backspace Escape Space Tab Delete Insert Home End PageUp PageDown ArrowLeft ArrowRight ArrowUp ArrowDown \
                     PrintScreen ScrollLock Pause CapsLock NumLock ContextMenu Minus Equal BracketLeft BracketRight Backslash \
                     Semicolon Quote Comma Period Slash Backquote NumpadMultiply NumpadAdd NumpadSubtract NumpadDecimal \
                     NumpadDivide NumpadEnter";
        let mut seen = std::collections::HashMap::new();
        // Each key has a symbol of its own
        for code in letters
            .chain(digits)
            .chain(functions)
            .chain(named.split_whitespace().map(str::to_owned))
        {
            let found =
                symbol(&HotKey::from_str(&code).unwrap()).unwrap_or_else(|| panic!("{code} has no symbol"));
            assert_eq!(seen.insert(found, code.clone()), None, "{code} shares {found:#x}");
        }
        assert_eq!(seen.len(), 26 + 20 + 24 + 38);
    }
}
