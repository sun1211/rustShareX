//! Pure workflow rules over the original `HotkeySettings` objects (PascalCase JSON kept as the config tree).
//!
//! Original: `HotkeySettings`, `TaskSettings.GetSafeTaskSettings`, the workflows menu of `MainForm`.
//! Ported from: `$TS packages/core/src/services/workflow-service.ts` (edit helpers, `menuWorkflows`,
//! `effectiveSettings`).

use serde::Serialize;
use sx_config::workflows::{Binding, binding_of, hotkey_info_for, is_edited_workflow};
use sx_config::{enum_def, task::resolve_effective_task_settings};
use sx_sharex_json::Value;

/// The member `key` of an object value.
fn member<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

/// The task settings of a workflow when it has its own section (a missing or null section means none).
pub fn task_of(workflow: &Value) -> Option<&Value> {
    member(workflow, "TaskSettings").filter(|task| !task.is_null())
}

/// The job name of a workflow; empty when it has no task settings.
pub fn job_of(workflow: &Value) -> &str {
    task_of(workflow)
        .and_then(|task| member(task, "Job"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// The description of a workflow; empty when it has none.
pub fn description_of(workflow: &Value) -> &str {
    task_of(workflow)
        .and_then(|task| member(task, "Description"))
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// Whether `name` is a member of the original `HotkeyType`.
pub fn is_known_job(name: &str) -> bool {
    enum_def("HotkeyType").is_some_and(|def| def.members.contains(&name))
}

/// A copy of the workflow with `change` applied to its task settings; a workflow without them is unchanged.
pub fn with_task(workflow: &Value, change: impl FnOnce(&mut Value)) -> Value {
    let mut copy = workflow.clone();
    // Only a workflow that has its own task section can change it
    if let Some(task) = copy
        .as_object_mut()
        .and_then(|object| object.get_mut("TaskSettings"))
        .filter(|task| !task.is_null())
    {
        change(task);
    }
    copy
}

/// A copy of the workflow with another job.
pub fn set_job(workflow: &Value, job: &str) -> Value {
    with_task(workflow, |task| {
        // The job lives in the task object
        if let Some(object) = task.as_object_mut() {
            object.insert("Job", Value::from(job));
        }
    })
}

/// A copy of the workflow with another binding.
pub fn set_binding(workflow: &Value, binding: &Binding) -> Value {
    let mut copy = workflow.clone();
    // Only an object has a HotkeyInfo member
    if let Some(object) = copy.as_object_mut() {
        object.insert("HotkeyInfo", hotkey_info_for(binding));
    }
    copy
}

/// A copy of the workflow with its task settings replaced.
pub fn set_task(workflow: &Value, task: Value) -> Value {
    let mut copy = workflow.clone();
    // Only an object has a TaskSettings member
    if let Some(object) = copy.as_object_mut() {
        object.insert("TaskSettings", task);
    }
    copy
}

/// The binding of a workflow (unset when it has none).
pub fn binding_in(workflow: &Value) -> Binding {
    binding_of(member(workflow, "HotkeyInfo").unwrap_or(&Value::Null))
}

/// The settings a workflow runs with: its own section filled from the defaults (the defaults themselves when it
/// has no section).
pub fn effective(workflow: &Value, defaults: &Value) -> Value {
    resolve_effective_task_settings(task_of(workflow).unwrap_or(defaults), defaults)
}

/// One row of the workflows menu.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuEntry {
    /// Position in the list.
    pub index: usize,
    /// Job name.
    pub job: String,
    /// Description (user content).
    pub description: String,
}

/// The workflows for the main window and tray menu: real jobs only, and with `only_edited` just the ones that
/// override something (flow 03 §6).
pub fn menu(list: &[Value], only_edited: bool) -> Vec<MenuEntry> {
    list.iter()
        .enumerate()
        // A workflow without its own section, or with job None, is not listed
        .filter(|(_, workflow)| task_of(workflow).is_some() && job_of(workflow) != "None")
        // "Only show edited" hides the ones still at their defaults
        .filter(|(_, workflow)| !only_edited || is_edited_workflow(workflow))
        .map(|(index, workflow)| MenuEntry {
            index,
            job: job_of(workflow).to_owned(),
            description: description_of(workflow).to_owned(),
        })
        .collect()
}

/// The rows the hotkeys feature registers: index, job, description and the binding of every workflow.
pub fn hotkey_entries(list: &[Value]) -> Vec<serde_json::Value> {
    list.iter()
        .enumerate()
        .map(|(index, workflow)| {
            let binding = binding_in(workflow);
            serde_json::json!({
                "index": index,
                "job": job_of(workflow),
                "description": description_of(workflow),
                "key": binding.key,
                "ctrl": binding.ctrl,
                "shift": binding.shift,
                "alt": binding.alt,
                "meta": binding.meta,
            })
        })
        .collect()
}

/// The watch folders of one task settings object as the watch-folders feature takes them.
fn watch_owner(owner: serde_json::Value, own: &Value, effective: &Value) -> serde_json::Value {
    // Each entry of the list becomes one folder; missing members read as empty or false
    let folders: Vec<serde_json::Value> = member(own, "WatchFolderList")
        .and_then(Value::as_array)
        .unwrap_or(&[])
        .iter()
        .map(|folder| {
            let text = |key: &str| {
                member(folder, key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            let flag = |key: &str| member(folder, key).and_then(Value::as_bool).unwrap_or(false);
            serde_json::json!({
                "path": text("FolderPath"),
                "filter": text("Filter"),
                "includeSubdirectories": flag("IncludeSubdirectories"),
                "moveFilesToScreenshotsFolder": flag("MoveFilesToScreenshotsFolder"),
            })
        })
        .collect();
    serde_json::json!({
        "owner": owner,
        "enabled": member(own, "WatchFolderEnabled").and_then(Value::as_bool).unwrap_or(false),
        "folders": folders,
        "settings": serde_json::to_value(effective).unwrap_or(serde_json::Value::Null),
    })
}

/// The owners of watch folders: the default task settings first, then every workflow that has its own section.
/// Each carries the effective settings its uploads run with (flow 13 §1).
pub fn watch_owners(list: &[Value], defaults: &Value) -> Vec<serde_json::Value> {
    let mut owners = vec![watch_owner(
        serde_json::json!({ "kind": "default" }),
        defaults,
        defaults,
    )];
    // A workflow without its own section has no folders of its own
    for (index, workflow) in list.iter().enumerate() {
        // Only a workflow with a section can own folders
        if let Some(task) = task_of(workflow) {
            owners.push(watch_owner(
                serde_json::json!({ "kind": "workflow", "index": index }),
                task,
                &effective(workflow, defaults),
            ));
        }
    }
    owners
}
