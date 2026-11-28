//! The main toolbar, the File menu and the bottom bar as plain data. Ported from
//! `$TS packages/ui-dom/src/editor/toolbar/{main-toolbar,bottom-bar,tool-icons}.tsx`.

use crate::keys::platform_shortcut;
use sx_editor_core::{
    BACKGROUND_ITEM_ID, EditorCore, EditorTool, FILE_ITEM_ID, IMAGE_EFFECTS_ITEM_ID, ToolbarItem,
};
use sx_kernel::i18n::I18n;

/// What a main toolbar button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarAction {
    /// Opens the File menu.
    File,
    /// Selects a tool.
    Tool(EditorTool),
    /// Toggles the Background panel.
    Background,
    /// Toggles the Image effects panel.
    ImageEffects,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Deletes the selected annotation.
    Delete,
    /// Deletes every annotation.
    DeleteAll,
}

/// One button of the main toolbar.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolbarButton {
    /// Test id (`tb-Rectangle`, `tb-undo`).
    pub id: String,
    /// What it does.
    pub action: ToolbarAction,
    /// Name of the Lucide icon.
    pub icon: &'static str,
    /// Tooltip with the hotkey.
    pub tooltip: String,
    /// Shown pressed: the active tool or an open panel.
    pub pressed: bool,
    /// Can be pressed.
    pub enabled: bool,
}

/// One entry of the toolbar row.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolbarEntry {
    /// A button.
    Button(ToolbarButton),
    /// A divider between groups.
    Separator,
}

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

/// Redo as each OS writes it: Ctrl+Y on Windows/Linux, ⇧⌘Z on macOS (both keys work everywhere).
fn redo_hint(mac: bool) -> String {
    // macOS names the shifted Z; the others Ctrl+Y
    if mac {
        platform_shortcut("Ctrl+Shift+Z", true)
    } else {
        "Ctrl+Y".to_owned()
    }
}

/// A tooltip with its shortcut: "Undo (Ctrl+Z)".
fn with_keys(i18n: &I18n, key: &str, default: &str, keys: &str) -> String {
    format!("{} ({keys})", i18n.tr_or(key, default))
}

/// Name and hotkey of an item: "Rectangle (R)".
fn item_label(item: &ToolbarItem, i18n: &I18n) -> String {
    let name = i18n.tr_or(&format!("editor-tool-{}", item.id), &item.id);
    // Items without a hotkey show just their name
    if item.hotkey.is_empty() {
        name
    } else {
        format!("{name} ({})", item.hotkey)
    }
}

/// The toolbar row: visible items in order with group dividers, then the Undo / Redo / Delete group.
#[must_use]
pub fn toolbar_entries(
    core: &EditorCore,
    background_open: bool,
    effects_open: bool,
    mac: bool,
    i18n: &I18n,
) -> Vec<ToolbarEntry> {
    let mut out = Vec::new();
    // Hidden items are not drawn; an item that begins a group follows a divider (except File, which opens the row)
    for item in core.toolbar_items().iter().filter(|i| i.is_visible) {
        // The divider before a group
        if item.begin_group && item.id != FILE_ITEM_ID {
            out.push(ToolbarEntry::Separator);
        }
        // File, the two panels, then tools
        let (action, pressed) = match (item.id.as_str(), item.tool) {
            (FILE_ITEM_ID, _) => (ToolbarAction::File, false),
            (BACKGROUND_ITEM_ID, _) => (ToolbarAction::Background, background_open),
            (IMAGE_EFFECTS_ITEM_ID, _) => (ToolbarAction::ImageEffects, effects_open),
            (_, Some(tool)) => (ToolbarAction::Tool(tool), core.active_tool() == tool),
            // An item that is neither a tool nor a panel has no button
            (_, None) => continue,
        };
        out.push(ToolbarEntry::Button(ToolbarButton {
            id: format!("tb-{}", item.id),
            action,
            icon: item_icon(&item.id, item.tool),
            tooltip: item_label(item, i18n),
            pressed,
            enabled: true,
        }));
    }
    out.push(ToolbarEntry::Separator);
    let history = |id: &str, action, icon, tooltip: String, enabled| {
        ToolbarEntry::Button(ToolbarButton {
            id: id.to_owned(),
            action,
            icon,
            tooltip,
            pressed: false,
            enabled,
        })
    };
    out.push(history(
        "tb-undo",
        ToolbarAction::Undo,
        "undo-2",
        with_keys(i18n, "editor-undo", "Undo", &platform_shortcut("Ctrl+Z", mac)),
        core.can_undo(),
    ));
    out.push(history(
        "tb-redo",
        ToolbarAction::Redo,
        "redo-2",
        with_keys(i18n, "editor-redo", "Redo", &redo_hint(mac)),
        core.can_redo(),
    ));
    out.push(history(
        "tb-delete",
        ToolbarAction::Delete,
        "trash-2",
        with_keys(i18n, "editor-delete", "Delete", &platform_shortcut("Delete", mac)),
        core.selected_annotation().is_some(),
    ));
    out.push(history(
        "tb-delete-all",
        ToolbarAction::DeleteAll,
        "brush-cleaning",
        with_keys(
            i18n,
            "editor-delete-all",
            "Delete all",
            &platform_shortcut("Shift+Delete", mac),
        ),
        !core.annotations().is_empty(),
    ));
    out
}

