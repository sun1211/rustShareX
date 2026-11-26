//! Where a command came from; the dispatcher's policy step decides per origin (architect §8.2).
//!
//! Original: none. Ported from: the `$TS` command origins.

use serde::{Deserialize, Serialize};

/// Source of a command request (11 values, architect §7.0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// A click or key in a window.
    Ui,
    /// An in-app keyboard shortcut.
    Shortcut,
    /// A global hotkey.
    Hotkey,
    /// Launch arguments of this or a second instance.
    Launch,
    /// A browser extension message.
    NativeMessage,
    /// A watch-folder file event.
    Watch,
    /// A scheduled timer.
    Timer,
    /// The command-line interface.
    Cli,
    /// The control channel (tests, automation).
    Control,
    /// A job completion.
    Job,
    /// An event handler.
    Event,
}

impl Origin {
    /// Every origin.
    pub const ALL: [Origin; 11] = [
        Origin::Ui,
        Origin::Shortcut,
        Origin::Hotkey,
        Origin::Launch,
        Origin::NativeMessage,
        Origin::Watch,
        Origin::Timer,
        Origin::Cli,
        Origin::Control,
        Origin::Job,
        Origin::Event,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_eleven_origins_with_camel_case_names() {
        assert_eq!(Origin::ALL.len(), 11);
        assert_eq!(
            serde_json::to_string(&Origin::NativeMessage).unwrap(),
            "\"nativeMessage\""
        );
    }
}
