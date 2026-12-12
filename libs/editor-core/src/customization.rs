//! The toolbar customisation draft (S-ED-08): show or hide items, start groups, record hotkeys, reorder, reset.
//!
//! Original: `ToolbarCustomization` of the image editor. Ported from
//! `$TS packages/ui-dom/src/editor/toolbar/toolbar-customization.tsx`. The editor window and the task settings window
//! edit the same draft, so it lives here; the dialog is drawn by the UI crates from [`DraftRow`]s.

use crate::keys::{KeyEvent, editor_key_name, editor_modifiers};
use crate::{
    BACKGROUND_ITEM_ID, EditorTool, FILE_ITEM_ID, ToolbarItem, ToolbarItemOptions, create_default_toolbar,
    toolbar_to_options,
};
use sx_hotkeys_model::{
    HotkeyIssue, HotkeyModifiers, ToolHotkeyItem, format_hotkey, validate_toolbar_hotkeys,
};

/// Key codes of modifiers pressed alone; the box waits for the real key (Original: `IsModifierKey`).
const MODIFIER_CODES: [&str; 8] = [
    "ShiftLeft",
    "ShiftRight",
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "AltRight",
    "MetaLeft",
    "MetaRight",
];

/// Lucide icon of a tool.
#[must_use]
pub const fn tool_icon(tool: EditorTool) -> &'static str {
    match tool {
        EditorTool::Select => "mouse-pointer-2",
        EditorTool::Rectangle => "square",
        EditorTool::Ellipse => "circle",
        EditorTool::Line => "minus",
        EditorTool::Arrow => "arrow-right",
        EditorTool::Freehand => "pencil",
        EditorTool::Text => "type",
        EditorTool::SpeechBalloon => "message-square",
        EditorTool::Step => "hash",
        EditorTool::Image => "image",
        EditorTool::Emoji => "smile",
        EditorTool::Cursor => "mouse-pointer",
        EditorTool::Highlight => "highlighter",
        EditorTool::SmartEraser => "eraser",
        EditorTool::Blur => "droplet",
        EditorTool::Pixelate => "grid-2x2",
        EditorTool::Magnify => "search",
        EditorTool::Spotlight => "lightbulb",
        EditorTool::Crop => "crop",
        EditorTool::CutOut => "scissors",
    }
}

/// Icon of a toolbar item: a tool's own, or the item's (File, Background, Image effects).
#[must_use]
pub fn item_icon(id: &str, tool: Option<EditorTool>) -> &'static str {
    // Tools have their own icon
    if let Some(tool) = tool {
        return tool_icon(tool);
    }
    // The three items that are not tools
    match id {
        FILE_ITEM_ID => "file",
        BACKGROUND_ITEM_ID => "wallpaper",
        _ => "sparkles",
    }
}

/// The hotkey a press records: `Some("")` clears, `Some("Ctrl+L")` sets, `None` leaves the box as it is.
#[must_use]
pub fn hotkey_from_key_down(event: &KeyEvent<'_>, mac: bool) -> Option<String> {
    // Backspace and Delete empty the box
    if event.code == "Backspace" || event.code == "Delete" {
        return Some(String::new());
    }
    // A modifier on its own is not a hotkey yet
    if MODIFIER_CODES.contains(&event.code) {
        return None;
    }
    // Keys the editor has no name for (media keys) change nothing
    let name = editor_key_name(event.code, mac)?;
    let held = editor_modifiers(event, mac);
    // ⌘ was folded into Ctrl by the editor's modifier reading
    Some(format_hotkey(
        &name,
        &HotkeyModifiers {
            ctrl: held.ctrl,
            shift: held.shift,
            alt: held.alt,
            meta: held.meta,
        },
    ))
}

/// One row of the customisation dialog as plain data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraftRow {
    /// Item id.
    pub id: String,
    /// Resolved name.
    pub name: String,
    /// Icon name.
    pub icon: &'static str,
    /// Hotkey text.
    pub hotkey: String,
    /// The hotkey box records presses.
    pub hotkey_editable: bool,
    /// Shown on the toolbar.
    pub visible: bool,
    /// The visibility switch works.
    pub visible_editable: bool,
    /// Starts a group.
    pub group: bool,
    /// Can move up.
    pub can_up: bool,
    /// Can move down.
    pub can_down: bool,
}

/// The items being edited; nothing reaches the editor until `save`.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    items: Vec<ToolbarItem>,
}

impl Draft {
    /// A draft of the current items.
    #[must_use]
    pub const fn new(items: Vec<ToolbarItem>) -> Self {
        Self { items }
    }

