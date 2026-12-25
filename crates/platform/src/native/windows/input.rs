//! `InputSynthesizer` on Windows: the wheel and key presses through `SendInput` (R5-03).
//!
//! Original: `InputManager` / `SendInput` for scrolling capture: one unit of the scroll amount is one wheel notch
//! (flow 12: "mouse wheel (−120 × `ScrollAmount`)").

use super::WindowsPlatform;
use super::support::PhysicalCoords;
use crate::error::{PlatformError, PlatformResult};
use crate::input::InputSynthesizer;
use crate::windows::WindowController;
use sx_geometry::{Physical, Point};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEEVENTF_WHEEL, MOUSEINPUT, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
};

/// One wheel notch (`WHEEL_DELTA`).
const NOTCH: i32 = 120;

/// The virtual key code of a key name, `None` when the name is unknown.
fn key_code(name: &str) -> Option<u16> {
    let upper = name.to_ascii_uppercase();
    // Letters and digits are their own code
    if let [one @ (b'A'..=b'Z' | b'0'..=b'9')] = upper.as_bytes() {
        return Some(u16::from(*one));
    }
    // F1 is 0x70 and the others follow it
    if let Some(number) = upper.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return (1..=20).contains(&number).then(|| 0x6F + number);
    }
    // The named keys, as the `VK_*` constants
    Some(match upper.as_str() {
        "BACKSPACE" => 0x08,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "ESCAPE" | "ESC" => 0x1B,
        "SPACE" => 0x20,
        "PAGEUP" => 0x21,
        "PAGEDOWN" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "DELETE" => 0x2E,
        // Anything else is not a key this layer can press
        _ => return None,
    })
}

/// The virtual key code of a modifier name.
fn modifier_code(name: &str) -> Option<u16> {
    // The names are the ones the other systems accept; "command or control" is Ctrl on Windows
    Some(match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" | "cmdorctrl" | "commandorcontrol" => 0x11,
        "alt" | "option" => 0x12,
        "shift" => 0x10,
        "cmd" | "command" | "super" | "meta" => 0x5B,
        // A second key (`A+B`) or an unknown word
        _ => return None,
    })
}

/// Parses `Ctrl+Shift+4` style text into key codes in the order they are pressed: modifiers first, exactly one key last.
fn parse(accelerator: &str) -> PlatformResult<Vec<u16>> {
    let invalid = || PlatformError::Invalid(format!("not a key combination: {accelerator:?}"));
    let parts: Vec<&str> = accelerator.split('+').map(str::trim).collect();
    let (key, modifiers) = parts.split_last().ok_or_else(invalid)?;
    // An empty part (`Ctrl+`, `+A`, blank text) is neither a modifier nor a key
    let mut codes = modifiers
        .iter()
        .map(|name| modifier_code(name).ok_or_else(invalid))
        .collect::<PlatformResult<Vec<u16>>>()?;
    codes.push(key_code(key).ok_or_else(invalid)?);
    Ok(codes)
}

/// The key events of a combination: down in order, up in reverse.
fn strokes(codes: &[u16]) -> Vec<(u16, bool)> {
    let down = codes.iter().map(|code| (*code, true));
    let up = codes.iter().rev().map(|code| (*code, false));
    down.chain(up).collect()
}

/// Keys that share their scan code with the number pad and need the extended flag: the arrow block, Delete and Windows.
fn is_extended(code: u16) -> bool {
    matches!(code, 0x21..=0x28 | 0x2E | 0x5B)
}

/// One key event as `SendInput` takes it.
fn key_event((code, down): (u16, bool)) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    // The flags only describe the key and its direction
    if is_extended(code) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    // A release is a flag of its own
    if !down {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(code),
                // Programs that read scan codes (games, remote desktops) need it too
                // SAFETY: the call maps a number to a number
                wScan: unsafe { MapVirtualKeyW(u32::from(code), MAPVK_VK_TO_VSC) } as u16,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    }
}

/// Sends events as one block, so nothing the user types comes in between.
fn send(events: &[INPUT]) -> PlatformResult<()> {
    // SAFETY: the slice holds complete `INPUT` values and their size is passed with it
    let sent = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    // Windows accepts fewer events when input is blocked (another program's block, the lock screen)
    if sent as usize != events.len() {
        return Err(PlatformError::Permission("input synthesis".into()));
    }
    Ok(())
}

impl InputSynthesizer for WindowsPlatform {
    fn scroll(&self, at: Point<Physical>, delta_y: i32) -> PlatformResult<()> {
        // Scrolling by nothing is a caller bug
        if delta_y == 0 {
            return Err(PlatformError::Invalid("scroll by 0 lines".into()));
        }
        let _coords = PhysicalCoords::enter();
        // The wheel goes to the window under the pointer, so the pointer goes there first (`NotFound` off every display)
        self.set_cursor_position(at)?;
        send(&[INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    // Windows counts up as positive; the trait counts down
                    mouseData: delta_y.saturating_mul(-NOTCH) as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    ..MOUSEINPUT::default()
                },
            },
        }])
    }

    fn key(&self, accelerator: &str) -> PlatformResult<()> {
        let codes = parse(accelerator)?;
        let events: Vec<INPUT> = strokes(&codes).into_iter().map(key_event).collect();
        send(&events)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Covers: [F-SCR-03] combinations become virtual key codes, modifiers first
    #[test]
    fn combinations_become_key_codes() {
        assert_eq!(parse("Ctrl+Shift+4").unwrap(), [0x11, 0x10, 0x34]);
        assert_eq!(parse(" cmdorctrl + a ").unwrap(), [0x11, 0x41]);
        assert_eq!(parse("Meta+F20").unwrap(), [0x5B, 0x83]);
        assert_eq!(parse("Home").unwrap(), [0x24]);
        assert_eq!(parse("F").unwrap(), [0x46]);
        // Not a combination
        for bad in [
            "",
            "  ",
            "Ctrl+",
            "Ctrl+Shift",
            "+A",
            "Ctrl++",
            "A+B",
            "Hyper+A",
            "F0",
            "F21",
            "Ctrl+Nope",
        ] {
            assert!(matches!(parse(bad), Err(PlatformError::Invalid(_))), "{bad:?}");
        }
    }

    /// Covers: [F-SCR-03] every key that goes down comes up again, in reverse order
    #[test]
    fn keys_are_released_in_reverse() {
        assert_eq!(
            strokes(&[0x11, 0x41]),
            [(0x11, true), (0x41, true), (0x41, false), (0x11, false)]
        );
    }

    /// Covers: [F-SCR-03] the arrow block is not the number pad
    #[test]
    fn the_arrow_block_is_extended() {
        assert!([0x21, 0x24, 0x28, 0x2E].into_iter().all(is_extended));
        assert!(![0x20, 0x41, 0x11, 0x70].into_iter().any(is_extended));
    }
}
