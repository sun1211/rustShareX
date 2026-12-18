//! The two questions in front of an image task's work: the quick task menu and the after-capture window (gap G13).
//!
//! Original: `UploadManager.RunImageTask` (`QuickTaskMenu`, `AfterCaptureWindow`). Ported from: `$TS
//! image-task-service.ts` (`runImageTask`). `$TS` asks both before it adds the task; here the task exists from the
//! capture on, so the questions are the first steps of its plan and the work behind them is planned only once they are
//! answered (the answers change the flags of the run). Whatever the user changes applies to this task only: nothing is
//! written to the settings. A question that is cancelled drops the task, as if the capture never ran (`$TS` returns
//! before it creates a task).

use crate::actions::base_name;
use crate::model::{AwaitKind, Decision, Outcome, StepReport, StepSpec};
use crate::pipeline::plan::{plan_after_menu, plan_file, plan_run};
use crate::pipeline::store::Pipeline;
use crate::pipeline::thumbs::{PREVIEW_EDGE, fitted_png};
use crate::pipeline::upload::{Choice, current_image_destination};
use crate::registry::StepCx;
use serde::Deserialize;
use serde_json::{Value, json};
use sx_codecs::{PngOptions, encode_png};
use sx_contracts::flags::AfterUploadTasks;
use sx_contracts::ids::TaskId;
use sx_pipeline_plan::{
    AfterCaptureWindowAction, MenuFlagSkips, QuickTaskInfo, RunSettings, apply_after_capture_window,
    apply_quick_task, custom_file_name, decode_after_capture, decode_after_upload, encode_after_capture,
    encode_after_upload, without_menu_flags,
};
use sx_raster::RgbaImage;

/// The after-capture window's answer, as `tasks.answer` carries it (the camel-case JSON of the window).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reply {
    /// The file name with its extension, as edited.
    file_name: String,
    /// The after-capture flags as text.
    after_capture: String,
    /// The after-upload flags as text.
    after_upload: String,
    /// The image destination (`kind:Name`) the Destinations tab picked; absent unless the pick changed.
    #[serde(default)]
    destination: Option<String>,
}

/// The quick task menu: the user picks a preset or continues with the configured flags.
pub(crate) fn quick_task(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // The first run opens the menu; the answer comes back with the next run of this step
    let Some(answer) = &cx.answer else {
        return ask_quick_task(p);
    };
    let current = p.flags_for(cx.task);
    // Continue keeps the run as it is, a preset replaces both flag sets, and any other answer ends the task
    let (flags, upload) = match answer {
        Decision::Accept => (current, None),
        // A pick names a preset or says continue
        Decision::Choice(pick) => match preset_of(p, pick) {
            Some(info) => {
                let run = RunSettings {
                    after_capture: current,
                    after_upload: AfterUploadTasks::empty(),
                    file_name: None,
                };
                let applied = apply_quick_task(&run, &info);
                (applied.after_capture, Some(applied.after_upload))
            }
            // "continue", or a pick that names no preset: the configured flags stay
            None => (current, None),
        },
        // A refusal ends the task quietly (a close is answered by the queue itself)
        Decision::Reject | Decision::Cancel | Decision::Path(_) => return StepReport::new(Outcome::Stop),
    };
    // The menu shows once per capture: its flag goes, the window's stays for the next question
    let flags = without_menu_flags(
        flags,
        MenuFlagSkips {
            skip_quick_task_menu: true,
            skip_after_capture_window: false,
        },
    );
    p.put_flags(cx.task, flags.bits());
    // The menu changes neither the file name nor the destination
    p.put_run_changes(cx.task, upload, None, None);
    let mut report = StepReport::done();
    // The window follows when the flags still ask for it, else the work
    report.patch.rest = Some(plan_after_menu(p, flags));
    report
}

/// The pause that opens the menu with the presets of the settings.
fn ask_quick_task(p: &Pipeline) -> StepReport {
    // The presets in their stored order, a divider (a preset without tasks) included
    let presets: Vec<Value> = p
        .quick_task_presets()
        .iter()
        .map(|info| {
            json!({
                "name": info.name.clone().unwrap_or_default(),
                "afterCaptureTasks": info.after_capture_tasks,
                "afterUploadTasks": info.after_upload_tasks,
            })
        })
        .collect();
    let mut report = StepReport::new(Outcome::Await(AwaitKind::QuickTask));
    report.patch.dialog = Some(json!({ "presets": presets }));
    report
}

/// The preset a menu pick (`preset:<index>`) names.
fn preset_of(p: &Pipeline, pick: &str) -> Option<QuickTaskInfo> {
    let index = pick.strip_prefix("preset:")?.parse::<usize>().ok()?;
    p.quick_task_presets().get(index).cloned()
}

