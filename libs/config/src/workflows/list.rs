//! Workflow list operations. Ported from: `$TS packages/core/src/features/workflows/workflows.ts`.
//!
//! Every operation returns a new list and never changes its input.
use crate::task::{cleanup_for_save, is_using_default_settings};
use sx_sharex_json::Value;

/// The member of a workflow object.
fn member<'a>(workflow: &'a Value, key: &str) -> Option<&'a Value> {
    workflow.as_object().and_then(|object| object.get(key))
}

/// The list with `workflow` appended.
pub fn add_workflow(list: &[Value], workflow: Value) -> Vec<Value> {
    let mut result = list.to_vec();
    result.push(workflow);
    result
}

/// The list with a copy of the workflow at `index` right after it; the copy's hotkey is cleared so it never collides.
pub fn duplicate_workflow(list: &[Value], index: usize) -> Vec<Value> {
    // An unknown index changes nothing
    let Some(source) = list.get(index) else {
        return list.to_vec();
    };
    // Value is a deep tree, so the clone shares nothing with the source
    // Copy of the source with the hotkey cleared
    let mut copy = source.clone();
    // Only an object has a HotkeyInfo member
    if let Some(object) = copy.as_object_mut() {
        // The copy has no key and no Win modifier
        let mut info = sx_sharex_json::Object::new();
        info.insert("Hotkey", Value::from("None"));
        info.insert("Win", Value::Bool(false));
        object.insert("HotkeyInfo", Value::Object(info));
    }
    let mut result = list.to_vec();
    result.insert(index + 1, copy);
    result
}

/// The list without the workflow at `index`.
pub fn remove_workflow(list: &[Value], index: usize) -> Vec<Value> {
    let mut result = list.to_vec();
    // An unknown index changes nothing
    if index < result.len() {
        result.remove(index);
    }
    result
}

/// The list with the workflow at `from` moved to `to`.
pub fn move_workflow(list: &[Value], from: usize, to: usize) -> Vec<Value> {
    let mut result = list.to_vec();
    // Same place or out of range: nothing moves
    if from == to || from >= result.len() || to >= result.len() {
        return result;
    }
    let item = result.remove(from);
    result.insert(to, item);
    result
}

/// The first workflow whose description equals `description` exactly (case-sensitive).
pub fn find_workflow_by_description<'a>(list: &'a [Value], description: &str) -> Option<&'a Value> {
    list.iter().find(|workflow| {
        member(workflow, "TaskSettings")
            .and_then(|task| member(task, "Description"))
            .and_then(Value::as_str)
            == Some(description)
    })
}

/// Whether the workflow overrides anything of the application defaults.
pub fn is_edited_workflow(workflow: &Value) -> bool {
    // No task settings means nothing is overridden
    match member(workflow, "TaskSettings") {
        Some(task) if !task.is_null() => !is_using_default_settings(task),
        _ => false,
    }
}

/// The list as it is saved: every workflow's task settings cleaned (original `CleanupHotkeysConfig`).
pub fn cleanup_workflows(list: &[Value]) -> Vec<Value> {
    list.iter()
        .map(|workflow| {
            let mut copy = workflow.clone();
            // Only a workflow with task settings has anything to clean
            let task = member(workflow, "TaskSettings").filter(|task| !task.is_null());
            // Both the task and an object to write it to are needed
            if let (Some(task), Some(object)) = (task, copy.as_object_mut()) {
                object.insert("TaskSettings", cleanup_for_save(task));
            }
            copy
        })
        .collect()
}
