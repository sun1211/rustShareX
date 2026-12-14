//! R-04: the after-capture window's Destinations tab lists the destinations and the chosen one gets the upload.
//!
//! Spec (`docs/flow/06-image-task-pipeline.md` section 1 and the sequence diagram): the after-capture window offers "toggle
//! after-capture tasks ..., after-upload tasks, and destination choice for this run"; the task asks `destinationChoices(image)`
//! of the upload service and opens `reviewAfterCapture(preview, file name, flags, destinations)`, then applies "flags,
//! destination, custom file name". `$TS` `image-task-service.ts` (the review step): the list is `destinationChoices("image",
//! settings)` (the before-upload window's list), the preselected one is `currentImageDestinationId` (the image host, or the
//! file host behind "File uploader"), and a chosen destination is applied with `withDestinationId(settings, "image", id)` to this
//! run's copy of the settings only. Card R-04 of `docs/plan/v3/08-task-cards.md`: "the list equals the before-upload window's
//! list; choose another destination and Continue -> the host of THAT destination gets the upload; the next capture uses the
//! saved default again; no choice -> default; upload feature absent -> empty list, no crash".
//!
//! Bug: the window's payload carried `"destinations": []` and no current destination, so the tab was always empty.
//!
//! The tests run the real step executors on the test kernel and answer the window the way it does (`tasks.answer`); only the
//! destinations behind the `UploadPort` are scripted, as in `upload.rs`.
//! Covers: [F-PIPE-02] [FS-06-02]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig_with, settings, solid};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::{AfterCaptureTasks as F, AfterUploadTasks};
use sx_contracts::ids::TaskId;
use sx_feature_tasks::pipeline::upload::{
    Attempt, Choice, UploadError, UploadPipeline, UploadPort, UploadRequest, UploadSettings,
};
use sx_feature_tasks::{AwaitKind, TaskState};
use sx_pipeline_plan::DestinationChoices;

/// The destinations that exist: two image hosts and a file host, as the upload feature would list them.
fn offered() -> Vec<Choice> {
    ["image:Imgur", "image:Flickr", "file:Dropbox"]
        .iter()
        .map(|id| Choice {
            id: (*id).to_owned(),
            host: id.split_once(':').unwrap().1.to_owned(),
            custom_name: None,
        })
        .collect()
}

/// Destinations that answer every upload with a link of their own name and remember each request.
struct Hosts {
    uploads: Mutex<Vec<UploadRequest>>,
}

impl UploadPort for Hosts {
    fn upload(&self, request: &UploadRequest, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.uploads.lock().unwrap().push(request.clone());
        Ok(Attempt {
            url: Some(format!("http://{}/1", request.destination)),
            ..Attempt::default()
        })
    }
    fn shorten(&self, _url: &str, _destination: &str, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        Ok(Attempt::default())
    }
    fn share(&self, _url: &str, _destination: &str, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        Ok(Attempt::default())
    }
    fn choices(&self, _data_type: &str, _custom_index: Option<i64>) -> Vec<Choice> {
        offered()
    }
}

/// The settings of the upload step: Imgur is the image destination, Dropbox the file destination.
fn upload_settings(image_destination: &str) -> UploadSettings {
    UploadSettings {
        destinations: DestinationChoices {
            image_destination: image_destination.to_owned(),
            text_destination: "Pastebin".to_owned(),
            image_file_destination: "Dropbox".to_owned(),
            text_file_destination: "Dropbox".to_owned(),
            file_destination: "Dropbox".to_owned(),
        },
        retry_pause_ms: Some(0),
        ..UploadSettings::default()
    }
}

/// A rig with the upload step on [`Hosts`] (or without any upload feature when `with_upload` is false).
fn up_rig(
    flags: F,
    image_destination: &str,
    with_upload: bool,
) -> (Rig, Arc<Hosts>, Option<Arc<UploadPipeline>>) {
    let hosts = Arc::new(Hosts {
        uploads: Mutex::default(),
    });
    let handle = Arc::new(Mutex::new(None));
    let (port, out) = (Arc::clone(&hosts), Arc::clone(&handle));
    let settings_of_step = upload_settings(image_destination);
    let r = rig_with(settings(flags), move |tasks| {
        // Without the upload feature no step is registered at all
        if with_upload {
            let up = tasks.register_upload(port).unwrap();
            up.configure(settings_of_step);
            *out.lock().unwrap() = Some(up);
        }
    });
    let up = handle.lock().unwrap().take();
    (r, hosts, up)
}

