//! What the workflows feature tells this one: who owns watch folders and which.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Whose task settings a watch belongs to: the application defaults, or the workflow at an index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OwnerRef {
    /// The default task settings.
    Default,
    /// The workflow at this place of the hotkeys list.
    Workflow {
        /// Position in the list.
        index: usize,
    },
}

/// One `WatchFolderSettings`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Folder {
    /// The folder (may hold `%Variables%`); user content.
    pub path: String,
    /// Wildcard on the file name (`*`, `?`); empty matches everything.
    pub filter: String,
    /// Also watch subfolders.
    pub include_subdirectories: bool,
    /// Move the file into the screenshots folder before uploading.
    pub move_files_to_screenshots_folder: bool,
}

/// One owner of watch folders with the settings its uploads run with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Owner {
    /// Who owns it.
    pub owner: OwnerRef,
    /// `WatchFolderEnabled`: a disabled owner registers nothing.
    #[serde(default)]
    pub enabled: bool,
    /// `WatchFolderList`.
    #[serde(default)]
    pub folders: Vec<Folder>,
    /// The effective task settings (user content), read when a file arrives.
    #[serde(default)]
    pub settings: Value,
}

/// Exactly what a registration reads: for each enabled owner the root, filter and the two flags of every folder.
/// Disabled owners register nothing, so they are left out. Two equal signatures need no re-registration.
pub fn signature(owners: &[Owner], expand: &dyn Fn(&str) -> String) -> String {
    let rows: Vec<Value> = owners
        .iter()
        // Disabled owners watch nothing
        .filter(|o| o.enabled)
        .flat_map(|o| {
            o.folders.iter().map(move |f| {
                serde_json::json!([
                    o.owner,
                    expand(&f.path),
                    f.filter,
                    f.include_subdirectories,
                    f.move_files_to_screenshots_folder
                ])
            })
        })
        .collect();
    Value::Array(rows).to_string()
}
