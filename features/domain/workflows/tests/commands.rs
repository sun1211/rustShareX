//! Commands of the `workflows` feature on the test kernel with the fake platform.
//! Ported from: `$TS packages/core/src/services/hotkey-workflow-services.test.ts` (WorkflowService).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sx_config::platform::Platform;
use sx_contracts::origin::Origin;
use sx_feature_workflows::{Workflows, WorkflowsState, rules};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{CommandError, KernelBuilder};

fn rig() -> TestKernel {
    TestKernel::with(KernelBuilder::new().add(Workflows::new(Platform::Windows)))
        .platform(fake_platform())
        .start()
        .unwrap()
}

fn ui(k: &mut TestKernel, id: &str, params: Value) -> Result<Value, CommandError> {
    let out = k.dispatch_as(Origin::Ui, id, params)?.output;
    // The hotkeys follow-up has no owner in this rig; its failure must not change the result.
    let _ = k.settle();
    Ok(out)
}

fn list(k: &TestKernel) -> Vec<sx_sharex_json::Value> {
    k.view().get::<WorkflowsState>().unwrap().workflows.clone()
}

fn jobs(k: &TestKernel) -> Vec<String> {
    list(k).iter().map(|w| rules::job_of(w).to_owned()).collect()
}

/// Covers: [F-HK-09][FS-03-08]
/// Ports: R4-13 hotkey-workflow-services#1
#[test]
fn crud_reset_add_duplicate_move_edit_remove() {
    let mut k = rig();
    // The default list of Windows has five workflows.
    ui(&mut k, "workflows.reset_defaults", json!(null)).unwrap();
    assert_eq!(list(&k).len(), 5);
    ui(&mut k, "workflows.add", json!({ "job": "OCR" })).unwrap();
    ui(&mut k, "workflows.duplicate", json!({ "index": 0 })).unwrap();
    assert_eq!(list(&k).len(), 7);
    // The duplicate has no hotkey.
    assert!(rules::binding_in(&list(&k)[1]).key.is_empty() || rules::binding_in(&list(&k)[1]).key == "None");
    ui(&mut k, "workflows.move", json!({ "from": 6, "to": 0 })).unwrap();
    // The last (added) workflow moved to the front.
    assert_eq!(jobs(&k)[0], "OCR");
    ui(
        &mut k,
        "workflows.set_job",
        json!({ "index": 0, "job": "ColorPicker" }),
    )
    .unwrap();
    assert_eq!(jobs(&k)[0], "ColorPicker");
    ui(
        &mut k,
        "workflows.set_binding",
        json!({ "index": 0, "key": "F9", "ctrl": true, "meta": true }),
    )
    .unwrap();
    let b = rules::binding_in(&list(&k)[0]);
    assert_eq!(
        (b.key.as_str(), b.ctrl, b.meta, b.shift),
        ("F9", true, true, false)
    );
    ui(&mut k, "workflows.clear_binding", json!({ "index": 0 })).unwrap();
    assert!(!rules::binding_in(&list(&k)[0]).ctrl);
    ui(&mut k, "workflows.remove", json!({ "index": 0 })).unwrap();
    assert_eq!(list(&k).len(), 6);
}

/// Covers: [F-HK-12][F-HK-13][FS-18-07]
/// Ports: R4-13 hotkey-workflow-services#2
#[test]
fn changes_bump_revision_and_find_is_exact() {
    let mut k = rig();
    ui(&mut k, "workflows.add", json!({ "job": "OCR" })).unwrap();
    let task = sx_config::task::create_task_settings().unwrap();
    let mut task = serde_json::to_value(&task).unwrap();
    task["Job"] = json!("OCR");
    task["Description"] = json!("My OCR");
    ui(
        &mut k,
        "workflows.set_task_settings",
        json!({ "index": 0, "taskSettings": task }),
    )
    .unwrap();
    assert_eq!(k.view().get::<WorkflowsState>().unwrap().revision, 2);
    let hit = ui(&mut k, "workflows.find", json!({ "description": "My OCR" })).unwrap();
    assert_eq!(hit["index"], 0);
    // Case-sensitive: the original compares exactly.
    let miss = ui(&mut k, "workflows.find", json!({ "description": "my ocr" })).unwrap();
    assert!(miss["index"].is_null());
}