/// What a File menu entry does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileCommand {
    /// New image dialog.
    New,
    /// Open a file.
    Open,
    /// Open a recent file.
    OpenRecent(String),
    /// Save.
    Save,
    /// Save as.
    SaveAs,
    /// Close the editor.
    Exit,
}

/// One entry of the File menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileEntry {
    /// A command; `literal` text is shown as is (a recent path) instead of looked up.
    Item {
        /// Entry id (`file-save`).
        id: String,
        /// Translation key, or the literal text.
        label: String,
        /// The label is shown as is.
        literal: bool,
    },
    /// A submenu (recent files).
    Submenu {
        /// Entry id.
        id: &'static str,
        /// Translation key.
        label: &'static str,
        /// The entries inside.
        items: Vec<FileEntry>,
    },
    /// A divider.
    Separator {
        /// Entry id.
        id: &'static str,
    },
}

impl FileEntry {
    /// The entry's id.
    #[must_use]
    pub fn id(&self) -> &str {
        match self {
            Self::Item { id, .. } => id,
            Self::Submenu { id, .. } | Self::Separator { id } => id,
        }
    }
}

/// A plain command entry.
fn item(id: &str, label: &str) -> FileEntry {
    FileEntry::Item {
        id: id.to_owned(),
        label: label.to_owned(),
        literal: false,
    }
}

/// The File menu: New, Open, Open recent ▸ (only with recent files), Save, Save as, Exit.
#[must_use]
pub fn file_menu_entries(recent: &[String]) -> Vec<FileEntry> {
    let mut out = vec![
        item("file-new", "editor-file-new"),
        item("file-open", "editor-file-open"),
    ];
    // The submenu exists only when something was opened before
    if !recent.is_empty() {
        out.push(FileEntry::Submenu {
            id: "file-recent",
            label: "editor-file-recent",
            items: recent
                .iter()
                .enumerate()
                .map(|(i, path)| FileEntry::Item {
                    id: format!("file-recent:{i}"),
                    label: path.clone(),
                    literal: true,
                })
                .collect(),
        });
    }
    out.push(FileEntry::Separator { id: "file-sep-1" });
    out.push(item("file-save", "editor-file-save"));
    out.push(item("file-save-as", "editor-file-save-as"));
    out.push(FileEntry::Separator { id: "file-sep-2" });
    out.push(item("file-exit", "editor-file-exit"));
    out
}

/// The command of an entry id; recent files carry their index in the id.
#[must_use]
pub fn file_command(id: &str, recent: &[String]) -> Option<FileCommand> {
    // `file-recent:N` opens the N-th recent path (an index past the list is ignored)
    if let Some(index) = id.strip_prefix("file-recent:") {
        return index
            .parse::<usize>()
            .ok()
            .and_then(|i| recent.get(i))
            .map(|path| FileCommand::OpenRecent(path.clone()));
    }
    // Fixed ids map to their commands
    match id {
        "file-new" => Some(FileCommand::New),
        "file-open" => Some(FileCommand::Open),
        "file-save" => Some(FileCommand::Save),
        "file-save-as" => Some(FileCommand::SaveAs),
        "file-exit" => Some(FileCommand::Exit),
        _ => None,
    }
}

/// The zoom percents of the dropdown.
pub const ZOOM_CHOICES: [u32; 9] = [25, 50, 75, 100, 125, 150, 200, 300, 400];
/// The dropdown value of Zoom to Fit.
pub const FIT_CHOICE: &str = "fit";

/// One zoom choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoomOption {
    /// `75` or `fit`.
    pub value: String,
    /// `75%` or the fit label.
    pub label: String,
}

/// The dropdown value for the current zoom (the exact percent).
#[must_use]
pub fn zoom_choice_value(zoom: f64) -> String {
    format!("{}", (zoom * 100.0).round() as i64)
}

