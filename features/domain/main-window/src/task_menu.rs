//! The context menu of the thumbnail grid: which actions apply to the selected tasks (S-SHELL-01, F-TASK-25).
//!
//! Original: `UploadInfoManager` + `UploadInfoStatus` (the menu of the main window's thumbnail list). Ported from:
//! `$TS packages/core/src/features/task-actions/model.ts` (`statusOf`, `buildTaskContextMenu`) and
//! `services/task-actions-service.ts` (`PENDING_ACTIONS`). Pure: the host answers which files exist.

/// Extensions of picture files.
const IMAGE_EXTENSIONS: [&str; 9] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico"];
/// Extensions of video files.
const VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "webm", "mkv", "mov", "avi", "wmv", "flv", "m4v"];
/// Extensions of text files.
const TEXT_EXTENSIONS: [&str; 15] = [
    "txt", "log", "md", "json", "xml", "csv", "html", "htm", "css", "js", "ts", "cs", "ini", "yaml", "yml",
];

/// Actions the `tasks.action` command cannot run yet: the menu lists them, disabled (`$TS` `PENDING_ACTIONS` plus the
/// copy entries that need a clipboard picture or file the command does not write yet).
pub const UNAVAILABLE_ACTIONS: [&str; 26] = [
    "upload",
    "download",
    "edit-image",
    "resize-image",
    "trim-video",
    "trim-gif",
    "beautify-image",
    "add-effects",
    "pin",
    "delete-remote",
    "shorten-url",
    "share-url",
    "analyze-image",
    "lens-search",
    "bing-search",
    "show-qr",
    "ocr",
    "combine-horizontal",
    "combine-vertical",
    "show-response",
    "copy-file",
    "copy-image",
    "copy-image-dimensions",
    "copy-text",
    "copy-thumbnail-file",
    "copy-thumbnail-image",
];

/// What the grid knows about one task (the fields of `TaskInfo` the menu reads).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskFacts {
    /// The local file.
    pub file_path: Option<String>,
    /// The local thumbnail file.
    pub thumbnail_path: Option<String>,
    /// The result URL.
    pub url: Option<String>,
    /// The shortened URL.
    pub shortened_url: Option<String>,
    /// The thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// The deletion URL.
    pub deletion_url: Option<String>,
    /// `InQueue`, `Preparing`, `Working`, `Stopping`, `Completed`, `Failed`, `Stopped`.
    pub status: String,
    /// How many errors the result has.
    pub error_count: usize,
}

/// What is known about a task right now (`UploadInfoStatus`).
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskItemStatus {
    /// The result has a URL.
    pub is_url_exist: bool,
    /// The result has a shortened URL.
    pub is_shortened_url_exist: bool,
    /// The result has a thumbnail URL.
    pub is_thumbnail_url_exist: bool,
    /// The result has a deletion URL.
    pub is_deletion_url_exist: bool,
    /// The URL points to a file (it has an extension).
    pub is_file_url: bool,
    /// The URL points to a picture.
    pub is_image_url: bool,
    /// The task has a file path with an extension.
    pub is_file_path_valid: bool,
    /// That file exists.
    pub is_file_exist: bool,
    /// The local thumbnail exists.
    pub is_thumbnail_file_exist: bool,
    /// The file is a picture.
    pub is_image_file: bool,
    /// The file is a video.
    pub is_video_file: bool,
    /// The file is text.
    pub is_text_file: bool,
    /// The file is an animated GIF.
    pub is_gif_file: bool,
    /// The task is preparing, working or stopping.
    pub is_working: bool,
    /// The result has errors.
    pub has_errors: bool,
}

/// The extension of a path or URL, lower case; the query and fragment are not part of it.
pub fn extension_of(path: &str) -> String {
    // The query string or fragment is not part of the file name
    let name = path.split(['?', '#']).next().unwrap_or("");
    let separator = name.rfind(['/', '\\']);
    // A dot only inside a folder name is no extension
    match name.rfind('.') {
        Some(dot) if separator.is_none_or(|s| dot > s) => name.get(dot + 1..).unwrap_or("").to_lowercase(),
        Some(_) | None => String::new(),
    }
}

/// A non-empty text.
fn present(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|v| !v.is_empty())
}

