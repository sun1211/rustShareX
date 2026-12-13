//! R-09: a finished recording goes through the after-capture window, as a file task started with `review`.
//!
//! Spec (`docs/flow/11-screen-recording.md` section 6): "If not aborted and the file exists -> after-capture window (flow 06
//! section 1, with the file path) -> accepted: optional rename to the custom file name -> `CreateFileJobTask(path, ...)`
//! (file jobs + upload as configured)". Rebuild (`deliver`): "the window opens only when the `ShowAfterCaptureWindow` flag is
//! set; Cancel leaves the file where it is and starts no task (the result is still `done`); a new name renames the file unless
//! that name already exists; the window's edited after-capture/after-upload flags apply to this task only; then
//! `runFileJob(path, settings)`". Card R-09 of `docs/plan/v3/08-task-cards.md`: `tasks.start_file` gets `review: bool`
//! (default false); with `review` the after-capture window step is planned first.
//!
//! Bug: a finished recording never showed the window: the recorder host answered "keep the name" and the file task ran with
//! the flags of the settings.
//!
//! The tests run the real step executors on the test kernel with the file in the in-memory file system, and answer the window
//! the way it does (`tasks.answer`); only the destinations behind the `UploadPort` are scripted. What the recorder does before
//! (`recording.done` starting the task) is covered in `features/domain/recording/tests/commands.rs` and, with the real app,
//! in `apps/desktop/tests/wiring_recording_review.rs`.
//! Covers: [F-REC-22] [F-PIPE-02]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig_with, settings};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::upload::{
    Attempt, UploadError, UploadPipeline, UploadPort, UploadRequest, UploadSettings,
};
use sx_feature_tasks::{AwaitKind, TaskState};
use sx_pipeline_plan::DestinationChoices;
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;

/// The folder the recordings are written to.
const REC: &str = "/rec";

/// Destinations that remember every upload and answer with a link.
struct Hosts {
    uploads: Mutex<Vec<UploadRequest>>,
}

impl UploadPort for Hosts {
    fn upload(&self, request: &UploadRequest, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.uploads.lock().unwrap().push(request.clone());
        Ok(Attempt {
            url: Some("http://host/1".to_owned()),
            ..Attempt::default()
        })
    }
    fn shorten(&self, _url: &str, _destination: &str, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        Ok(Attempt::default())
    }
    fn share(&self, _url: &str, _destination: &str, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        Ok(Attempt::default())
    }
}

/// A rig whose settings upload and ask for the window; the upload step is on [`Hosts`].
fn recording_rig() -> (Rig, Arc<Hosts>, Arc<UploadPipeline>) {
    let hosts = Arc::new(Hosts {
        uploads: Mutex::default(),
    });
    let handle = Arc::new(Mutex::new(None));
    let (port, out) = (Arc::clone(&hosts), Arc::clone(&handle));
    let r = rig_with(
        settings(F::SHOW_AFTER_CAPTURE_WINDOW | F::UPLOAD_IMAGE_TO_HOST),
        move |tasks| {
            let up = tasks.register_upload(port).unwrap();
            // Dropbox takes every file that is not a picture or a text
            up.configure(UploadSettings {
                destinations: DestinationChoices {
                    image_destination: "Imgur".to_owned(),
                    text_destination: "Pastebin".to_owned(),
                    image_file_destination: "Dropbox".to_owned(),
                    text_file_destination: "Dropbox".to_owned(),
                    file_destination: "Dropbox".to_owned(),
                },
                retry_pause_ms: Some(0),
                ..UploadSettings::default()
            });
            *out.lock().unwrap() = Some(up);
        },
    );
    let up = handle.lock().unwrap().take().unwrap();
    (r, hosts, up)
}

/// Puts a finished recording in the recordings folder and starts its file task with the window, as `recording.done` does.
fn finish_recording(r: &mut Rig, task: u64, name: &str, bytes: &[u8]) -> String {
    // The recorder has written the file by the time the task starts
    let path = format!("{REC}/{name}");
    r.fs.seed(Path::new(&path), bytes);
    r.k.dispatch_as(
        Origin::Control,
        "tasks.start_file",
        json!({ "task": task, "path": path, "review": true }),
    )
    .unwrap();
    r.pump();
    path
}

/// What the window answers on Continue: the file name and the two flag sets of this run.
fn answer(file_name: &str, after_capture: &str, after_upload: &str) -> Value {
    json!({ "choice": json!({
        "fileName": file_name,
        "afterCapture": after_capture,
        "afterUpload": after_upload,
        "destination": null,
    }).to_string() })
}

