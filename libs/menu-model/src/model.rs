//! The menu node types, the actions they dispatch and the context a menu is built from.
//!
//! Ported from: `$TS features/app-menu/model.ts` (types).

use crate::capabilities::{Capabilities, Platform};
use crate::tools::{ExtraTool, ToolId};
use sx_contracts::capabilities::PlatformFeature;
use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};
use sx_contracts::jobs::JobKind;

/// A settings window a menu entry opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsWindow {
    /// Application settings.
    ApplicationSettings,
    /// Task settings.
    TaskSettings,
    /// Hotkey settings.
    HotkeySettings,
    /// Destination settings.
    DestinationSettings,
    /// Custom uploader settings.
    CustomUploaderSettings,
}

impl SettingsWindow {
    /// The kebab-case name used in item ids and i18n keys.
    pub const fn name(self) -> &'static str {
        // One name per window
        match self {
            SettingsWindow::ApplicationSettings => "application-settings",
            SettingsWindow::TaskSettings => "task-settings",
            SettingsWindow::HotkeySettings => "hotkey-settings",
            SettingsWindow::DestinationSettings => "destination-settings",
            SettingsWindow::CustomUploaderSettings => "custom-uploader-settings",
        }
    }
}

/// The links of the main window navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExternalLink {
    /// Donate page.
    Donate,
    /// Twitter.
    Twitter,
    /// Discord.
    Discord,
    /// Website.
    Website,
    /// GitHub.
    Github,
    /// Changelog.
    Changelog,
    /// Privacy policy.
    Privacy,
    /// X.
    X,
    /// Reddit.
    Reddit,
    /// Jaex.
    Jaex,
    /// McoreD.
    Mcored,
    /// The documentation (the Help menu of the macOS menu bar).
    Docs,
    /// The issue tracker (the Help menu of the macOS menu bar).
    Issues,
}

/// The entries of the Debug submenu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugCommand {
    /// Show the debug log.
    ShowLog,
    /// Test image upload.
    TestImageUpload,
    /// Test text upload.
    TestTextUpload,
    /// Test file upload.
    TestFileUpload,
    /// Test URL shortener.
    TestUrlShortener,
    /// Test URL sharing.
    TestUrlSharing,
}

impl DebugCommand {
    /// Every command in menu order.
    pub const ALL: [DebugCommand; 6] = [
        DebugCommand::ShowLog,
        DebugCommand::TestImageUpload,
        DebugCommand::TestTextUpload,
        DebugCommand::TestFileUpload,
        DebugCommand::TestUrlShortener,
        DebugCommand::TestUrlSharing,
    ];

    /// The kebab-case name used in item ids and i18n keys.
    pub const fn name(self) -> &'static str {
        // One name per command
        match self {
            DebugCommand::ShowLog => "show-log",
            DebugCommand::TestImageUpload => "test-image-upload",
            DebugCommand::TestTextUpload => "test-text-upload",
            DebugCommand::TestFileUpload => "test-file-upload",
            DebugCommand::TestUrlShortener => "test-url-shortener",
            DebugCommand::TestUrlSharing => "test-url-sharing",
        }
    }
}

