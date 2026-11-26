//! The texts of the hotkeys feature: the failed-registration warning and the toggle tip.
//!
//! Original: `HotkeyManager.ShowFailedHotkeys`, `TaskHelpers.ToggleHotkeys`. Ported from:
//! `$TS packages/core/src/services/hotkey-notices.ts`.

/// A message with a title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// Window or toast title.
    pub title: String,
    /// Body text.
    pub text: String,
}

/// The toast text of the toggle.
pub fn toggled_text(disabled: bool) -> &'static str {
    // Disabled and enabled have their own sentence in the original.
    if disabled {
        "Hotkeys disabled."
    } else {
        "Hotkeys enabled."
    }
}

/// The warning after registration, listing only the failed hotkeys (`labels` are "[Ctrl + PrtSc] Region capture").
/// `snipping_tool` names the Windows cause, `macos` the macOS one (MAC-17).
pub fn failed_message(labels: &[String], snipping_tool: bool, macos: bool) -> Notice {
    // "hotkey" for one failure, "hotkeys" for several.
    let noun = if labels.len() > 1 { "hotkeys" } else { "hotkey" };
    let mut text = format!(
        "Unable to register {noun}:\n\n{}\n\nPlease select a different hotkey or quit the conflicting application and reopen ShareX.",
        labels.join("\n")
    );
    // Windows 11 gives PrtSc to the Snipping Tool unless the setting is off.
    if snipping_tool {
        text.push_str("\n\nWindows uses the Print Screen key to open the Snipping Tool. Turn off \"Use the Print screen key to open screen capture\" in the Windows keyboard settings to give it to ShareX.");
    }
    // macOS refuses a combination held by the system or another app; media keys also need Accessibility.
    if macos {
        text.push_str("\n\nmacOS keeps shortcuts used by the system or by another app (System Settings > Keyboard > Keyboard Shortcuts). Media-key hotkeys also need ShareX turned on in System Settings > Privacy & Security > Accessibility.");
    }
    Notice {
        title: "ShareX - Hotkey registration failed".to_owned(),
        text,
    }
}