/// The files the host received, as (name, destination, bytes).
fn received(hosts: &Hosts) -> Vec<(String, String, Vec<u8>)> {
    hosts
        .uploads
        .lock()
        .unwrap()
        .iter()
        .map(|u| (u.file_name.clone(), u.destination.clone(), u.data.clone()))
        .collect()
}

/// Covers: [F-REC-22] R-09 "with `review`, the existing after-capture-window step is planned first": nothing runs before the answer
#[test]
fn a_reviewed_recording_asks_the_window_before_any_work_runs() {
    let (mut r, hosts, _up) = recording_rig();
    let path = finish_recording(&mut r, 1, "ScreenRecording-1.mp4", b"video-1");
    // 1. The task waits at the window, which shows the recording's own name and no picture
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::AfterCapture));
    let window = r.task(1).payload["dialog"].clone();
    assert_eq!(window["fileName"], json!("ScreenRecording-1.mp4"));
    assert_eq!(window["image"], Value::Null);
    // 2. The flags the window offers are the settings' ones: the upload is on
    assert!(
        window["afterCapture"]
            .as_str()
            .unwrap()
            .contains("UploadImageToHost"),
        "{window}"
    );
    // 3. Nothing ran yet: no upload, and the file is where the recorder wrote it
    assert!(received(&hosts).is_empty());
    assert_eq!(r.file(&path), b"video-1");
    // 4. A file task started without `review` asks nothing, even with the window flag in the settings, and uploads at once
    r.fs.seed(Path::new("/rec/plain.mp4"), b"plain");
    r.k.dispatch_as(
        Origin::Control,
        "tasks.start_file",
        json!({ "task": 2, "path": "/rec/plain.mp4" }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.task(2).state, TaskState::Completed);
    assert_eq!(
        received(&hosts),
        vec![(
            "plain.mp4".to_owned(),
            "file:Dropbox".to_owned(),
            b"plain".to_vec()
        )]
    );
}

/// Covers: [F-REC-22] R-09 row "Continue with upload turned off -> no upload, the next recording uploads again" (flags apply to this task only)
#[test]
fn continue_with_the_upload_turned_off_uploads_nothing_and_the_next_recording_uploads_again() {
    let (mut r, hosts, _up) = recording_rig();
    // 1. The user turns the upload off in the window and continues: the task ends without an upload and without a link
    finish_recording(&mut r, 1, "ScreenRecording-1.mp4", b"video-1");
    r.answer(1, answer("ScreenRecording-1.mp4", "None", "None"));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(received(&hosts).is_empty());
    assert_eq!(r.task(1).result.url, None);
    // The finished task is in the history: the control of the Cancel case, which leaves no row
    assert_eq!(r.recorded().of("history.record").len(), 1);
    // 2. The next recording offers the settings' flags again (upload on); Continue as it is uploads the file
    finish_recording(&mut r, 2, "ScreenRecording-2.mp4", b"video-2");
    let window = r.task(2).payload["dialog"].clone();
    assert!(
        window["afterCapture"]
            .as_str()
            .unwrap()
            .contains("UploadImageToHost"),
        "{window}"
    );
    r.answer(2, answer("ScreenRecording-2.mp4", "UploadImageToHost", "None"));
    assert_eq!(r.task(2).state, TaskState::Completed);
    assert_eq!(
        received(&hosts),
        vec![(
            "ScreenRecording-2.mp4".to_owned(),
            "file:Dropbox".to_owned(),
            b"video-2".to_vec()
        )]
    );
    assert_eq!(r.task(2).result.url.as_deref(), Some("http://host/1"));
}