    /// The items in order.
    #[must_use]
    pub fn items(&self) -> &[ToolbarItem] {
        &self.items
    }

    /// The item with an id.
    fn item_mut(&mut self, id: &str) -> Option<&mut ToolbarItem> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Records a press into the item's hotkey box; fixed hotkeys ignore it.
    pub fn record_hotkey(&mut self, id: &str, event: &KeyEvent<'_>, mac: bool) {
        let hotkey = hotkey_from_key_down(event, mac);
        // A modifier alone or an unnamed key leaves the box as it is
        let Some(hotkey) = hotkey else {
            return;
        };
        // Only editable boxes record
        if let Some(item) = self.item_mut(id).filter(|i| i.is_hotkey_editable) {
            item.hotkey = hotkey;
        }
    }

    /// Shows or hides an item; the File item cannot be hidden.
    pub fn toggle_visible(&mut self, id: &str) {
        // Items whose visibility is fixed stay as they are
        if let Some(item) = self.item_mut(id).filter(|i| i.is_visibility_editable) {
            item.is_visible = !item.is_visible;
        }
    }

    /// Starts or ends a group at an item.
    pub fn toggle_group(&mut self, id: &str) {
        // Unknown ids change nothing
        if let Some(item) = self.item_mut(id) {
            item.begin_group = !item.begin_group;
        }
    }

    /// Moves the item at `index` by `delta` places; past either end does nothing.
    pub fn move_item(&mut self, index: usize, delta: isize) {
        let target = index.checked_add_signed(delta);
        // Out of range (before the start or past the end) does nothing
        let Some(target) = target.filter(|t| *t < self.items.len() && index < self.items.len()) else {
            return;
        };
        let item = self.items.remove(index);
        self.items.insert(target, item);
    }

    /// Back to the default toolbar.
    pub fn reset(&mut self) {
        self.items = create_default_toolbar();
    }

    /// Every hotkey problem, in item order.
    #[must_use]
    pub fn issues(&self) -> Vec<HotkeyIssue> {
        let rows: Vec<ToolHotkeyItem> = self
            .items
            .iter()
            .map(|i| ToolHotkeyItem {
                id: i.id.clone(),
                hotkey: i.hotkey.clone(),
                is_hotkey_editable: i.is_hotkey_editable,
            })
            .collect();
        validate_toolbar_hotkeys(&rows)
    }

    /// OK is possible only when every hotkey is valid and unique.
    #[must_use]
    pub fn can_save(&self) -> bool {
        self.issues().is_empty()
    }

    /// The line for the first problem; `None` when all is well. `name` resolves an item id to its shown name; `invalid`
    /// (`%name%`) and `duplicate` (`%name%`, `%other%`, `%hotkey%`) are the translated texts.
    #[must_use]
    pub fn error_with(
        &self,
        name: &dyn Fn(&str) -> String,
        (invalid, duplicate): (&str, &str),
    ) -> Option<String> {
        let issues = self.issues();
        // The first problem is the one shown
        let first = issues.first()?;
        // An invalid hotkey names its item; a duplicate names both items and the key
        Some(match first {
            HotkeyIssue::Invalid { id, .. } => invalid.replace("%name%", &name(id)),
            HotkeyIssue::Duplicate { id, other_id, hotkey } => duplicate
                .replace("%name%", &name(id))
                .replace("%other%", &name(other_id))
                .replace("%hotkey%", hotkey),
        })
    }

    /// The dialog's rows; `name` resolves an item id to its shown name.
    #[must_use]
    pub fn rows(&self, name: &dyn Fn(&str) -> String) -> Vec<DraftRow> {
        let count = self.items.len();
        self.items
            .iter()
            .enumerate()
            .map(|(index, item)| DraftRow {
                id: item.id.clone(),
                name: name(&item.id),
                icon: item_icon(&item.id, item.tool),
                hotkey: item.hotkey.clone(),
                hotkey_editable: item.is_hotkey_editable,
                visible: item.is_visible,
                visible_editable: item.is_visibility_editable,
                group: item.begin_group,
                can_up: index > 0,
                can_down: index + 1 < count,
            })
            .collect()
    }

    /// The options to store (what the editor reads back with `create_toolbar_from_options`).
    #[must_use]
    pub fn save(&self) -> Vec<ToolbarItemOptions> {
        toolbar_to_options(&self.items)
    }

    /// Whether an item is the File item (always visible).
    #[must_use]
    pub fn is_file(item: &ToolbarItem) -> bool {
        item.id == FILE_ITEM_ID
    }
}
