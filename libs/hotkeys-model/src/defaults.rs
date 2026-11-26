//! The default hotkeys per OS, as data.
//!
//! Original: `HotkeyManager.GetDefaultHotkeyList`. Ported from: `$TS packages/core/src/features/hotkeys/defaults.ts`.
use crate::accelerator::HotkeyPlatform;
use crate::binding::{HotkeyBinding, HotkeyModifiers};

/// A job with its default hotkey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefaultHotkey {
    /// The job name ("RectangleRegion", "PrintScreen"...).
    pub job: &'static str,
    /// Its default hotkey.
    pub binding: HotkeyBinding,
}

/// Original: `HotkeyManager.GetDefaultHotkeyList` (job, key, modifiers: c = Ctrl, s = Shift, a = Alt, m = Meta).
const ORIGINAL: &[(&str, &str, &str)] = &[
    ("RectangleRegion", "PrintScreen", "c"),
    ("PrintScreen", "PrintScreen", ""),
    ("ActiveWindow", "PrintScreen", "a"),
    ("ScreenRecorder", "PrintScreen", "s"),
    ("ScreenRecorderGIF", "PrintScreen", "cs"),
];

/// X6: macOS has no PrtSc key. Cmd+Shift+3/4/5/6 belong to the system screenshot tool and Ctrl+Shift+3/4 are common
/// app shortcuts, so the defaults use Ctrl+Option+1..5, which macOS leaves free (owner decision 2026-10-19).
const MACOS: &[(&str, &str, &str)] = &[
    ("RectangleRegion", "D1", "ca"),
    ("PrintScreen", "D2", "ca"),
    ("ActiveWindow", "D3", "ca"),
    ("ScreenRecorder", "D4", "ca"),
    ("ScreenRecorderGIF", "D5", "ca"),
];

/// The default hotkeys of an OS: the original PrtSc family on Windows and Linux, Ctrl+Option+1..5 on macOS (X6).
pub fn default_hotkeys(platform: HotkeyPlatform) -> Vec<DefaultHotkey> {
    // macOS has its own table; Windows and Linux share the original's
    let table = match platform {
        HotkeyPlatform::Macos => MACOS,
        HotkeyPlatform::Windows | HotkeyPlatform::Linux => ORIGINAL,
    };
    table
        .iter()
        .map(|(job, key, mods)| DefaultHotkey {
            job,
            binding: HotkeyBinding::new(
                key,
                HotkeyModifiers {
                    ctrl: mods.contains('c'),
                    shift: mods.contains('s'),
                    alt: mods.contains('a'),
                    meta: mods.contains('m'),
                },
            ),
        })
        .collect()
}