/// The after-capture window: preview, file name and the flags of this run; Continue, Copy or Cancel.
pub(crate) fn after_capture_window(p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // The first run opens the window; the answer comes back with the next run of this step
    let Some(answer) = &cx.answer else {
        return ask_after_capture(p, cx);
    };
    // The preview picture has done its job once the window is answered
    p.remove_preview(cx.task);
    // The window's choices; a plain yes (or an answer that cannot be read) keeps the run as it is
    let reply = match answer {
        Decision::Choice(text) => serde_json::from_str::<Reply>(text).ok(),
        Decision::Accept => None,
        // A refusal ends the task quietly (a close is answered by the queue itself)
        Decision::Reject | Decision::Cancel | Decision::Path(_) => return StepReport::new(Outcome::Stop),
    };
    let run = RunSettings {
        after_capture: p.flags_for(cx.task),
        after_upload: p
            .after_upload_for(cx.task)
            .unwrap_or_else(|| p.default_after_upload(cx.task)),
        file_name: None,
    };
    // Continue takes the window's flags and name; Copy arrives as Continue with the copy-only flag, as in `$TS`
    let answered = reply.is_some();
    // The destination the Destinations tab picked for this run only (Original: the chosen radio sets this task's settings)
    let destination = reply.as_ref().and_then(|r| r.destination.clone());
    // Without a reading of the window nothing changes
    let applied = match reply {
        Some(r) => apply_after_capture_window(
            &run,
            AfterCaptureWindowAction::Continue {
                file_name: r.file_name,
                after_capture: decode_after_capture(&r.after_capture),
                after_upload: decode_after_upload(&r.after_upload),
            },
        ),
        None => Some(run),
    };
    // Only a cancel gives nothing, and a cancel never reaches here
    let Some(applied) = applied else {
        return StepReport::new(Outcome::Stop);
    };
    // The name counts only when it differs from the one the window showed
    let generated = cx.payload.pointer("/dialog/fileName").and_then(Value::as_str);
    let typed = applied
        .file_name
        .as_deref()
        .and_then(|edited| custom_file_name(generated.unwrap_or_default(), edited));
    // Neither question comes back: both flags are consumed
    let flags = without_menu_flags(
        applied.after_capture,
        MenuFlagSkips {
            skip_quick_task_menu: true,
            skip_after_capture_window: true,
        },
    );
    p.put_flags(cx.task, flags.bits());
    let mut report = StepReport::done();
    // A finished recording is a file that exists already: the typed name renames it, and the file jobs are planned
    if let Some(path) = reviewed_file(cx) {
        // The name belongs to the file now, so the later steps (and the task list) see it and the run keeps no typed name
        let renamed = typed.and_then(|name| rename_recording(p, path, &name));
        p.put_run_changes(
            cx.task,
            answered.then_some(applied.after_upload),
            None,
            destination,
        );
        // A rename that happened is the task's file from here on
        if let Some((new_path, new_name)) = renamed {
            report.patch.file_path = Some(new_path);
            report.patch.file_name = Some(new_name);
        }
        // Now the flags are final: the file's work is planned
        report.patch.rest = Some(plan_file(p, flags));
        // The recording needs none of the picture steps below
        return report;
    }
    p.put_run_changes(
        cx.task,
        answered.then_some(applied.after_upload),
        typed,
        destination,
    );
    // Now the flags are final: the work is planned
    report.patch.rest = Some(plan_run(p, flags));
    report
}

/// The recording of a task that asked for the window (`tasks.start_file` with `review`); `None` for a captured picture.
fn reviewed_file<'a>(cx: &StepCx<'a>) -> Option<&'a str> {
    // Only a task started with `review` treats its file as a recording
    let review = cx.payload.get("review").and_then(Value::as_bool).unwrap_or(false);
    cx.file_path.filter(|_| review)
}

/// Renames the recording to the name the window typed, unless that name is taken (nothing is ever overwritten) or is no
/// plain file name. Returns the new path and name when the file moved.
///
/// Original: `ScreenRecordForm` after the after-capture window; `$TS` `recording-service.ts` (`deliver`).
fn rename_recording(p: &Pipeline, path: &str, typed: &str) -> Option<(String, String)> {
    // A name with a folder in it would move the file out of the recordings folder: only plain names rename
    if base_name(typed) != typed {
        return None;
    }
    let current = std::path::Path::new(path);
    let target = current.with_file_name(typed);
    // A taken name keeps the old name and leaves the other file as it is
    if p.fs.stat(&target).is_ok() {
        return None;
    }
    // A refused rename keeps the old name: the recording is where it was
    p.fs.rename(current, &target).ok()?;
    Some((target.to_string_lossy().into_owned(), typed.to_owned()))
}

