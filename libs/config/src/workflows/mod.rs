//! Workflows (HotkeysConfig entries) and quick-task presets (R2-03).

pub mod hotkey;
pub mod list;
pub mod quick_tasks;

pub use hotkey::{
    Binding, binding_of, create_default_hotkeys_config, create_hotkeys_config, create_workflow,
    default_workflows, format_input_key, hotkey_info_for, workflows_of,
};
pub use list::{
    add_workflow, cleanup_workflows, duplicate_workflow, find_workflow_by_description, is_edited_workflow,
    move_workflow, remove_workflow,
};
pub use quick_tasks::{
    QuickTaskTasks, default_quick_task_presets, is_quick_task_separator, is_quick_task_valid,
    quick_task_label, quick_task_tasks,
};