/// Covers: [F-HK-11][FS-03-06]
/// Ports: R4-13 hotkey-workflow-services#3
#[test]
fn menu_lists_real_jobs_and_filters_edited() {
    let mut k = rig();
    // One workflow with no job, one plain, one edited later.
    for job in ["None", "OCR", "ColorPicker"] {
        ui(&mut k, "workflows.add", json!({ "job": job })).unwrap();
    }
    let mut task = serde_json::to_value(sx_config::task::create_task_settings().unwrap()).unwrap();
    task["Job"] = json!("ColorPicker");
    task["OverrideFTP"] = json!(true);
    ui(
        &mut k,
        "workflows.set_task_settings",
        json!({ "index": 2, "taskSettings": task }),
    )
    .unwrap();
    let all = ui(&mut k, "workflows.menu", json!(null)).unwrap();
    let idx: Vec<i64> = all["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["index"].as_i64().unwrap())
        .collect();
    assert_eq!(idx, vec![1, 2]);
    // Only edited.
    let current = serde_json::to_value(list(&k)).unwrap();
    ui(
        &mut k,
        "workflows.load",
        json!({ "workflows": current, "onlyEdited": true }),
    )
    .unwrap();
    let edited = ui(&mut k, "workflows.menu", json!(null)).unwrap();
    let idx: Vec<i64> = edited["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["index"].as_i64().unwrap())
        .collect();
    assert_eq!(idx, vec![2]);
}

/// Covers: [F-HK-02][FS-03-01]
/// Ports: R4-13 hotkey-workflow-services#4
#[test]
fn effective_settings_fall_back_to_the_defaults() {
    let mut k = rig();
    ui(&mut k, "workflows.add", json!({ "job": "RectangleRegion" })).unwrap();
    let out = ui(&mut k, "workflows.effective", json!({ "index": 0 })).unwrap();
    // The real schema default is a flag set that includes SaveImageToFile.
    assert!(
        out["taskSettings"]["AfterCaptureJob"]
            .as_str()
            .unwrap()
            .contains("SaveImageToFile")
    );
}

/// Edge cases: out-of-range index, unknown job, non-object settings.
#[test]
fn invalid_input_is_refused_or_ignored() {
    let mut k = rig();
    ui(&mut k, "workflows.add", json!({ "job": "OCR" })).unwrap();
    // An index past the end changes nothing.
    let before = k.view().get::<WorkflowsState>().unwrap().revision;
    ui(&mut k, "workflows.set_job", json!({ "index": 9, "job": "OCR" })).unwrap();
    assert_eq!(k.view().get::<WorkflowsState>().unwrap().revision, before);
    // Refusals: unknown job names, non-object settings, a missing workflow.
    assert!(ui(&mut k, "workflows.set_job", json!({ "index": 0, "job": "Nope" })).is_err());
    assert!(ui(&mut k, "workflows.add", json!({ "job": "Nope" })).is_err());
    assert!(
        ui(
            &mut k,
            "workflows.set_task_settings",
            json!({ "index": 0, "taskSettings": 3 })
        )
        .is_err()
    );
    assert!(ui(&mut k, "workflows.effective", json!({ "index": 9 })).is_err());
}

/// The inspect view carries counts only (convention §13).
#[test]
fn inspect_hides_user_content() {
    let mut k = rig();
    ui(&mut k, "workflows.add", json!({ "job": "OCR" })).unwrap();
    let text = serde_json::to_string(k.view().get::<WorkflowsState>().unwrap()).unwrap();
    assert!(text.contains("\"count\":1") && !text.contains("Job"));
}

/// Covers: [S-SET-02][F-WF-04] the task window edits the defaults until a workflow is chosen
#[test]
fn edit_task_chooses_which_settings_the_window_edits() {
    use sx_feature_workflows::state::TaskTarget;
    let mut k = rig();
    ui(&mut k, "workflows.reset_defaults", json!(null)).unwrap();
    // 1. Nothing chosen: the application defaults
    assert_eq!(k.view().get::<TaskTarget>().unwrap().index, None);
    // 2. A workflow in range is chosen
    ui(&mut k, "workflows.edit_task", json!({ "index": 2 })).unwrap();
    assert_eq!(k.view().get::<TaskTarget>().unwrap().index, Some(2));
    // 3. An index that left the list falls back to the defaults
    ui(&mut k, "workflows.edit_task", json!({ "index": 99 })).unwrap();
    assert_eq!(k.view().get::<TaskTarget>().unwrap().index, None);
    // 4. Null means the defaults again
    ui(&mut k, "workflows.edit_task", json!({ "index": 1 })).unwrap();
    ui(&mut k, "workflows.edit_task", json!({ "index": null })).unwrap();
    assert_eq!(k.view().get::<TaskTarget>().unwrap().index, None);
}

/// Covers: [F-HK-14][F-WF-01]
#[test]
fn watch_owners_list_the_defaults_and_every_workflow_with_its_folders() {
    // The default list has workflows; the first one watches a folder
    let mut k = rig();
    ui(&mut k, "workflows.reset_defaults", json!(null)).unwrap();
    let mut workflows = list(&k);
    let defaults = sx_config::task::create_task_settings().unwrap();
    let folder: sx_sharex_json::Value = sx_sharex_json::read_json(
        r#"{"FolderPath":"/in","Filter":"*.png","IncludeSubdirectories":true,"MoveFilesToScreenshotsFolder":false}"#,
    )
    .unwrap();
    workflows[0] = rules::with_task(&workflows[0], |task| {
        let object = task.as_object_mut().unwrap();
        object.insert("WatchFolderEnabled", sx_sharex_json::Value::from(true));
        object.insert(
            "WatchFolderList",
            sx_sharex_json::Value::from(vec![folder.clone()]),
        );
    });
    let owners = rules::watch_owners(&workflows, &defaults);
    // The defaults come first, then one owner per workflow with a section
    assert_eq!(owners[0]["owner"], json!({ "kind": "default" }));
    assert_eq!(owners[1]["owner"], json!({ "kind": "workflow", "index": 0 }));
    assert_eq!(owners[1]["enabled"], json!(true));
    assert_eq!(
        owners[1]["folders"],
        json!([{ "path": "/in", "filter": "*.png", "includeSubdirectories": true, "moveFilesToScreenshotsFolder": false }])
    );
    // Workflows that never enabled watching stay disabled
    assert_eq!(owners[2]["enabled"], json!(false));
}
