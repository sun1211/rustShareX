//! `InputSynthesizer` on macOS: scroll wheel and key events posted through CoreGraphics (R5-03).
//!
//! Original: `InputManager` / `SendInput` for scrolling capture. Ported from `$TS adapters/input.ts`.
//! Posting events to other apps needs the Accessibility permission; the accelerator grammar is checked first so a
//! bad request is `Invalid` whatever the permission state.

use super::MacPlatform;
use super::permissions::accessibility_granted;
use super::support::{screen_at_physical, screens};
use crate::error::{PlatformError, PlatformResult};
use crate::input::InputSynthesizer;
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventTapLocation, CGScrollEventUnit};
use sx_geometry::{Physical, Point};

/// A parsed accelerator: the modifier flags and the virtual key code (ANSI layout).
struct Combo {
    flags: CGEventFlags,
    key: u16,
}

/// The virtual key code of a key name, `None` when the name is unknown.
fn key_code(name: &str) -> Option<u16> {
    let upper = name.to_ascii_uppercase();
    // Letters, digits and named keys, written as the Carbon `kVK_ANSI_*` / `kVK_*` constants
    let code = match upper.as_str() {
        "A" => 0,
        "S" => 1,
        "D" => 2,
        "F" => 3,
        "H" => 4,
        "G" => 5,
        "Z" => 6,
        "X" => 7,
        "C" => 8,
        "V" => 9,
        "B" => 11,
        "Q" => 12,
        "W" => 13,
        "E" => 14,
        "R" => 15,
        "Y" => 16,
        "T" => 17,
        "1" => 18,
        "2" => 19,
        "3" => 20,
        "4" => 21,
        "6" => 22,
        "5" => 23,
        "9" => 25,
        "7" => 26,
        "8" => 28,
        "0" => 29,
        "O" => 31,
        "U" => 32,
        "I" => 34,
        "P" => 35,
        "L" => 37,
        "J" => 38,
        "K" => 40,
        "N" => 45,
        "M" => 46,
        "ENTER" | "RETURN" => 36,
        "TAB" => 48,
        "SPACE" => 49,
        "BACKSPACE" => 51,
        "ESCAPE" | "ESC" => 53,
        "DELETE" => 117,
        "HOME" => 115,
        "END" => 119,
        "PAGEUP" => 116,
        "PAGEDOWN" => 121,
        "LEFT" => 123,
        "RIGHT" => 124,
        "DOWN" => 125,
        "UP" => 126,
        "F1" => 122,
        "F2" => 120,
        "F3" => 99,
        "F4" => 118,
        "F5" => 96,
        "F6" => 97,
        "F7" => 98,
        "F8" => 100,
        "F9" => 101,
        "F10" => 109,
        "F11" => 103,
        "F12" => 111,
        "F13" => 105,
        "F14" => 107,
        "F15" => 113,
        "F16" => 106,
        "F17" => 64,
        "F18" => 79,
        "F19" => 80,
        "F20" => 90,
        // Anything else is not a key this layer can press
        _ => return None,
    };
    Some(code)
}

/// Parses `Ctrl+Shift+4` style text: modifiers first, exactly one key last.
fn parse(accelerator: &str) -> PlatformResult<Combo> {
    let invalid = || PlatformError::Invalid(format!("not a key combination: {accelerator:?}"));
    // Empty or blank text names no key
    if accelerator.trim().is_empty() {
        return Err(invalid());
    }
    let parts: Vec<&str> = accelerator.split('+').map(str::trim).collect();
    // `Ctrl+`, `Ctrl++` and `+A` leave an empty part
    if parts.iter().any(|p| p.is_empty()) {
        return Err(invalid());
    }
    let (key, modifiers) = parts.split_last().ok_or_else(invalid)?;
    let mut flags = CGEventFlags(0);
    // Every part before the last must be a modifier
    for m in modifiers {
        // Each modifier name sets its flag bit
        flags.0 |= match m.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => CGEventFlags::MaskControl.0,
            "alt" | "option" => CGEventFlags::MaskAlternate.0,
            "shift" => CGEventFlags::MaskShift.0,
            "cmd" | "command" | "super" | "meta" | "cmdorctrl" | "commandorcontrol" => {
                CGEventFlags::MaskCommand.0
            }
            // A second key (`A+B`) or an unknown word
            _ => return Err(invalid()),
        };
    }
    // The last part must be a known key (a lone modifier such as `Ctrl` is not)
    let key = key_code(key).ok_or_else(invalid)?;
    Ok(Combo { flags, key })
}

/// Fails with `Permission` unless this process may post events to other apps.
fn require_accessibility() -> PlatformResult<()> {
    // Events posted without the grant are dropped silently by the OS, which would look like success
    if accessibility_granted() {
        return Ok(());
    }
    Err(PlatformError::Permission("accessibility".into()))
}

impl InputSynthesizer for MacPlatform {
    fn scroll(&self, at: Point<Physical>, delta_y: i32) -> PlatformResult<()> {
        // Scrolling by nothing is a caller bug
        if delta_y == 0 {
            return Err(PlatformError::Invalid("scroll by 0 lines".into()));
        }
        require_accessibility()?;
        let all = screens()?;
        let screen = screen_at_physical(&all, at)
            .ok_or_else(|| PlatformError::NotFound("the scroll position is on no display".into()))?;
        let (x, y) = screen.to_points(at);
        // CoreGraphics counts positive wheel values as "up"; the trait counts positive as "down"
        let event = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Line, 1, -delta_y, 0, 0)
            .ok_or_else(|| PlatformError::Io("the scroll event could not be created".into()))?;
        CGEvent::set_location(Some(&event), CGPoint::new(x, y));
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        Ok(())
    }

    fn key(&self, accelerator: &str) -> PlatformResult<()> {
        // Grammar first: a bad combination is `Invalid` even without permission
        let combo = parse(accelerator)?;
        require_accessibility()?;
        // Key down then key up, both carrying the modifiers
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, combo.key, down)
                .ok_or_else(|| PlatformError::Io("the key event could not be created".into()))?;
            CGEvent::set_flags(Some(&event), combo.flags);
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        }
        Ok(())
    }
}