/// What a menu item does when chosen; plain data the host dispatches.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    /// Run a job; `main_window` marks the Upload menu variant (clipboard upload).
    Job {
        /// The job.
        job: JobKind,
        /// Started from the Upload menu.
        main_window: bool,
    },
    /// Run a workflow of the hotkey list.
    Workflow {
        /// Index in the hotkey list.
        index: usize,
    },
    /// Toggle one after-capture task.
    ToggleAfterCapture {
        /// The single task flag.
        task: AfterCaptureTasks,
    },
    /// Toggle one after-upload task.
    ToggleAfterUpload {
        /// The single task flag.
        task: AfterUploadTasks,
    },
    /// Choose a destination.
    Destination {
        /// Destination kind (`image`, `text`, ...).
        category: String,
        /// Destination name.
        id: String,
    },
    /// Open a settings window.
    OpenWindow {
        /// Which window.
        window: SettingsWindow,
        /// Task settings of this workflow instead of the defaults.
        workflow: Option<usize>,
    },
    /// Enable or disable the global hotkeys.
    ToggleHotkeys,
    /// Copy or open a recent item.
    Recent {
        /// Index in tray order.
        index: usize,
        /// Open instead of copy.
        open: bool,
    },
    /// Restart the app.
    Restart {
        /// With administrator rights.
        as_admin: bool,
    },
    /// Show or hide the actions toolbar.
    ToggleActionsToolbar,
    /// Show the main window.
    ShowMainWindow,
    /// Toggle the cursor in captures.
    ToggleShowCursor,
    /// Set the screenshot delay.
    SetScreenshotDelay {
        /// Seconds.
        seconds: f64,
    },
    /// Open an external link.
    OpenLink {
        /// The link.
        link: ExternalLink,
    },
    /// Show the About window.
    ShowAbout,
    /// Check for updates now and say so when the app is up to date (the macOS application menu).
    CheckForUpdates,
    /// A debug command.
    Debug {
        /// The command.
        command: DebugCommand,
    },
    /// Capture one window.
    CaptureWindow {
        /// The window id from the host.
        window_id: String,
    },
    /// Capture one monitor.
    CaptureMonitor {
        /// Display index.
        index: usize,
    },
    /// Open a window-only tool.
    OpenTool {
        /// The tool.
        tool: ExtraTool,
    },
    /// Select a default image effect preset (`-1` for the placeholder).
    SetImageEffectPreset {
        /// Preset index.
        index: i64,
    },
    /// Tools flyout edit mode: show or hide one tool.
    SetToolVisible {
        /// The tool.
        tool: ToolId,
        /// Show it.
        visible: bool,
    },
    /// Exit the app.
    Exit,
}

/// Why an item is disabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisabledReason {
    /// The `DisableUpload` policy or setting; wins over a platform gap because it is the user's choice.
    UploadDisabled,
    /// The platform lacks this feature.
    Missing(PlatformFeature),
}

/// Placeholder values of an i18n label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LabelArgs {
    /// `{{seconds}}` of the Screenshot delay entries.
    Seconds(f64),
}

/// An actionable entry.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    /// Stable id (`job:PrintScreen`, `capture:delay:2`, ...).
    pub id: String,
    /// i18n key, or literal text when `literal` is set (window titles, recent file names).
    pub label: String,
    /// The label is shown as it is.
    pub literal: bool,
    /// Placeholder values of the label.
    pub args: Option<LabelArgs>,
    /// What choosing it does.
    pub action: MenuAction,
    /// Checkbox or radio state; `None` for plain entries.
    pub checked: Option<bool>,
    /// Drawn as a radio entry.
    pub radio: bool,
    /// Cannot be chosen.
    pub disabled: bool,
    /// Why it is disabled.
    pub disabled_reason: Option<DisabledReason>,
    /// A tool listed in `HiddenTools`, kept only so the flyout edit mode can offer it.
    pub hidden: bool,
}

impl MenuItem {
    /// A plain enabled entry.
    pub fn new(id: impl Into<String>, label: impl Into<String>, action: MenuAction) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            literal: false,
            args: None,
            action,
            checked: None,
            radio: false,
            disabled: false,
            disabled_reason: None,
            hidden: false,
        }
    }
}

/// A submenu.
#[derive(Clone, Debug, PartialEq)]
pub struct Submenu {
    /// Stable id.
    pub id: String,
    /// i18n key, or literal text.
    pub label: String,
    /// The label is shown as it is.
    pub literal: bool,
    /// Placeholder values of the label.
    pub args: Option<LabelArgs>,
    /// Children.
    pub items: Vec<MenuNode>,
    /// Cannot be opened.
    pub disabled: bool,
    /// Opens automatically (the Capture menu with `AutoExpandCaptureMenu`).
    pub expanded: bool,
}

impl Submenu {
    /// An enabled, collapsed submenu with i18n label.
    pub fn new(id: impl Into<String>, label: impl Into<String>, items: Vec<MenuNode>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            literal: false,
            args: None,
            items,
            disabled: false,
            expanded: false,
        }
    }
}

/// One node of a menu tree.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuNode {
    /// An actionable entry.
    Item(MenuItem),
    /// A submenu.
    Submenu(Submenu),
    /// A divider.
    Separator {
        /// Stable id.
        id: String,
    },
}

