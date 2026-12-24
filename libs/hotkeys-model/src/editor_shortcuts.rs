//! The keys of the Studio editor: actions with a key the user can change, and keys that are fixed.
//!
//! Original: none (deviation X19, plan v8 U-33 and U-36; actions, defaults and the fixed list cited from `$RL` `shortcuts.ts`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Version of the stored form.
pub const SHORTCUTS_VERSION: u32 = 1;

/// What a configurable key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EditorAction {
    /// Adds a zoom at the playhead.
    AddZoom,
    /// Cuts the clip at the playhead.
    SplitClip,
    /// Lets the clip start at the playhead.
    TrimStart,
    /// Lets the clip end at the playhead.
    TrimEnd,
    /// Adds a text at the playhead.
    AddAnnotation,
    /// Marks the playhead's place.
    AddKeyframe,
    /// Removes what is selected.
    DeleteSelected,
    /// Makes a copy of what is selected.
    DuplicateSelected,
    /// Plays or pauses.
    PlayPause,
}

/// What a fixed key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixedAction {
    /// Selects the next annotation at the playhead.
    NextAnnotation,
    /// Selects the one before.
    PreviousAnnotation,
    /// Removes what is selected.
    DeleteSelected,
    /// Copies what is selected.
    Copy,
    /// Puts the copy at the playhead.
    Paste,
    /// Removes every zoom.
    ClearZooms,
    /// Adds a speed region at the playhead.
    AddSpeed,
    /// Takes the last change back.
    Undo,
    /// Does it again.
    Redo,
}

/// A key with its modifiers. The name of the key is in lower case; a letter, `space`, `tab`, `delete`, `backspace` and so on.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorKey {
    /// The key.
    pub key: String,
    /// Ctrl, on macOS Cmd.
    #[serde(default)]
    pub ctrl: bool,
    /// Shift.
    #[serde(default)]
    pub shift: bool,
    /// Alt, on macOS Option.
    #[serde(default)]
    pub alt: bool,
}

impl EditorKey {
    /// A key alone.
    pub fn plain(key: &str) -> Self {
        Self {
            key: key.to_lowercase(),
            ..Self::default()
        }
    }

    /// A key with Ctrl.
    pub fn ctrl(key: &str) -> Self {
        Self {
            ctrl: true,
            ..Self::plain(key)
        }
    }

    /// The same with Shift.
    #[must_use]
    pub fn and_shift(self) -> Self {
        Self { shift: true, ..self }
    }
}

/// All configurable actions, in the order of the dialog.
pub const EDITOR_ACTIONS: [EditorAction; 9] = [
    EditorAction::AddZoom,
    EditorAction::SplitClip,
    EditorAction::TrimStart,
    EditorAction::TrimEnd,
    EditorAction::AddAnnotation,
    EditorAction::AddKeyframe,
    EditorAction::DeleteSelected,
    EditorAction::DuplicateSelected,
    EditorAction::PlayPause,
];

/// The keys that nobody can change.
pub fn fixed_keys() -> [(FixedAction, EditorKey); 11] {
    [
        (FixedAction::NextAnnotation, EditorKey::plain("tab")),
        (
            FixedAction::PreviousAnnotation,
            EditorKey::plain("tab").and_shift(),
        ),
        (FixedAction::DeleteSelected, EditorKey::plain("delete")),
        (FixedAction::DeleteSelected, EditorKey::plain("backspace")),
        (FixedAction::Copy, EditorKey::ctrl("c")),
        (FixedAction::Paste, EditorKey::ctrl("v")),
        (FixedAction::ClearZooms, EditorKey::ctrl("backspace").and_shift()),
        (FixedAction::AddSpeed, EditorKey::plain("s")),
        (FixedAction::Undo, EditorKey::ctrl("z")),
        (FixedAction::Redo, EditorKey::ctrl("z").and_shift()),
        (FixedAction::Redo, EditorKey::ctrl("y")),
    ]
}

/// What a key belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyOwner {
    /// An action the user can give another key.
    Configurable(EditorAction),
    /// A fixed key.
    Fixed(FixedAction),
}

/// The keys of the actions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorShortcuts(Vec<(EditorAction, EditorKey)>);

impl Default for EditorShortcuts {
    fn default() -> Self {
        Self(
            EDITOR_ACTIONS
                .map(|action| (action, default_key(action)))
                .to_vec(),
        )
    }
}