/// What the window answers on Continue: the name, the two flag sets and the destination the Destinations tab picked.
fn answer(destination: Value) -> Value {
    answer_with(destination, "SaveImageToFile, UploadImageToHost")
}

/// [`answer`] with the after-capture flags of the run named.
fn answer_with(destination: Value, after_capture: &str) -> Value {
    json!({ "choice": json!({
        "fileName": "shot.png",
        "afterCapture": after_capture,
        "afterUpload": "None",
        "destination": destination,
    }).to_string() })
}

/// The dialog object the window is drawn from.
fn dialog(r: &Rig, task: u64) -> Value {
    r.task(task).payload["dialog"].clone()
}

/// The flags of the run: the window, the saved file and the upload.
const FLAGS: F = F::SHOW_AFTER_CAPTURE_WINDOW
    .union(F::SAVE_IMAGE_TO_FILE)
    .union(F::UPLOAD_IMAGE_TO_HOST);

/// The destinations `offered` lists, as the window's payload carries them.
fn offered_json() -> Value {
    json!([
        { "id": "image:Imgur", "host": "Imgur", "customName": null },
        { "id": "image:Flickr", "host": "Flickr", "customName": null },
        { "id": "file:Dropbox", "host": "Dropbox", "customName": null },
    ])
}

/// Covers: [F-PIPE-02] [FS-06-02] R-04 row "the list equals the before-upload window's list" (and the preselected host)
#[test]
fn the_destinations_tab_lists_what_the_before_upload_window_lists_and_preselects_the_image_host() {
    // 1. The after-capture window of an image capture: the three destinations and the host the upload would use
    let (mut r, _hosts, _up) = up_rig(FLAGS, "Imgur", true);
    r.capture(1, solid(8, 8));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::AfterCapture));
    let window = dialog(&r, 1);
    assert_eq!(window["destinations"], offered_json());
    assert_eq!(window["currentDestination"], json!("image:Imgur"));
    // 2. The before-upload window of the same destinations lists exactly the same
    let (mut b, _hosts, _up) = up_rig(
        F::SAVE_IMAGE_TO_FILE | F::UPLOAD_IMAGE_TO_HOST | F::SHOW_BEFORE_UPLOAD_WINDOW,
        "Imgur",
        true,
    );
    b.capture(1, solid(8, 8));
    assert_eq!(b.task(1).state, TaskState::AwaitingUser(AwaitKind::BeforeUpload));
    assert_eq!(dialog(&b, 1)["destinations"], window["destinations"]);
    // 3. "File uploader" is no host of its own: the preselected one is the file host behind it (`currentImageDestinationId`)
    let (mut f, _hosts, _up) = up_rig(FLAGS, "FileUploader", true);
    f.capture(1, solid(8, 8));
    assert_eq!(dialog(&f, 1)["currentDestination"], json!("file:Dropbox"));
}

/// Covers: [F-PIPE-02] [FS-06-02] FR-21 (ADR 0023): the window opens with the after-upload tasks of the run's own workflow, and a
/// capture that brought none opens with the step's own
#[test]
fn the_window_starts_from_the_after_upload_tasks_of_the_runs_own_workflow() {
    let (mut r, _hosts, up) = up_rig(FLAGS, "Imgur", true);
    // The step's own after-upload task is copying the link
    let mut own = upload_settings("Imgur");
    own.after_upload = AfterUploadTasks::COPY_URL_TO_CLIPBOARD.bits();
    up.unwrap().configure(own);
    // The second capture comes from a workflow that opens the link instead
    r.pipe
        .put_task_settings(TaskId(2), &json!({ "AfterUploadJob": "OpenURL" }));
    r.capture(1, solid(8, 8));
    r.capture(2, solid(8, 8));
    assert_eq!(dialog(&r, 1)["afterUpload"], json!("CopyURLToClipboard"));
    assert_eq!(dialog(&r, 2)["afterUpload"], json!("OpenURL"));
}

