//! `InputSynthesizer` on X11: wheel and key events through the XTest extension (R5-03).
//!
//! Original: `InputManager` / `SendInput` for scrolling capture. The server treats these events like real ones, so every
//! program receives them.

use super::LinuxPlatform;
use super::displays::monitors;
use super::x11::{X11, lost, refused};
use crate::error::{PlatformError, PlatformResult};
use crate::input::InputSynthesizer;
use crate::windows::WindowController;
use sx_geometry::{Physical, Point};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;

/// The buttons X11 reports for one step of the wheel.
const WHEEL_UP: u8 = 4;
const WHEEL_DOWN: u8 = 5;

/// A parsed accelerator: the key symbols of the modifiers, then the one of the key.
#[derive(Debug, PartialEq, Eq)]
struct Combo {
    modifiers: Vec<u32>,
    key: u32,
}

/// The key symbol of a key name (`keysymdef.h`), `None` when the name is unknown.
pub(super) fn key_symbol(name: &str) -> Option<u32> {
    let upper = name.to_ascii_uppercase();
    // Letters and digits are their own ASCII code; letters use the lower-case one, which is the key without Shift
    if let [c @ (b'A'..=b'Z' | b'0'..=b'9')] = upper.as_bytes() {
        return Some(u32::from(c.to_ascii_lowercase()));
    }
    // F1 to F20 are consecutive
    if let Some(number) = upper.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=20).contains(&number).then(|| 0xffbd + number);
    }
    // The named keys
    let symbol = match upper.as_str() {
        "ENTER" | "RETURN" => 0xff0d,
        "TAB" => 0xff09,
        "SPACE" => 0x0020,
        "BACKSPACE" => 0xff08,
        "ESCAPE" | "ESC" => 0xff1b,
        "DELETE" => 0xffff,
        "HOME" => 0xff50,
        "END" => 0xff57,
        "PAGEUP" => 0xff55,
        "PAGEDOWN" => 0xff56,
        "LEFT" => 0xff51,
        "UP" => 0xff52,
        "RIGHT" => 0xff53,
        "DOWN" => 0xff54,
        // Anything else is not a key this layer can press
        _ => return None,
    };
    Some(symbol)
}

/// Parses `Ctrl+Shift+4` style text: modifiers first, exactly one key last (the grammar of the macOS backend).
fn parse(accelerator: &str) -> PlatformResult<Combo> {
    let invalid = || PlatformError::Invalid(format!("not a key combination: {accelerator:?}"));
    let parts: Vec<&str> = accelerator.split('+').map(str::trim).collect();
    let (key, words) = parts.split_last().ok_or_else(invalid)?;
    let mut modifiers = Vec::new();
    // Every part before the last must be a modifier; its left key is the one pressed
    for word in words {
        // X keysyms of the left modifier keys
        modifiers.push(match word.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmdorctrl" | "commandorcontrol" => 0xffe3,
            "alt" | "option" => 0xffe9,
            "shift" => 0xffe1,
            "cmd" | "command" | "super" | "meta" => 0xffeb,
            // A second key (`A+B`), an empty part (`+A`) or an unknown word
            _ => return Err(invalid()),
        });
    }
    // The last part must be a known key: a lone modifier or an empty part is not
    let key = key_symbol(key).ok_or_else(invalid)?;
    Ok(Combo { modifiers, key })
}

/// The number of the key that carries `symbol` on the keyboard layout in use.
pub(super) fn key_code(x: &X11, symbol: u32) -> PlatformResult<u8> {
    let (first, last) = (x.conn.setup().min_keycode, x.conn.setup().max_keycode);
    let map = x
        .conn
        .get_keyboard_mapping(first, last - first + 1)
        .map_err(lost)?
        .reply()
        .map_err(refused)?;
    let per_key = usize::from(map.keysyms_per_keycode).max(1);
    let keys: Vec<&[u32]> = map.keysyms.chunks(per_key).collect();
    // The symbol without Shift is the best match; layouts such as French have the digits behind Shift
    let found = keys
        .iter()
        .position(|k| k.first() == Some(&symbol))
        .or_else(|| keys.iter().position(|k| k.contains(&symbol)));
    found
        .and_then(|index| u8::try_from(usize::from(first) + index).ok())
        .ok_or_else(|| PlatformError::NotFound("the keyboard layout has no such key".into()))
}

/// Queues one event of the XTest extension (a key or a button going down or up).
fn send(x: &X11, kind: u8, detail: u8) -> PlatformResult<()> {
    x.conn
        .xtest_fake_input(kind, detail, x11rb::CURRENT_TIME, x.root, 0, 0, 0)
        .map_err(lost)?;
    Ok(())
}

impl InputSynthesizer for LinuxPlatform {
    fn scroll(&self, at: Point<Physical>, delta_y: i32) -> PlatformResult<()> {
        // Scrolling by nothing is a caller bug
        if delta_y == 0 {
            return Err(PlatformError::Invalid("scroll by 0 lines".into()));
        }
        let x = X11::shared()?;
        // The pointer cannot go where no display is
        if !monitors(&x)?.iter().any(|d| d.bounds.contains(at)) {
            return Err(PlatformError::NotFound(
                "the scroll position is on no display".into(),
            ));
        }
        // The wheel turns under the pointer
        self.set_cursor_position(at)?;
        // X has no wheel: down and up are buttons
        let button = if delta_y > 0 { WHEEL_DOWN } else { WHEEL_UP };
        // One click of the wheel button per line
        for _ in 0..delta_y.unsigned_abs() {
            send(&x, BUTTON_PRESS_EVENT, button)?;
            send(&x, BUTTON_RELEASE_EVENT, button)?;
        }
        x.sync()
    }

    fn key(&self, accelerator: &str) -> PlatformResult<()> {
        // Grammar first: a bad combination is `Invalid` before the server is asked anything
        let combo = parse(accelerator)?;
        let x = X11::shared()?;
        let codes = combo
            .modifiers
            .iter()
            .chain([&combo.key])
            .map(|symbol| key_code(&x, *symbol))
            .collect::<PlatformResult<Vec<u8>>>()?;
        // Down in the written order, up in the opposite one
        for code in &codes {
            send(&x, KEY_PRESS_EVENT, *code)?;
        }
        // Released even when nothing listens, or the keyboard would stay in that state
        for code in codes.iter().rev() {
            send(&x, KEY_RELEASE_EVENT, *code)?;
        }
        x.sync()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-SCR-03] the accelerator grammar: modifiers and one key become key symbols, everything else is `Invalid`.
    #[test]
    fn accelerators_are_parsed() {
        let combo = |modifiers: &[u32], key| Combo {
            modifiers: modifiers.to_vec(),
            key,
        };
        // Symbols from X11's `keysymdef.h`
        assert_eq!(parse("Ctrl+Shift+4").unwrap(), combo(&[0xffe3, 0xffe1], 0x34));
        assert_eq!(parse("a").unwrap(), combo(&[], 0x61));
        assert_eq!(parse("CmdOrCtrl + C").unwrap(), combo(&[0xffe3], 0x63));
        assert_eq!(parse("F1").unwrap().key, 0xffbe);
        assert_eq!(parse("F20").unwrap().key, 0xffd1);
        assert_eq!(parse("PageDown").unwrap().key, 0xff56);
        // Empty text, empty parts, a lone modifier, two keys, unknown names
        for bad in [
            "", "  ", "Ctrl+", "+A", "Ctrl", "A+B", "Hyper+A", "F0", "F21", "é",
        ] {
            assert!(matches!(parse(bad), Err(PlatformError::Invalid(_))), "{bad:?}");
        }
    }
}
