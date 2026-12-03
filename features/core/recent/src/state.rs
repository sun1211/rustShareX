//! State of the recent-tasks list.

use serde::{Deserialize, Serialize, Serializer};
use std::sync::Arc;
use sx_platform::clipboard::Clipboard;
use sx_platform::launcher::Launcher;

/// Original: `RecentTasksMaxCount` is 1–100.
pub fn clamp_recent_count(n: u32) -> u32 {
    n.clamp(1, 100)
}

/// One finished task as the tray menu remembers it (`$TS RecentTask`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentTask {
    /// File the task wrote.
    #[serde(rename = "filePath", default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    /// Result URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Thumbnail URL.
    #[serde(rename = "thumbnailURL", default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    #[serde(rename = "deletionURL", default, skip_serializing_if = "Option::is_none")]
    pub deletion_url: Option<String>,
    /// Shortened URL.
    #[serde(rename = "shortenedURL", default, skip_serializing_if = "Option::is_none")]
    pub shortened_url: Option<String>,
    /// When the task finished (ISO 8601, supplied by the caller: commands have no clock).
    #[serde(default)]
    pub time: String,
}

impl RecentTask {
    /// What the task offers to open: the shortened URL, else the URL, else the file (`??` order of the original).
    pub fn primary(&self) -> &str {
        // The first value that exists wins even when it is empty, as with `??` in the source.
        self.shortened_url
            .as_deref()
            .or(self.url.as_deref())
            .or(self.file_path.as_deref())
            .unwrap_or("")
    }

    /// What the tray menu shows for the task: the file name for a file, the whole link for a link (`$TS recentLabel`).
    pub fn label(&self) -> String {
        let source = self.primary();
        // A file with no URL shows its name only; either kind of separator ends the folder part
        match (&self.file_path, &self.url) {
            (Some(path), None) => path.rsplit(['/', '\\']).next().unwrap_or(source).to_owned(),
            _ => source.to_owned(),
        }
    }

    /// True when `primary` is a link rather than a file.
    pub fn primary_is_link(&self) -> bool {
        // A file is only the answer when neither URL exists.
        self.shortened_url.is_some() || self.url.is_some()
    }
}

/// The list and its settings. The list is `serde(skip)`: it holds URLs and paths.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RecentState {
    /// Oldest first, as stored.
    #[serde(skip)]
    pub tasks: Vec<RecentTask>,
    /// How many tasks are kept.
    pub count: usize,
    /// `RecentTasksMaxCount`, already clamped.
    pub max_count: u32,
    /// `RecentTasksTrayMenuMostRecentFirst`.
    pub most_recent_first: bool,
    /// `RecentTasksSave`.
    pub save: bool,
    /// What the settings feature stores: the list when `save` is on, else nothing (published by `recent.persist`).
    #[serde(skip)]
    pub persisted: Option<Vec<RecentTask>>,
    /// Bumped on every change so views redraw.
    pub revision: u64,
}

impl Default for RecentState {
    fn default() -> Self {
        Self {
            tasks: Vec::new(),
            count: 0,
            // Original default.
            max_count: 10,
            most_recent_first: false,
            save: false,
            persisted: None,
            revision: 0,
        }
    }
}

impl RecentState {
    /// Drops the oldest entries beyond the limit (`RecentTaskManager.MaxCount` setter).
    pub fn trim(&mut self) {
        let max = clamp_recent_count(self.max_count) as usize;
        // Remove from the front: the oldest go first.
        if self.tasks.len() > max {
            let extra = self.tasks.len() - max;
            self.tasks.drain(..extra);
        }
        self.count = self.tasks.len();
        self.revision += 1;
    }

    /// The tray submenu order.
    pub fn tray_items(&self) -> Vec<RecentTask> {
        let mut items = self.tasks.clone();
        // The setting reverses the stored (oldest first) order.
        if self.most_recent_first {
            items.reverse();
        }
        items
    }
}

/// Launcher and clipboard, reachable from commands through a slice. Never written.
#[derive(Clone)]
pub struct RecentEnv {
    /// Opens links and files.
    pub launcher: Arc<dyn Launcher>,
    /// Copies links.
    pub clipboard: Arc<dyn Clipboard>,
}

impl Serialize for RecentEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing worth inspecting.
        serializer.serialize_unit()
    }
}