/// The status of a task; `file_exists` answers for a path (the host checks the file system).
pub fn status_of(task: &TaskFacts, file_exists: &dyn Fn(&str) -> bool) -> TaskItemStatus {
    // Absent values read as empty: an empty text means "not present"
    let url = task.url.as_deref().unwrap_or("");
    let path = task.file_path.as_deref().unwrap_or("");
    let is_file_url = !url.is_empty() && !extension_of(url).is_empty();
    let is_file_path_valid = !path.is_empty() && !extension_of(path).is_empty();
    let is_file_exist = is_file_path_valid && file_exists(path);
    let thumbnail = task.thumbnail_path.as_deref().unwrap_or("");
    let ext = extension_of(path);
    TaskItemStatus {
        is_url_exist: !url.is_empty(),
        is_shortened_url_exist: present(&task.shortened_url),
        is_thumbnail_url_exist: present(&task.thumbnail_url),
        is_deletion_url_exist: present(&task.deletion_url),
        is_file_url,
        is_image_url: is_file_url && IMAGE_EXTENSIONS.contains(&extension_of(url).as_str()),
        is_file_path_valid,
        is_file_exist,
        is_thumbnail_file_exist: !thumbnail.is_empty()
            && !extension_of(thumbnail).is_empty()
            && file_exists(thumbnail),
        is_image_file: is_file_exist && IMAGE_EXTENSIONS.contains(&ext.as_str()),
        is_video_file: is_file_exist && VIDEO_EXTENSIONS.contains(&ext.as_str()),
        is_text_file: is_file_exist && TEXT_EXTENSIONS.contains(&ext.as_str()),
        is_gif_file: is_file_exist && ext == "gif",
        is_working: ["Preparing", "Working", "Stopping"].contains(&task.status.as_str()),
        has_errors: task.error_count > 0,
    }
}

/// One entry of the task menu. Labels are keys (`taskMenu.open`); entries the host cannot run are `disabled`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskMenuEntry {
    /// A command.
    Item {
        /// The action id (`open-file`, `copy-url`...).
        id: String,
        /// The label key.
        label: String,
        /// Listed but not available.
        disabled: bool,
        /// The label is text, not a key (the names of external programs).
        literal: bool,
    },
    /// A nested list.
    Submenu {
        /// The submenu id (`open`, `copy`...).
        id: String,
        /// The label key.
        label: String,
        /// The entries.
        items: Vec<TaskMenuEntry>,
    },
    /// A divider.
    Separator {
        /// The divider id.
        id: String,
    },
}

impl TaskMenuEntry {
    /// The id of the entry.
    pub fn id(&self) -> &str {
        // Every kind carries an id
        match self {
            Self::Item { id, .. } | Self::Submenu { id, .. } | Self::Separator { id } => id,
        }
    }
}

/// What the menu needs besides the selection.
#[derive(Clone, Debug, Default)]
pub struct TaskMenuContext {
    /// Names of the configured external programs (Run action).
    pub action_names: Vec<String>,
    /// Action ids listed but disabled.
    pub unavailable: Vec<String>,
}

/// A separator.
fn sep(id: &str) -> TaskMenuEntry {
    TaskMenuEntry::Separator { id: id.to_owned() }
}

/// An entry; it is disabled when its action (the part before `:`) is unavailable.
fn item(id: &str, label: &str, ctx: &TaskMenuContext) -> TaskMenuEntry {
    let action = id.split(':').next().unwrap_or(id);
    TaskMenuEntry::Item {
        id: id.to_owned(),
        label: label.to_owned(),
        disabled: ctx.unavailable.iter().any(|u| u == action),
        literal: false,
    }
}

/// An entry only when `condition` holds.
fn when(condition: bool, entry: impl FnOnce() -> TaskMenuEntry) -> Option<TaskMenuEntry> {
    condition.then(entry)
}

/// The entries that apply (the `None`s are dropped).
fn kept(entries: Vec<Option<TaskMenuEntry>>) -> Vec<TaskMenuEntry> {
    entries.into_iter().flatten().collect()
}

/// The Open submenu entries; they follow the first selected task.
fn open_entries(first: &TaskItemStatus, ctx: &TaskMenuContext) -> Vec<TaskMenuEntry> {
    kept(vec![
        when(first.is_url_exist, || item("open-url", "taskMenu.url", ctx)),
        when(first.is_shortened_url_exist, || {
            item("open-shortened-url", "taskMenu.shortenedUrl", ctx)
        }),
        when(first.is_thumbnail_url_exist, || {
            item("open-thumbnail-url", "taskMenu.thumbnailUrl", ctx)
        }),
        when(first.is_deletion_url_exist, || {
            item("open-deletion-url", "taskMenu.deletionUrl", ctx)
        }),
        when(first.is_file_exist, || item("open-file", "taskMenu.file", ctx)),
        when(first.is_file_exist, || {
            item("open-folder", "taskMenu.folder", ctx)
        }),
        when(first.is_thumbnail_file_exist, || {
            item("open-thumbnail-file", "taskMenu.thumbnailFile", ctx)
        }),
    ])
}

