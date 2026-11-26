//! Actions on the tasks of the main window list (`$ORIG UploadInfoManager`, `UploadInfoStatus`, flow 16 §2): what is
//! known about a task and the context menu for a selection.
//!
//! Entries that do not apply to the selection are not listed (hidden); entries the platform or build cannot do yet stay
//! in the menu, disabled with a reason.

use crate::types::TaskStatus;

/// Image extensions of the task list.
pub const TASK_IMAGE_EXTENSIONS: [&str; 9] =
    ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico"];
/// Video extensions of the task list.
pub const TASK_VIDEO_EXTENSIONS: [&str; 8] = ["mp4", "webm", "mkv", "mov", "avi", "wmv", "flv", "m4v"];
/// Text extensions of the task list.
pub const TASK_TEXT_EXTENSIONS: [&str; 15] = [
    "txt", "log", "md", "json", "xml", "csv", "html", "htm", "css", "js", "ts", "cs", "ini", "yaml", "yml",
];

/// The reason shown for entries that wait for a later card.
pub const NOT_AVAILABLE_YET: &str = "not-available-yet";

/// Actions that wait for later cards: listed in the menu, disabled with [`NOT_AVAILABLE_YET`].
pub const PENDING_ACTIONS: [&str; 20] = [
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
];

/// The task data the menu depends on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskItem {
    /// Lifecycle status.
    pub status: TaskStatus,
    /// Result URL.
    pub url: Option<String>,
    /// Shortened URL.
    pub shortened_url: Option<String>,
    /// Thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// Deletion URL.
    pub deletion_url: Option<String>,
    /// Local file path.
    pub file_path: Option<String>,
    /// Local thumbnail path.
    pub thumbnail_file_path: Option<String>,
    /// Number of collected errors.
    pub error_count: usize,
}

/// What is known about a task right now (`$ORIG UploadInfoStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct TaskItemStatus {
    /// A URL exists.
    pub is_url_exist: bool,
    /// A shortened URL exists.
    pub is_shortened_url_exist: bool,
    /// A thumbnail URL exists.
    pub is_thumbnail_url_exist: bool,
    /// A deletion URL exists.
    pub is_deletion_url_exist: bool,
    /// The URL points to a file (it has an extension).
    pub is_file_url: bool,
    /// The URL points to an image.
    pub is_image_url: bool,
    /// The file path has an extension.
    pub is_file_path_valid: bool,
    /// The file exists.
    pub is_file_exist: bool,
    /// The thumbnail file exists.
    pub is_thumbnail_file_exist: bool,
    /// The file is an image.
    pub is_image_file: bool,
    /// The file is a video.
    pub is_video_file: bool,
    /// The file is text.
    pub is_text_file: bool,
    /// The file is a GIF.
    pub is_gif_file: bool,
    /// The task is running.
    pub is_working: bool,
    /// The task has errors.
    pub has_errors: bool,
}

