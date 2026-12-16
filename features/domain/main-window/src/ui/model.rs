//! What the main window reads each frame: tasks, settings and the menu tree (view model of S-SHELL-01).
//!
//! Original: `MainWindowViewModel` + `ThumbnailItemViewModel`. Ported from: `$TS main-window.tsx` props.

use crate::tiles::TileTask;
use serde_json::Value;
use sx_menu_model::MenuNode;

/// One task as the grid shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskView {
    /// The fields the tile kind and badges follow.
    pub tile: TileTask,
    /// Status in words (tooltip).
    pub status_text: String,
    /// The result URL, when there is one.
    pub url: Option<String>,
    /// The shortened URL, when there is one.
    pub short_url: Option<String>,
    /// The local thumbnail file, when there is one.
    pub thumbnail_path: Option<String>,
    /// The thumbnail URL, when there is one.
    pub thumbnail_url: Option<String>,
    /// The deletion URL, when there is one.
    pub deletion_url: Option<String>,
    /// Upload progress 0..=100 while the task works.
    pub progress: Option<u8>,
}

/// Everything one frame of the main window shows.
#[derive(Clone, Debug, Default)]
pub struct MainData {
    /// One tile per task, in display order.
    pub tasks: Vec<TaskView>,
    /// The application settings document (theme, thumbnail options).
    pub application: Option<Value>,
    /// The workflows (hotkey tips).
    pub workflows: Vec<Value>,
    /// Registration status per workflow: `registered`, `failed` or `not-configured`.
    pub statuses: Vec<String>,
    /// The navigation menu tree.
    pub menu: Vec<MenuNode>,
    /// Thumbnail size.
    pub thumbnail_size: (u32, u32),
    /// Whether tile titles show.
    pub show_title: bool,
    /// The title sits below the picture (`ThumbnailTitleLocation: Bottom`), else above it.
    pub title_at_bottom: bool,
    /// Cmd replaces Ctrl in shortcuts.
    pub mac: bool,
    /// The system prefers a dark theme.
    pub system_dark: bool,
}

/// One entry of the task context menu (the host answers "which entries for these tasks").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskMenuNode {
    /// Action id (`open-file`, `copy`…).
    pub id: String,
    /// Translated label.
    pub label: String,
    /// False greys the entry out.
    pub enabled: bool,
    /// A divider instead of an entry.
    pub separator: bool,
    /// Nested entries (a submenu).
    pub children: Vec<TaskMenuNode>,
}

impl TaskMenuNode {
    /// An enabled entry.
    pub fn item(id: &str, label: &str) -> Self {
        Self {
            id: id.to_owned(),
            label: label.to_owned(),
            enabled: true,
            separator: false,
            children: Vec::new(),
        }
    }

    /// A submenu.
    pub fn submenu(id: &str, label: &str, children: Vec<TaskMenuNode>) -> Self {
        Self {
            children,
            ..Self::item(id, label)
        }
    }

    /// A divider.
    pub fn divider() -> Self {
        Self {
            separator: true,
            ..Self::item("separator", "")
        }
    }

    /// The same entry, greyed out.
    pub fn disabled(self) -> Self {
        Self {
            enabled: false,
            ..self
        }
    }
}