/// Covers: [F-PIPE-02] [FS-06-02] R-04 rows "choose another destination and Continue -> the host of THAT destination gets the
/// upload", "the next capture uses the saved default again", "no choice -> default"
#[test]
fn the_chosen_destination_gets_the_upload_for_this_run_only() {
    let (mut r, hosts, up) = up_rig(FLAGS, "Imgur", true);
    let up = up.unwrap();
    let sent = |hosts: &Hosts| -> Vec<String> {
        hosts
            .uploads
            .lock()
            .unwrap()
            .iter()
            .map(|u| u.destination.clone())
            .collect()
    };
    // 1. The user chooses Flickr: the upload goes to Flickr, and the task shows Flickr's link
    r.capture(1, solid(8, 8));
    r.answer(1, answer(json!("image:Flickr")));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(sent(&hosts), ["image:Flickr"]);
    assert_eq!(r.task(1).result.url.as_deref(), Some("http://image:Flickr/1"));
    // 2. The next capture, answered without a choice, uses the saved default again; the settings were never touched
    r.capture(2, solid(8, 8));
    r.answer(2, answer(Value::Null));
    assert_eq!(r.task(2).state, TaskState::Completed);
    assert_eq!(sent(&hosts), ["image:Flickr", "image:Imgur"]);
    assert_eq!(up.settings().destinations.image_destination, "Imgur");
    // 3. A file host picked for a picture goes through "File uploader": the file host receives it
    r.capture(3, solid(8, 8));
    r.answer(3, answer(json!("file:Dropbox")));
    assert_eq!(sent(&hosts), ["image:Flickr", "image:Imgur", "file:Dropbox"]);
    // 4. A third capture without a choice is back on the default
    r.capture(4, solid(8, 8));
    r.answer(4, answer(Value::Null));
    assert_eq!(
        sent(&hosts),
        ["image:Flickr", "image:Imgur", "file:Dropbox", "image:Imgur"]
    );
    assert_eq!(up.settings().destinations.image_destination, "Imgur");
}

/// Covers: [F-PIPE-02] [FS-06-02] R-04 row "upload feature absent -> empty list, no crash"
#[test]
fn without_the_upload_feature_the_list_is_empty_and_the_task_still_runs() {
    // No upload step is registered; the window asks, and the picture is saved
    let (mut r, _hosts, _up) = up_rig(
        F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE,
        "Imgur",
        false,
    );
    r.capture(1, solid(8, 8));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::AfterCapture));
    let window = dialog(&r, 1);
    assert_eq!(window["destinations"], json!([]));
    assert_eq!(window["currentDestination"], Value::Null);
    // The answer (even one that names a destination nothing can serve) ends in a saved picture, not a crash
    r.answer(1, answer(json!("image:Flickr")));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(r.exists("/shots/shot.png"));
}

/// Covers: [F-PIPE-02] [FS-06-02] flow 06 section 1 "destination choice for this run": a choice of one task does not reach
/// another task that is open at the same time
#[test]
fn a_destination_chosen_by_one_task_does_not_reach_a_task_open_at_the_same_time() {
    let (mut r, hosts, _up) = up_rig(FLAGS, "Imgur", true);
    let sent = |hosts: &Hosts| -> Vec<String> {
        hosts
            .uploads
            .lock()
            .unwrap()
            .iter()
            .map(|u| u.destination.clone())
            .collect()
    };
    // 1. Task 1 chooses Flickr and is held open at the before-upload window (its run asks for it), before any upload
    r.capture(1, solid(8, 8));
    r.answer(
        1,
        answer_with(
            json!("image:Flickr"),
            "SaveImageToFile, UploadImageToHost, ShowBeforeUploadWindow",
        ),
    );
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::BeforeUpload));
    assert_eq!(dialog(&r, 1)["current"], json!("image:Flickr"));
    assert!(sent(&hosts).is_empty());
    // 2. Task 2 runs meanwhile and makes no choice: its upload goes to the saved default, not to task 1's Flickr
    r.capture(2, solid(8, 8));
    r.answer(2, answer(Value::Null));
    assert_eq!(r.task(2).state, TaskState::Completed);
    assert_eq!(sent(&hosts), ["image:Imgur"]);
    // 3. Task 1 is still held with its own choice; released with what its window offers, it uploads to Flickr
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::BeforeUpload));
    assert_eq!(dialog(&r, 1)["current"], json!("image:Flickr"));
    r.answer(1, json!({ "choice": "destination:image:Flickr" }));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(sent(&hosts), ["image:Imgur", "image:Flickr"]);
}
