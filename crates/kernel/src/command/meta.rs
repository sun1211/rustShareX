//! Per-command metadata (architect §7.1).

use sx_contracts::origin::Origin;

/// Origins a command accepts unless it says otherwise: everything except event handlers, which may only run
/// commands marked `reaction_safe` (architect §8.2).
pub const ALL_BUT_EVENT: &[Origin] = &[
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
];

/// Static description of a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandMeta {
    /// Translation key of the label.
    pub label_key: &'static str,
    /// Help topic id, when there is one.
    pub help_topic: Option<&'static str>,
    /// Default in-app shortcut such as `Ctrl+Z`; unique across the registry (I12).
    pub default_shortcut: Option<&'static str>,
    /// Pushes an undo step.
    pub undoable: bool,
    /// Needs `force` when tasks are running or sessions are unsaved.
    pub destructive: bool,
    /// Origins allowed to run it.
    pub origins: &'static [Origin],
    /// Consecutive commands with the same key merge into one undo step.
    pub undo_coalesce_key: Option<&'static str>,
    /// May run from an event handler.
    pub reaction_safe: bool,
}

impl CommandMeta {
    /// A command labelled `label_key` that every origin except events may run and that is not undoable.
    pub const fn new(label_key: &'static str) -> Self {
        Self {
            label_key,
            help_topic: None,
            default_shortcut: None,
            undoable: false,
            destructive: false,
            origins: ALL_BUT_EVENT,
            undo_coalesce_key: None,
            reaction_safe: false,
        }
    }
}