/// The multi-file question (S-PIPE-06): "Are you sure you want to upload {n} files?", asked before the first file of a batch
/// of more than ten uploads. Accepting starts the other files; a refusal ends this task and the others never start.
///
/// Original: `UploadManager.UploadFile(files[])` (`MultiUploadConfirmationWindow`). Ported from: `$TS`
/// `upload-tasks-service.ts` (`uploadFiles`).
pub(crate) fn confirm_multi_upload(_p: &Pipeline, _s: &StepSpec, cx: &StepCx) -> StepReport {
    // The other files of the batch travel in the leader's payload
    let others: Vec<String> = cx
        .payload
        .get("batch")
        .and_then(Value::as_array)
        .map(|files| {
            files
                .iter()
                .filter_map(|f| f.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    // The first run opens the question; the answer comes back with the next run of this step
    let Some(answer) = &cx.answer else {
        let mut report = StepReport::new(Outcome::Await(AwaitKind::Confirm));
        // The count includes the leader itself
        report.patch.dialog = Some(json!({ "kind": "multiUpload", "count": others.len() + 1 }));
        // The task waits at the question
        return report;
    };
    // The answer decides whether the batch goes on
    match answer {
        // Yes: the leader goes on to upload and the others start now
        Decision::Accept => {
            let mut report = StepReport::done();
            report.patch.start_files = Some(others);
            report
        }
        // A refusal ends the task quietly (a close is answered by the queue itself); the others never start
        Decision::Reject | Decision::Cancel | Decision::Choice(_) | Decision::Path(_) => {
            StepReport::new(Outcome::Stop)
        }
    }
}

/// The pause that opens the window with the generated name, the flags of this run and the picture.
fn ask_after_capture(p: &Pipeline, cx: &StepCx) -> StepReport {
    let task = cx.task;
    // A recording keeps the name it was written under and has no picture to preview; a capture is named by the pattern
    // (`$TS` always asks for "png") and previews the pixels
    let (file_name, image) = match reviewed_file(cx) {
        Some(path) => (base_name(path).to_owned(), None),
        None => {
            let window = p.slot(task).and_then(|s| s.window);
            (
                p.preview_file_name(task, "png", window).unwrap_or_default(),
                p.pixels(task).and_then(|image| preview_of(p, task, &image)),
            )
        }
    };
    let upload = p
        .after_upload_for(task)
        .unwrap_or_else(|| p.default_after_upload(task));
    let (destinations, current) = destination_choices(p);
    let mut report = StepReport::new(Outcome::Await(AwaitKind::AfterCapture));
    report.patch.dialog = Some(json!({
        "image": image,
        "fileName": file_name,
        "afterCapture": encode_after_capture(p.flags_for(task)),
        "afterUpload": encode_after_upload(upload),
        "destinations": destinations,
        "currentDestination": current,
    }));
    report
}

/// The hosts the Destinations tab lists for a picture, and the one the upload would use now (Original: the window's
/// radio list; `$TS` `destinationChoices("image", ..)` and `currentImageDestinationId`). Without the upload feature
/// there is nothing to choose, so the list is empty and no host is current.
fn destination_choices(p: &Pipeline) -> (Vec<Choice>, Option<String>) {
    // No upload step registered: the tab only says that uploads are not set up
    let Some(up) = p.upload_pipeline() else {
        return (Vec::new(), None);
    };
    let settings = up.settings();
    // The custom uploader a task overrides with decides which custom host the list names
    let custom_index = settings
        .override_custom_uploader
        .then_some(settings.custom_uploader_index);
    (
        up.port().choices("image", custom_index),
        Some(current_image_destination(&settings.destinations)),
    )
}

/// Writes the pictures the window previews and describes it: the whole picture (the preview menu copies that file) and a
/// copy of at most 1024 px for egui to load (`preview_view_of` names it); none when they cannot be written (the window then
/// says that no preview is available).
pub(crate) fn preview_of(p: &Pipeline, task: TaskId, image: &RgbaImage) -> Option<Value> {
    // The fast level: the preview is looked at once, not kept
    let options = PngOptions {
        compression_level: 1,
        ..PngOptions::default()
    };
    let bytes = encode_png(image, &options).ok()?.bytes?;
    let path = p.preview_path(task);
    // A refused write leaves the window without a picture, never the task without its capture
    p.write(&path, &bytes).ok()?;
    // The copy egui loads is never bigger than 1024 px; a picture that fits is written again as it is, so the copy always exists
    let small = fitted_png(image, PREVIEW_EDGE)?;
    p.write(&p.preview_view_path(task), &small).ok()?;
    Some(json!({
        "path": path.to_string_lossy(),
        "width": image.width(),
        "height": image.height(),
    }))
}