/// Covers: [F-REC-22] R-09 rows "new name -> file renamed" and "name taken -> old name kept, the other file unchanged"
#[test]
fn a_new_name_renames_the_file_and_a_taken_name_keeps_the_old_one() {
    let (mut r, hosts, _up) = recording_rig();
    // 1. A free name: the file moves, the task follows the new path, and the upload carries the new name
    finish_recording(&mut r, 1, "ScreenRecording-1.mp4", b"video-1");
    r.answer(1, answer("Holiday.mp4", "UploadImageToHost", "None"));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert!(!r.exists("/rec/ScreenRecording-1.mp4"), "the old name is gone");
    assert_eq!(r.file("/rec/Holiday.mp4"), b"video-1");
    assert_eq!(r.task(1).file_path.as_deref(), Some("/rec/Holiday.mp4"));
    assert_eq!(r.task(1).file_name, "Holiday.mp4");
    // 2. A name that exists: the recording keeps its name and the other file stays as it was
    r.fs.seed(Path::new("/rec/taken.mp4"), b"someone else's file");
    finish_recording(&mut r, 2, "ScreenRecording-2.mp4", b"video-2");
    r.answer(2, answer("taken.mp4", "UploadImageToHost", "None"));
    assert_eq!(r.task(2).state, TaskState::Completed);
    assert_eq!(r.file("/rec/ScreenRecording-2.mp4"), b"video-2");
    assert_eq!(r.file("/rec/taken.mp4"), b"someone else's file");
    assert_eq!(r.task(2).file_path.as_deref(), Some("/rec/ScreenRecording-2.mp4"));
    // 3. The uploads carried the file names the files had at that moment
    let names: Vec<String> = received(&hosts).into_iter().map(|(name, _, _)| name).collect();
    assert_eq!(names, ["Holiday.mp4", "ScreenRecording-2.mp4"]);
}

/// Covers: [F-REC-22] R-09 row "Cancel -> file still there, no task result, no history row"
#[test]
fn cancel_leaves_the_file_and_starts_no_task() {
    let (mut r, hosts, _up) = recording_rig();
    let path = finish_recording(&mut r, 1, "ScreenRecording-1.mp4", b"video-1");
    // The user presses Cancel in the window
    r.answer(1, json!("cancel"));
    // 1. The file is exactly where it was, with its bytes
    assert_eq!(r.file(&path), b"video-1");
    // 2. No task was kept: nothing in the queue, no upload, no history row, no completion
    assert!(
        r.state().queue.get(sx_contracts::ids::TaskId(1)).is_none(),
        "the task was kept"
    );
    assert!(received(&hosts).is_empty());
    assert!(r.recorded().of("history.record").is_empty());
}

/// Every file of the in-memory file system whose name is `name`, found by walking it from the root. A folder met twice (the
/// fake keeps `..` as a folder of its own) is walked once, and an entry without a name is skipped.
fn files_named(fs: &MemoryFileSystem, name: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut pending = vec![std::path::PathBuf::from("/")];
    // One folder per pass: its files are judged, its sub-folders walked later
    while let Some(folder) = pending.pop() {
        // A folder already walked (or one that cannot be listed) is skipped
        let Ok(entries) = fs.list(&folder) else {
            continue;
        };
        // Walking each folder once ends the loop even where the fake's paths loop back
        if !seen.insert(folder.clone()) {
            continue;
        }
        // Each entry is a folder to walk or a file to judge
        for entry in entries.into_iter().filter(|e| !e.name.is_empty()) {
            let path = folder.join(&entry.name);
            // A folder is walked later; a file with the name is a hit
            if entry.is_dir {
                pending.push(path);
            } else if entry.name == name {
                found.push(path);
            }
        }
    }
    found
}

/// Covers: [F-REC-22] R-09 safety: a typed name with a folder in it never moves the recording out of its folder. The spec is
/// silent on whether such a name is refused or ignored (owner question open), so only the safety property is asserted: the
/// recording stays at its path with its bytes and no file of that name exists outside the recordings folder.
#[test]
fn a_typed_name_with_a_folder_in_it_never_moves_the_recording() {
    let (mut r, _hosts, _up) = recording_rig();
    // Each name would put the file in another folder: above the recordings folder, and below it
    for (task, typed, base, resolved) in [
        (1, "../evil.mp4", "evil.mp4", ["/evil.mp4", "/rec/../evil.mp4"]),
        (2, "sub/x.mp4", "x.mp4", ["/sub/x.mp4", "/rec/sub/x.mp4"]),
    ] {
        let bytes = format!("video-{task}");
        let path = finish_recording(
            &mut r,
            task,
            &format!("ScreenRecording-{task}.mp4"),
            bytes.as_bytes(),
        );
        r.answer(task, answer(typed, "UploadImageToHost", "None"));
        // 1. The recording is still where the recorder wrote it, with its bytes
        assert_eq!(r.file(&path), bytes.as_bytes(), "the recording moved for {typed}");
        // 2. Nothing of that name was written to the places the name points at
        for place in resolved {
            assert!(!r.fs.exists(Path::new(place)), "{typed} wrote {place}");
        }
        // 3. Walking the whole file system finds the name nowhere but in the recordings folder itself
        let outside: Vec<_> = files_named(&r.fs, base)
            .into_iter()
            .filter(|p| p.parent() != Some(Path::new(REC)))
            .collect();
        assert!(outside.is_empty(), "{typed} left {outside:?}");
    }
}