/// The key an action has until the user changes it.
fn default_key(action: EditorAction) -> EditorKey {
    // The plan names these keys
    match action {
        EditorAction::AddZoom => EditorKey::plain("z"),
        EditorAction::SplitClip => EditorKey::ctrl("b"),
        EditorAction::TrimStart => EditorKey::plain("q"),
        EditorAction::TrimEnd => EditorKey::plain("w"),
        EditorAction::AddAnnotation => EditorKey::plain("a"),
        EditorAction::AddKeyframe => EditorKey::plain("f"),
        EditorAction::DeleteSelected => EditorKey::ctrl("d"),
        EditorAction::DuplicateSelected => EditorKey::ctrl("d").and_shift(),
        EditorAction::PlayPause => EditorKey::plain("space"),
    }
}

impl EditorShortcuts {
    /// The key of an action.
    pub fn key(&self, action: EditorAction) -> EditorKey {
        let found = self.0.iter().find(|(one, _)| *one == action);
        found.map_or_else(|| default_key(action), |(_, key)| key.clone())
    }

    /// What `key` does.
    pub fn owner(&self, key: &EditorKey) -> Option<KeyOwner> {
        let fixed = fixed_keys().into_iter().find(|(_, one)| one == key);
        // Fixed keys first: a file from elsewhere cannot take them away
        if let Some((action, _)) = fixed {
            return Some(KeyOwner::Fixed(action));
        }
        let own = self.0.iter().find(|(_, one)| one == key);
        own.map(|(action, _)| KeyOwner::Configurable(*action))
    }

    /// Why `action` cannot get `key`: what it belongs to already. `None`: it is free.
    pub fn conflict(&self, action: EditorAction, key: &EditorKey) -> Option<KeyOwner> {
        self.owner(key)
            .filter(|owner| *owner != KeyOwner::Configurable(action))
    }

    /// Gives `action` another key.
    ///
    /// # Errors
    /// What the key belongs to already.
    pub fn set(&mut self, action: EditorAction, key: EditorKey) -> Result<(), KeyOwner> {
        // Two actions on one key would leave one of them without any
        if let Some(owner) = self.conflict(action, &key) {
            return Err(owner);
        }
        let place = self.0.iter_mut().find(|(one, _)| *one == action);
        // Every action is in the list
        if let Some((_, old)) = place {
            *old = key;
        }
        Ok(())
    }

    /// Reads the stored form. An action that is missing, damaged or in conflict keeps its default.
    pub fn from_json(text: &str) -> Self {
        let stored: Value = serde_json::from_str(text).unwrap_or_default();
        let mut shortcuts = Self::default();
        // Another version may mean something else
        if stored.get("version").and_then(Value::as_u64) != Some(u64::from(SHORTCUTS_VERSION)) {
            return shortcuts;
        }
        let keys: Vec<(EditorAction, EditorKey)> = EDITOR_ACTIONS
            .into_iter()
            .filter_map(|action| {
                let key = stored.get(action.name())?;
                Some((action, serde_json::from_value(key.clone()).ok()?))
            })
            .collect();
        // Two actions may have swapped their keys, so the old keys go first
        shortcuts
            .0
            .retain(|(action, _)| !keys.iter().any(|(one, _)| one == action));
        // One after the other, so that the first of two equal keys wins
        for (action, key) in keys {
            let free = shortcuts.owner(&key).is_none();
            // A taken key falls back to the first one
            let key = if free { key } else { default_key(action) };
            shortcuts.0.push((action, key));
        }
        shortcuts
    }

    /// The stored form.
    pub fn to_json(&self) -> String {
        let mut stored = json!({ "version": SHORTCUTS_VERSION });
        // One entry per action
        for (action, key) in &self.0 {
            stored[action.name()] = json!(key);
        }
        serde_json::to_string_pretty(&stored).unwrap_or_default()
    }
}

impl EditorAction {
    /// The name in the file.
    pub fn name(self) -> &'static str {
        // As `$RL` calls them
        match self {
            Self::AddZoom => "addZoom",
            Self::SplitClip => "splitClip",
            Self::TrimStart => "trimStart",
            Self::TrimEnd => "trimEnd",
            Self::AddAnnotation => "addAnnotation",
            Self::AddKeyframe => "addKeyframe",
            Self::DeleteSelected => "deleteSelected",
            Self::DuplicateSelected => "duplicateSelected",
            Self::PlayPause => "playPause",
        }
    }
}