/// Lower-case extension of a path or URL; the query string and fragment are not part of it.
fn extension_of(path: &str) -> String {
    // Cut the query string or fragment
    let name = path.split(['?', '#']).next().unwrap_or("");
    let dot = name.rfind('.');
    let separator = name.rfind(['/', '\\']);
    // A dot only inside a folder name is no extension
    match dot {
        Some(d) if separator.is_none_or(|s| d > s) => name[d + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// The non-empty value of an optional string.
fn present(value: Option<&String>) -> &str {
    value.map_or("", String::as_str)
}

/// Derives the status of a task; `file_exists` asks the OS.
#[must_use]
pub fn status_of(item: &TaskItem, file_exists: &dyn Fn(&str) -> bool) -> TaskItemStatus {
    // 1. An empty string means "not present"
    let url = present(item.url.as_ref());
    let file_path = present(item.file_path.as_ref());
    let thumbnail = present(item.thumbnail_file_path.as_ref());
    let is_file_url = !url.is_empty() && !extension_of(url).is_empty();
    let is_file_path_valid = !file_path.is_empty() && !extension_of(file_path).is_empty();
    let is_file_exist = is_file_path_valid && file_exists(file_path);
    let ext = extension_of(file_path);
    TaskItemStatus {
        is_url_exist: !url.is_empty(),
        is_shortened_url_exist: !present(item.shortened_url.as_ref()).is_empty(),
        is_thumbnail_url_exist: !present(item.thumbnail_url.as_ref()).is_empty(),
        is_deletion_url_exist: !present(item.deletion_url.as_ref()).is_empty(),
        is_file_url,
        is_image_url: is_file_url && TASK_IMAGE_EXTENSIONS.contains(&extension_of(url).as_str()),
        is_file_path_valid,
        is_file_exist,
        is_thumbnail_file_exist: !thumbnail.is_empty()
            && !extension_of(thumbnail).is_empty()
            && file_exists(thumbnail),
        is_image_file: is_file_exist && TASK_IMAGE_EXTENSIONS.contains(&ext.as_str()),
        is_video_file: is_file_exist && TASK_VIDEO_EXTENSIONS.contains(&ext.as_str()),
        is_text_file: is_file_exist && TASK_TEXT_EXTENSIONS.contains(&ext.as_str()),
        is_gif_file: is_file_exist && ext == "gif",
        is_working: matches!(
            item.status,
            TaskStatus::Preparing | TaskStatus::Working | TaskStatus::Stopping
        ),
        has_errors: item.error_count > 0,
    }
}

/// One node of the task context menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskMenuNode {
    /// A clickable entry.
    Item {
        /// Action id, `name` or `name:argument`.
        id: String,
        /// An i18n key, or a literal text when `literal`.
        label: String,
        /// Why the entry is disabled, when it is.
        disabled_reason: Option<String>,
        /// The label is user text, not an i18n key.
        literal: bool,
    },
    /// A submenu.
    Submenu {
        /// Submenu id.
        id: String,
        /// An i18n key.
        label: String,
        /// Entries.
        items: Vec<TaskMenuNode>,
    },
    /// A separator.
    Separator {
        /// Separator id.
        id: String,
    },
}

/// What the menu builder needs besides the selection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskMenuContext {
    /// Labels of the configured external programs.
    pub action_names: Vec<String>,
    /// Names of the custom clipboard formats.
    pub custom_format_names: Vec<String>,
    /// URL shorteners as (id, label).
    pub shorteners: Vec<(String, String)>,
    /// Sharing services as (id, label).
    pub sharing_services: Vec<(String, String)>,
    /// Actions that cannot run yet as (id, reason); they stay in the menu, disabled.
    pub unavailable: Vec<(String, String)>,
}

impl TaskMenuContext {
    /// A context whose unavailable list is [`PENDING_ACTIONS`].
    #[must_use]
    pub fn with_pending_actions(mut self) -> Self {
        self.unavailable = PENDING_ACTIONS
            .iter()
            .map(|id| ((*id).to_string(), NOT_AVAILABLE_YET.to_string()))
            .collect();
        self
    }
}

/// One entry, disabled when its action name is in the unavailable list.
fn item(id: &str, label: &str, ctx: &TaskMenuContext, literal: bool) -> TaskMenuNode {
    // Parameterised ids (`run-action:0`) are looked up by their name
    let name = id.split(':').next().unwrap_or(id);
    let reason = ctx
        .unavailable
        .iter()
        .find(|(candidate, _)| candidate == name)
        .map(|(_, reason)| reason.clone());
    TaskMenuNode::Item {
        id: id.to_string(),
        label: label.to_string(),
        disabled_reason: reason,
        literal,
    }
}

/// The entries of `rows` whose condition holds.
fn applicable(rows: &[(bool, &str, &str)], ctx: &TaskMenuContext) -> Vec<TaskMenuNode> {
    rows.iter()
        .filter(|(applies, _, _)| *applies)
        .map(|(_, id, label)| item(id, label, ctx, false))
        .collect()
}

/// A submenu with these entries.
fn submenu(id: &str, label: &str, items: Vec<TaskMenuNode>) -> TaskMenuNode {
    TaskMenuNode::Submenu {
        id: id.to_string(),
        label: label.to_string(),
        items,
    }
}

/// A separator.
fn separator(id: &str) -> TaskMenuNode {
    TaskMenuNode::Separator { id: id.to_string() }
}

/// The context menu for a selection (flow 16 §2). Single-task entries use the first selected task, as the original
/// does; the copy entries work on every selected task that has the data.
#[must_use]
pub fn build_task_context_menu(selection: &[TaskItemStatus], ctx: &TaskMenuContext) -> Vec<TaskMenuNode> {
    // 1. The first task decides single-task entries; "any" decides the multi-task copies
    let Some(first) = selection.first() else {
        // Nothing selected: the background menu
        return vec![item("clear", "taskMenu.clear", ctx, false)];
    };
    let any = |predicate: fn(&TaskItemStatus) -> bool| selection.iter().any(predicate);
    let mut nodes = applicable(
        &[
            (first.has_errors, "show-errors", "taskMenu.showErrors"),
            (any(|s| s.is_working), "stop", "taskMenu.stop"),
        ],
        ctx,
    );
    // 2. Open submenu: only when at least one entry applies
    let open = applicable(
        &[
            (first.is_url_exist, "open-url", "taskMenu.url"),
            (
                first.is_shortened_url_exist,
                "open-shortened-url",
                "taskMenu.shortenedUrl",
            ),
            (
                first.is_thumbnail_url_exist,
                "open-thumbnail-url",
                "taskMenu.thumbnailUrl",
            ),
            (
                first.is_deletion_url_exist,
                "open-deletion-url",
                "taskMenu.deletionUrl",
            ),
            (first.is_file_exist, "open-file", "taskMenu.file"),
            (first.is_file_exist, "open-folder", "taskMenu.folder"),
            (
                first.is_thumbnail_file_exist,
                "open-thumbnail-file",
                "taskMenu.thumbnailFile",
            ),
        ],
        ctx,
    );
    // Hidden when nothing applies
    if !open.is_empty() {
        nodes.push(submenu("open", "taskMenu.open", open));
    }
    // 3. Copy submenu: only when at least one entry applies
    let mut copy = applicable(
        &[
            (any(|s| s.is_url_exist), "copy-url", "taskMenu.url"),
            (
                any(|s| s.is_shortened_url_exist),
                "copy-shortened-url",
                "taskMenu.shortenedUrl",
            ),
            (
                any(|s| s.is_thumbnail_url_exist),
                "copy-thumbnail-url",
                "taskMenu.thumbnailUrl",
            ),
            (
                any(|s| s.is_deletion_url_exist),
                "copy-deletion-url",
                "taskMenu.deletionUrl",
            ),
            (first.is_file_exist, "copy-file", "taskMenu.file"),
            (first.is_image_file, "copy-image", "taskMenu.image"),
            (
                first.is_image_file,
                "copy-image-dimensions",
                "taskMenu.imageDimensions",
            ),
            (first.is_text_file, "copy-text", "taskMenu.text"),
            (
                first.is_thumbnail_file_exist,
                "copy-thumbnail-file",
                "taskMenu.thumbnailFile",
            ),
            (
                first.is_thumbnail_file_exist,
                "copy-thumbnail-image",
                "taskMenu.thumbnailImage",
            ),
            (any(|s| s.is_url_exist), "copy-html-link", "taskMenu.htmlLink"),
            (any(|s| s.is_image_url), "copy-html-image", "taskMenu.htmlImage"),
            (
                any(|s| s.is_image_url && s.is_thumbnail_url_exist),
                "copy-html-linked-image",
                "taskMenu.htmlLinkedImage",
            ),
            (any(|s| s.is_url_exist), "copy-forum-link", "taskMenu.forumLink"),
            (any(|s| s.is_image_url), "copy-forum-image", "taskMenu.forumImage"),
            (
                any(|s| s.is_image_url && s.is_thumbnail_url_exist),
                "copy-forum-linked-image",
                "taskMenu.forumLinkedImage",
            ),
            (
                any(|s| s.is_url_exist),
                "copy-markdown-link",
                "taskMenu.markdownLink",
            ),
            (
                any(|s| s.is_image_url),
                "copy-markdown-image",
                "taskMenu.markdownImage",
            ),
            (
                any(|s| s.is_image_url && s.is_thumbnail_url_exist),
                "copy-markdown-linked-image",
                "taskMenu.markdownLinkedImage",
            ),
            (
                any(|s| s.is_file_path_valid),
                "copy-file-path",
                "taskMenu.filePath",
            ),
            (
                any(|s| s.is_file_path_valid),
                "copy-file-name",
                "taskMenu.fileName",
            ),
            (
                any(|s| s.is_file_path_valid),
                "copy-file-name-ext",
                "taskMenu.fileNameWithExtension",
            ),
            (
                any(|s| s.is_file_path_valid),
                "copy-folder",
                "taskMenu.folderPath",
            ),
        ],
        ctx,
    );
    // Custom clipboard formats are listed by index with their own names
    for (index, name) in ctx.custom_format_names.iter().enumerate() {
        copy.push(item(&format!("copy-custom-format:{index}"), name, ctx, true));
    }
    // Hidden when nothing applies
    if !copy.is_empty() {
        nodes.push(submenu("copy", "taskMenu.copy", copy));
    }
    nodes.push(separator("sep-1"));
    // 4. File and image actions of the first task
    nodes.extend(applicable(
        &[
            (first.is_file_exist, "upload", "taskMenu.upload"),
            (first.is_file_url, "download", "taskMenu.download"),
            (first.is_image_file, "edit-image", "taskMenu.editImage"),
            (any(|s| s.is_image_file), "resize-image", "taskMenu.resizeImage"),
            (first.is_video_file, "trim-video", "taskMenu.trimVideo"),
            (first.is_gif_file, "trim-gif", "taskMenu.trimGif"),
            (first.is_image_file, "beautify-image", "taskMenu.beautifyImage"),
            (first.is_image_file, "add-effects", "taskMenu.addEffects"),
            (first.is_image_file, "pin", "taskMenu.pin"),
        ],
        ctx,
    ));
    // Run action needs an existing file and at least one configured program
    if first.is_file_exist && !ctx.action_names.is_empty() {
        let items = ctx
            .action_names
            .iter()
            .enumerate()
            .map(|(index, name)| item(&format!("run-action:{index}"), name, ctx, true))
            .collect();
        nodes.push(submenu("run-action", "taskMenu.runAction", items));
    }
    // 5. Deletion
    nodes.push(separator("sep-2"));
    nodes.push(item("delete-item", "taskMenu.deleteItem", ctx, false));
    nodes.extend(applicable(
        &[
            (any(|s| s.is_file_exist), "delete-file", "taskMenu.deleteFile"),
            (
                first.is_deletion_url_exist,
                "delete-remote",
                "taskMenu.deleteRemote",
            ),
        ],
        ctx,
    ));
    // 6. Shorteners and sharing services apply to a task that has a URL
    if first.is_url_exist && !ctx.shorteners.is_empty() {
        let items = ctx
            .shorteners
            .iter()
            .map(|(id, label)| item(&format!("shorten-url:{id}"), label, ctx, true))
            .collect();
        nodes.push(submenu("shorten", "taskMenu.shortenUrl", items));
    }
    // Sharing services need a URL as well
    if first.is_url_exist && !ctx.sharing_services.is_empty() {
        let items = ctx
            .sharing_services
            .iter()
            .map(|(id, label)| item(&format!("share-url:{id}"), label, ctx, true))
            .collect();
        nodes.push(submenu("share", "taskMenu.shareUrl", items));
    }
    // 7. Image tools
    nodes.push(separator("sep-3"));
    nodes.extend(applicable(
        &[
            (first.is_image_file, "analyze-image", "taskMenu.analyzeImage"),
            (first.is_image_file, "lens-search", "taskMenu.lens"),
            (first.is_image_file, "bing-search", "taskMenu.bing"),
            (first.is_image_file, "show-qr", "taskMenu.qr"),
            (first.is_image_file, "ocr", "taskMenu.ocr"),
        ],
        ctx,
    ));
    // Combine needs at least two image files in the selection
    if selection.iter().filter(|s| s.is_image_file).count() > 1 {
        let items = vec![
            item("combine-horizontal", "taskMenu.horizontally", ctx, false),
            item("combine-vertical", "taskMenu.vertically", ctx, false),
        ];
        nodes.push(submenu("combine", "taskMenu.combine", items));
    }
    nodes.extend(applicable(
        &[(
            first.is_url_exist || first.has_errors,
            "show-response",
            "taskMenu.showResponse",
        )],
        ctx,
    ));
    nodes.push(separator("sep-4"));
    nodes.push(item("clear", "taskMenu.clear", ctx, false));
    nodes
}

/// Every item of a menu tree, depth first.
#[must_use]
pub fn flatten_menu(nodes: &[TaskMenuNode]) -> Vec<&TaskMenuNode> {
    let mut out = Vec::new();
    // Items are leaves, submenus recurse, separators carry nothing
    for node in nodes {
        // One arm per node kind
        match node {
            TaskMenuNode::Item { .. } => out.push(node),
            TaskMenuNode::Submenu { items, .. } => out.extend(flatten_menu(items)),
            TaskMenuNode::Separator { .. } => {}
        }
    }
    out
}

impl TaskMenuNode {
    /// The action id of an item, `None` for submenus and separators.
    #[must_use]
    pub fn item_id(&self) -> Option<&str> {
        // Only items carry an action id
        match self {
            Self::Item { id, .. } => Some(id),
            Self::Submenu { .. } | Self::Separator { .. } => None,
        }
    }

    /// The reason an item is disabled, `None` when it is enabled or not an item.
    #[must_use]
    pub fn disabled_reason(&self) -> Option<&str> {
        // Only items can be disabled
        match self {
            Self::Item { disabled_reason, .. } => disabled_reason.as_deref(),
            Self::Submenu { .. } | Self::Separator { .. } => None,
        }
    }
}
