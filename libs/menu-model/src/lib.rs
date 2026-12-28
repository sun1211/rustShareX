//! Menu trees of the main window and the tray, the actions toolbar and the quick task editor, as data the UI draws.
//!
//! Labels are i18n keys; actions are plain data the host dispatches. Pure functions only: no OS, no drawing.
//! Ported from: `$TS packages/core/src/features/app-menu/`, `features/tools/actions-toolbar.ts`.
//! Original: `MainMenuBuilder`, `TrayIconService`, `ActionsToolbarWindow`, `QuickTaskMenuEditorWindow`.

#![forbid(unsafe_code)]

mod builders;
mod capabilities;
mod destinations;
mod model;
mod settings;
mod toolbar;
mod tools;
mod tray;
mod tray_icon;
mod window;

pub use builders::{
    CAPTURE_JOBS, SCREENSHOT_DELAYS, UPLOAD_JOBS, WINDOW_TITLE_MAX, build_after_capture_menu,
    build_after_upload_menu, build_capture_menu, build_destinations_menu, build_main_menu, build_recent_menu,
    build_tools_menu, build_tray_menu, build_upload_menu, build_workflows_menu, flatten_items, job_item,
    truncate_title,
};
pub use capabilities::{Capabilities, Platform, missing_feature};
pub use destinations::{
    CatalogEntry, DestinationDefaults, DestinationKind, build_destination_lists, with_destination,
};
pub use model::{
    CaptureWindow, DebugCommand, DestinationItem, DestinationList, DisabledReason, ExternalLink, LabelArgs,
    MenuAction, MenuContext, MenuItem, MenuNode, Monitor, SettingsWindow, Submenu, WorkflowEntry,
};
pub use settings::{
    MENU_SETTING_KEYS, SettingWrite, apply_settings, destination_in_use, pick_menu_settings, setting_writes,
};
pub use toolbar::{
    QUICK_TASK_CAPTURE_CHOICES, QuickTask, ToolbarChoice, add_toolbar_job, build_quick_task,
    is_toolbar_separator, job_title, move_quick_task, move_toolbar_job, quick_task_label,
    quick_task_row_title, quick_task_summary, remove_quick_task, remove_toolbar_job, replace_quick_task,
    toolbar_add_choices, toolbar_job_choices, toolbar_row_label,
};
pub use tools::{
    ExtraTool, TOOL_CATEGORIES, ToolCategory, ToolId, hidden_tool_id, is_tool_hidden, tool_of_item_id,
    with_tool_visibility,
};
pub use tray::{LeftClick, ProgressTracker, TRAY_PROGRESS_COLOR, TrayClicks, TraySettings, average_progress};
pub use tray_icon::{TrayIconOptions, render_logo, render_tray_icon};
pub use window::{
    Bounds, CloseAction, ClosePlan, CloseSettings, MainBounds, RememberedBounds, SavedBounds,
    bounds_to_remember, main_window_title, plan_main_window_close, restored_main_bounds,
};