/// The Copy submenu entries: single-task data follows the first task, text copies any task that has it.
fn copy_entries(
    selection: &[TaskItemStatus],
    first: &TaskItemStatus,
    ctx: &TaskMenuContext,
) -> Vec<TaskMenuEntry> {
    let any = |predicate: &dyn Fn(&TaskItemStatus) -> bool| selection.iter().any(predicate);
    kept(vec![
        when(any(&|s| s.is_url_exist), || item("copy-url", "taskMenu.url", ctx)),
        when(any(&|s| s.is_shortened_url_exist), || {
            item("copy-shortened-url", "taskMenu.shortenedUrl", ctx)
        }),
        when(any(&|s| s.is_thumbnail_url_exist), || {
            item("copy-thumbnail-url", "taskMenu.thumbnailUrl", ctx)
        }),
        when(any(&|s| s.is_deletion_url_exist), || {
            item("copy-deletion-url", "taskMenu.deletionUrl", ctx)
        }),
        when(first.is_file_exist, || item("copy-file", "taskMenu.file", ctx)),
        when(first.is_image_file, || item("copy-image", "taskMenu.image", ctx)),
        when(first.is_image_file, || {
            item("copy-image-dimensions", "taskMenu.imageDimensions", ctx)
        }),
        when(first.is_text_file, || item("copy-text", "taskMenu.text", ctx)),
        when(first.is_thumbnail_file_exist, || {
            item("copy-thumbnail-file", "taskMenu.thumbnailFile", ctx)
        }),
        when(first.is_thumbnail_file_exist, || {
            item("copy-thumbnail-image", "taskMenu.thumbnailImage", ctx)
        }),
        when(any(&|s| s.is_url_exist), || {
            item("copy-html-link", "taskMenu.htmlLink", ctx)
        }),
        when(any(&|s| s.is_image_url), || {
            item("copy-html-image", "taskMenu.htmlImage", ctx)
        }),
        when(any(&|s| s.is_image_url && s.is_thumbnail_url_exist), || {
            item("copy-html-linked-image", "taskMenu.htmlLinkedImage", ctx)
        }),
        when(any(&|s| s.is_url_exist), || {
            item("copy-forum-link", "taskMenu.forumLink", ctx)
        }),
        when(any(&|s| s.is_image_url), || {
            item("copy-forum-image", "taskMenu.forumImage", ctx)
        }),
        when(any(&|s| s.is_image_url && s.is_thumbnail_url_exist), || {
            item("copy-forum-linked-image", "taskMenu.forumLinkedImage", ctx)
        }),
        when(any(&|s| s.is_url_exist), || {
            item("copy-markdown-link", "taskMenu.markdownLink", ctx)
        }),
        when(any(&|s| s.is_image_url), || {
            item("copy-markdown-image", "taskMenu.markdownImage", ctx)
        }),
        when(any(&|s| s.is_image_url && s.is_thumbnail_url_exist), || {
            item("copy-markdown-linked-image", "taskMenu.markdownLinkedImage", ctx)
        }),
        when(any(&|s| s.is_file_path_valid), || {
            item("copy-file-path", "taskMenu.filePath", ctx)
        }),
        when(any(&|s| s.is_file_path_valid), || {
            item("copy-file-name", "taskMenu.fileName", ctx)
        }),
        when(any(&|s| s.is_file_path_valid), || {
            item("copy-file-name-ext", "taskMenu.fileNameWithExtension", ctx)
        }),
        when(any(&|s| s.is_file_path_valid), || {
            item("copy-folder", "taskMenu.folderPath", ctx)
        }),
    ])
}

/// The entries between the first and the second divider: upload, editors and the Run action list.
fn tool_entries(
    selection: &[TaskItemStatus],
    first: &TaskItemStatus,
    ctx: &TaskMenuContext,
) -> Vec<TaskMenuEntry> {
    let mut entries = kept(vec![
        when(first.is_file_exist, || item("upload", "taskMenu.upload", ctx)),
        when(first.is_file_url, || item("download", "taskMenu.download", ctx)),
        when(first.is_image_file, || {
            item("edit-image", "taskMenu.editImage", ctx)
        }),
        when(selection.iter().any(|s| s.is_image_file), || {
            item("resize-image", "taskMenu.resizeImage", ctx)
        }),
        when(first.is_video_file, || {
            item("trim-video", "taskMenu.trimVideo", ctx)
        }),
        when(first.is_gif_file, || item("trim-gif", "taskMenu.trimGif", ctx)),
        when(first.is_image_file, || {
            item("beautify-image", "taskMenu.beautifyImage", ctx)
        }),
        when(first.is_image_file, || {
            item("add-effects", "taskMenu.addEffects", ctx)
        }),
        when(first.is_image_file, || item("pin", "taskMenu.pin", ctx)),
    ]);
    // Run action needs an existing file and at least one configured program
    if first.is_file_exist && !ctx.action_names.is_empty() {
        // One entry per program, labelled with its name as it is
        let items = ctx
            .action_names
            .iter()
            .enumerate()
            // The program's name is the label as it is
            .map(
                // An item is marked literal; any other entry passes unchanged
                |(index, name)| match item(&format!("run-action:{index}"), name, ctx) {
                    TaskMenuEntry::Item {
                        id, label, disabled, ..
                    } => TaskMenuEntry::Item {
                        id,
                        label,
                        disabled,
                        literal: true,
                    },
                    other => other,
                },
            )
            .collect();
        entries.push(TaskMenuEntry::Submenu {
            id: "run-action".to_owned(),
            label: "taskMenu.runAction".to_owned(),
            items,
        });
    }
    entries
}