/// Zoom options: the percent list, with the current value added when it is between entries (after a wheel zoom).
#[must_use]
pub fn zoom_options(zoom: f64, fit_label: &str) -> Vec<ZoomOption> {
    let current = (zoom * 100.0).round() as i64;
    let mut percents: Vec<i64> = ZOOM_CHOICES.iter().map(|p| i64::from(*p)).collect();
    // A zoom between the entries joins the list in order
    if !percents.contains(&current) {
        percents.push(current);
        percents.sort_unstable();
    }
    let mut out: Vec<ZoomOption> = percents
        .into_iter()
        .map(|p| ZoomOption {
            value: p.to_string(),
            label: format!("{p}%"),
        })
        .collect();
    out.push(ZoomOption {
        value: FIT_CHOICE.to_owned(),
        label: fit_label.to_owned(),
    });
    out
}

/// What a bottom bar button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BarKind {
    Copy,
    Save,
    SaveAs,
    Pin,
    Print,
    Upload,
    Cancel,
    Continue,
}

/// One bottom bar button.
#[derive(Debug, Clone, PartialEq)]
pub struct BarButton {
    /// What it does.
    pub kind: BarKind,
    /// Test id (`bb-save`).
    pub id: &'static str,
    /// Name of the Lucide icon.
    pub icon: &'static str,
    /// Visible text (task mode buttons only; the action group is icon only).
    pub text: Option<String>,
    /// Tooltip.
    pub tooltip: String,
    /// Can be pressed.
    pub enabled: bool,
}

/// The bottom bar.
#[derive(Debug, Clone, PartialEq)]
pub struct BottomBarView {
    /// The zoom dropdown's current value.
    pub zoom_value: String,
    /// The dropdown's entries.
    pub options: Vec<ZoomOption>,
    /// Text of the zoom button (`100%`).
    pub zoom_text: String,
    /// Tooltip of the zoom dropdown.
    pub zoom_tooltip: String,
    /// The buttons: the action group, or Cancel and Continue in task mode.
    pub buttons: Vec<BarButton>,
}

/// The bottom bar for the current zoom and mode; Print and Upload are enabled only when the host supplies them.
#[must_use]
pub fn bottom_bar(
    zoom: f64,
    task_mode: bool,
    runs_after_capture: bool,
    mac: bool,
    can_print: bool,
    can_upload: bool,
    i18n: &I18n,
) -> BottomBarView {
    let action = |kind, id, icon, key: &str, default: &str, hint: &str, enabled| BarButton {
        kind,
        id,
        icon,
        text: None,
        tooltip: format!("{} ({})", i18n.tr_or(key, default), platform_shortcut(hint, mac)),
        enabled,
    };
    // Task mode swaps the action group for Cancel and Continue
    let buttons = if task_mode {
        vec![
            BarButton {
                kind: BarKind::Cancel,
                id: "bb-cancel",
                icon: "x",
                text: Some(i18n.tr_or("editor-cancel", "Cancel")),
                tooltip: i18n.tr_or("editor-cancel-title", "Cancel (Esc)"),
                enabled: true,
            },
            BarButton {
                kind: BarKind::Continue,
                id: "bb-continue",
                icon: "play",
                text: Some(i18n.tr_or("editor-continue", "Continue")),
                tooltip: if runs_after_capture {
                    i18n.tr_or("editor-run-after-capture", "Run after capture tasks (Enter)")
                } else {
                    i18n.tr_or("editor-continue-title", "Continue (Enter)")
                },
                enabled: true,
            },
        ]
    } else {
        vec![
            action(
                BarKind::Copy,
                "bb-copy",
                "clipboard",
                "editor-copy-image",
                "Copy image to clipboard",
                "Ctrl+Shift+C",
                true,
            ),
            action(
                BarKind::Save,
                "bb-save",
                "save",
                "editor-save-image",
                "Save image",
                "Ctrl+S",
                true,
            ),
            action(
                BarKind::SaveAs,
                "bb-save-as",
                "save-all",
                "editor-save-image-as",
                "Save image as…",
                "Ctrl+Shift+S",
                true,
            ),
            action(
                BarKind::Pin,
                "bb-pin",
                "pin",
                "editor-pin-image",
                "Pin image to screen",
                "Ctrl+P",
                true,
            ),
            action(
                BarKind::Print,
                "bb-print",
                "printer",
                "editor-print-image",
                "Print image…",
                "Ctrl+Shift+P",
                can_print,
            ),
            action(
                BarKind::Upload,
                "bb-upload",
                "cloud-upload",
                "editor-upload-image",
                "Upload image",
                "Ctrl+U",
                can_upload,
            ),
        ]
    };
    let value = zoom_choice_value(zoom);
    BottomBarView {
        zoom_text: format!("{value}%"),
        zoom_tooltip: format!(
            "{} ({} + Wheel)",
            i18n.tr_or("editor-zoom", "Zoom"),
            platform_shortcut("Ctrl", mac)
        ),
        options: zoom_options(zoom, &i18n.tr_or("editor-zoom-to-fit", "Zoom to Fit")),
        zoom_value: value,
        buttons,
    }
}
