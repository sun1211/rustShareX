//! What a thumbnail tile shows (S-SHELL-01) and the empty-state hotkey tips.
//!
//! Ported from: `$TS packages/ui-dom/src/main-window/{tiles,empty-state,main-window}.ts(x)`.

use serde_json::Value;

/// The fields of a task a tile needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileTask {
    /// Task id.
    pub id: String,
    /// `image`, `text` or `file`.
    pub data_type: String,
    /// Display name.
    pub file_name: String,
    /// Local file.
    pub file_path: Option<String>,
    /// Status name (`InQueue`, `Working`, `Failed`, `Completed`…).
    pub status: String,
    /// Number of errors of the result.
    pub error_count: usize,
}

/// How a tile is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    /// Thumbnail.
    Image,
    /// Placeholder with a play badge.
    Video,
    /// Text icon.
    Text,
    /// File icon.
    File,
}

/// Extensions treated as video (their data type is `file`).
const VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "webm", "mkv", "avi", "mov", "wmv", "flv", "m4v"];

/// The kind of a tile; a video extension wins over the data type.
pub fn tile_kind(task: &TileTask) -> TileKind {
    // The path wins over the display name
    let name = task.file_path.as_deref().unwrap_or(&task.file_name);
    let extension = name.rsplit('.').next().unwrap_or("").to_lowercase();
    // Videos are data type `file` with a video extension
    if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
        // The extension decides
        return TileKind::Video;
    }
    // Otherwise the data type decides
    match task.data_type.as_str() {
        "image" => TileKind::Image,
        "text" => TileKind::Text,
        _ => TileKind::File,
    }
}

/// The failed badge shows for tasks that ended with errors.
pub fn is_tile_failed(task: &TileTask) -> bool {
    task.error_count > 0 || task.status == "Failed"
}

/// Working tasks show the progress bar; queued ones an empty bar.
pub fn is_tile_working(task: &TileTask) -> bool {
    ["InQueue", "Preparing", "Working", "Stopping"].contains(&task.status.as_str())
}

/// The tile size of the opaque `ThumbnailSize` setting; 200 x 150 when missing or malformed.
pub fn thumbnail_size_of(value: &Value) -> (u32, u32) {
    let side = |lower: &str, upper: &str| {
        value
            .get(lower)
            .or_else(|| value.get(upper))
            .and_then(Value::as_f64)
            .filter(|n| *n > 0.0)
    };
    // Both sides must be positive numbers
    match (side("width", "Width"), side("height", "Height")) {
        (Some(w), Some(h)) => (w as u32, h as u32),
        _ => (200, 150),
    }
}

/// Tooltip lines of a tile: file name, status and URL (empty lines are dropped).
pub fn tile_tooltip(task: &TileTask, status_text: &str, url: Option<&str>) -> String {
    [Some(task.file_name.as_str()), Some(status_text), url]
        .into_iter()
        .flatten()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Two different image tiles that both hold a file can be combined (Original: `CanCombineThumbnails`).
pub fn can_combine_tiles(source: Option<&TileTask>, target: &TileTask) -> bool {
    // No tile is dragged, or it is dropped on itself
    let Some(source) = source.filter(|s| s.id != target.id) else {
        return false;
    };
    source.file_path.is_some()
        && target.file_path.is_some()
        && tile_kind(source) == TileKind::Image
        && tile_kind(target) == TileKind::Image
}

/// One empty-state row: a hotkey, what it does and whether it registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyTip {
    /// WinForms key names joined by commas.
    pub hotkey: String,
    /// Workflow description or job name.
    pub description: String,
    /// `registered`, `failed` or `not-configured`.
    pub status: String,
}

/// The workflows with their hotkey and registration status; `describe` names a job.
pub fn hotkey_tips_of(
    workflows: &[Value],
    statuses: &[String],
    describe: &dyn Fn(&str) -> String,
) -> Vec<HotkeyTip> {
    workflows
        .iter()
        .enumerate()
        .map(|(index, workflow)| {
            let text = |path: [&str; 2]| {
                workflow
                    .get(path[0])
                    .and_then(|v| v.get(path[1]))
                    .and_then(Value::as_str)
                    .unwrap_or("")
            };
            let description = text(["taskSettings", "description"]);
            // A workflow without its own description shows the job's name
            let description = if description.is_empty() {
                describe(text(["taskSettings", "job"]))
            } else {
                description.to_owned()
            };
            HotkeyTip {
                hotkey: text(["hotkeyInfo", "hotkey"]).to_owned(),
                description,
                status: statuses
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| "not-configured".to_owned()),
            }
        })
        .collect()
}

/// Only configured hotkeys are listed (a workflow without a hotkey has nothing to press).
pub fn configured_tips(tips: &[HotkeyTip]) -> Vec<&HotkeyTip> {
    tips.iter()
        .filter(|t| !t.hotkey.trim().is_empty() && t.hotkey != "None")
        .collect()
}