/// The context menu for a selection. Entries about one task's data use the first selected task, as the original does;
/// entries that do not apply are not listed. Nothing selected gives the background menu (Clear only).
pub fn build_task_context_menu(selection: &[TaskItemStatus], ctx: &TaskMenuContext) -> Vec<TaskMenuEntry> {
    // Nothing selected: the background menu
    let Some(first) = selection.first() else {
        return vec![item("clear", "taskMenu.clear", ctx)];
    };
    let mut nodes = kept(vec![
        when(first.has_errors, || {
            item("show-errors", "taskMenu.showErrors", ctx)
        }),
        when(selection.iter().any(|s| s.is_working), || {
            item("stop", "taskMenu.stop", ctx)
        }),
    ]);
    // Open and Copy appear only when at least one entry applies
    let open = open_entries(first, ctx);
    // Open appears only when an entry applies
    if !open.is_empty() {
        nodes.push(TaskMenuEntry::Submenu {
            id: "open".to_owned(),
            label: "taskMenu.open".to_owned(),
            items: open,
        });
    }
    let copy = copy_entries(selection, first, ctx);
    // Copy appears only when an entry applies
    if !copy.is_empty() {
        nodes.push(TaskMenuEntry::Submenu {
            id: "copy".to_owned(),
            label: "taskMenu.copy".to_owned(),
            items: copy,
        });
    }
    nodes.push(sep("sep-1"));
    nodes.extend(tool_entries(selection, first, ctx));
    nodes.push(sep("sep-2"));
    nodes.extend(kept(vec![
        Some(item("delete-item", "taskMenu.deleteItem", ctx)),
        when(selection.iter().any(|s| s.is_file_exist), || {
            item("delete-file", "taskMenu.deleteFile", ctx)
        }),
        when(first.is_deletion_url_exist, || {
            item("delete-remote", "taskMenu.deleteRemote", ctx)
        }),
    ]));
    nodes.push(sep("sep-3"));
    nodes.extend(kept(vec![
        when(first.is_image_file, || {
            item("analyze-image", "taskMenu.analyzeImage", ctx)
        }),
        when(first.is_image_file, || item("lens-search", "taskMenu.lens", ctx)),
        when(first.is_image_file, || item("bing-search", "taskMenu.bing", ctx)),
        when(first.is_image_file, || item("show-qr", "taskMenu.qr", ctx)),
        when(first.is_image_file, || item("ocr", "taskMenu.ocr", ctx)),
    ]));
    // Combine needs at least two image files in the selection
    if selection.iter().filter(|s| s.is_image_file).count() > 1 {
        nodes.push(TaskMenuEntry::Submenu {
            id: "combine".to_owned(),
            label: "taskMenu.combine".to_owned(),
            items: vec![
                item("combine-horizontal", "taskMenu.horizontally", ctx),
                item("combine-vertical", "taskMenu.vertically", ctx),
            ],
        });
    }
    nodes.extend(kept(vec![
        when(first.is_url_exist || first.has_errors, || {
            item("show-response", "taskMenu.showResponse", ctx)
        }),
        Some(sep("sep-4")),
        Some(item("clear", "taskMenu.clear", ctx)),
    ]));
    nodes
}

/// Every item id of a menu, depth first (the tests and the e2e table read this list).
pub fn flatten_ids(nodes: &[TaskMenuEntry]) -> Vec<String> {
    let mut ids = Vec::new();
    // Items are leaves, submenus recurse, separators carry nothing
    for node in nodes {
        // One arm per entry kind
        match node {
            TaskMenuEntry::Item { id, .. } => ids.push(id.clone()),
            TaskMenuEntry::Submenu { items, .. } => ids.extend(flatten_ids(items)),
            TaskMenuEntry::Separator { .. } => {}
        }
    }
    ids
}