impl MenuNode {
    /// The node id.
    pub fn id(&self) -> &str {
        // Every kind carries an id
        match self {
            MenuNode::Item(item) => &item.id,
            MenuNode::Submenu(submenu) => &submenu.id,
            MenuNode::Separator { id } => id,
        }
    }

    /// The item, when this node is one.
    pub fn as_item(&self) -> Option<&MenuItem> {
        // Only the item kind matches
        match self {
            MenuNode::Item(item) => Some(item),
            MenuNode::Submenu(_) | MenuNode::Separator { .. } => None,
        }
    }

    /// The submenu, when this node is one.
    pub fn as_submenu(&self) -> Option<&Submenu> {
        // Only the submenu kind matches
        match self {
            MenuNode::Submenu(submenu) => Some(submenu),
            MenuNode::Item(_) | MenuNode::Separator { .. } => None,
        }
    }
}

/// One radio entry of a destination list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationItem {
    /// Destination name (the value stored in the task settings).
    pub id: String,
    /// Display label.
    pub label: String,
    /// Chosen in the default task settings.
    pub selected: bool,
}

/// One radio list under Destinations (per uploader kind).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationList {
    /// Uploader kind (`image`, `text`, `file`, `shortener`, `sharing`).
    pub category: String,
    /// i18n key of the submenu.
    pub label: String,
    /// The destinations.
    pub items: Vec<DestinationItem>,
}

/// A workflow with a job, already filtered by `WorkflowsOnlyShowEdited`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowEntry {
    /// Index in the hotkey list.
    pub index: usize,
    /// The description shown.
    pub label: String,
    /// Does not use the default task settings (adds `*`).
    pub edited: bool,
    /// Hotkey text shown after the name.
    pub hotkey: Option<String>,
}

/// A visible window for Capture ▸ Window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureWindow {
    /// Host window id.
    pub id: String,
    /// Window title.
    pub title: String,
}

/// A display for Capture ▸ Monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitor {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// Everything a menu is built from.
#[derive(Clone, Debug)]
pub struct MenuContext {
    /// The desktop.
    pub platform: Platform,
    /// What the platform supports.
    pub capabilities: Capabilities,
    /// `DisableUpload` policy or setting.
    pub upload_disabled: bool,
    /// The stored `HiddenTools` names.
    pub hidden_tools: Vec<String>,
    /// Workflows with a job.
    pub workflows: Vec<WorkflowEntry>,
    /// Checked after-capture tasks.
    pub after_capture: AfterCaptureTasks,
    /// Checked after-upload tasks.
    pub after_upload: AfterUploadTasks,
    /// The destination radio lists.
    pub destinations: Vec<DestinationList>,
    /// The global hotkeys are disabled.
    pub hotkeys_disabled: bool,
    /// Recent item labels in tray order.
    pub recent: Vec<String>,
    /// Show the Recent items submenu.
    pub show_recent: bool,
    /// Auto-expand the Capture submenu.
    pub auto_expand_capture: bool,
    /// The process runs elevated (Windows).
    pub elevated: bool,
    /// Default task settings: capture the cursor.
    pub show_cursor: Option<bool>,
    /// Default task settings: screenshot delay in seconds.
    pub screenshot_delay: Option<f64>,
    /// Visible windows, front to back.
    pub capture_windows: Vec<CaptureWindow>,
    /// Displays in display order.
    pub monitors: Vec<Monitor>,
    /// Names of the default image effect presets.
    pub image_effect_presets: Vec<String>,
    /// The selected preset.
    pub selected_image_effect_preset: Option<usize>,
}

impl MenuContext {
    /// A context with everything off or empty.
    pub fn new(platform: Platform, capabilities: Capabilities) -> Self {
        Self {
            platform,
            capabilities,
            upload_disabled: false,
            hidden_tools: Vec::new(),
            workflows: Vec::new(),
            after_capture: AfterCaptureTasks::empty(),
            after_upload: AfterUploadTasks::empty(),
            destinations: Vec::new(),
            hotkeys_disabled: false,
            recent: Vec::new(),
            show_recent: false,
            auto_expand_capture: false,
            elevated: false,
            show_cursor: None,
            screenshot_delay: None,
            capture_windows: Vec::new(),
            monitors: Vec::new(),
            image_effect_presets: Vec::new(),
            selected_image_effect_preset: None,
        }
    }
}
