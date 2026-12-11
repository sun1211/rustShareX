//! The `%i` file-name counter of the capture save path (open bug BUG-01: the first name was `2`, not `1`).
//!
//! Spec, from the original and `$TS` (never from the Rust code):
//! - original `TaskHelpers.GetFileName` hands `NameParser` the stored `NameParserAutoIncrementNumber` (default 0),
//!   and `NameParser.Parse` runs `AutoIncrementNumber++` ONCE per parse, before it substitutes `%i`, then
//!   `GetFileName` stores the parser's number back. So a fresh counter names the first capture `1`, the next `2`.
//! - `$TS packages/core/test/formats/name-pattern.test.ts`: `"%i_%i"` at counter 4 gives `"5_5"` and counter 5 (one
//!   increment per parse); `"%i{4}"` at counter 7 gives `"0007"`.
//! - `$TS packages/core/src/services/image-task-service.ts`: a typed file name does not run the parser, so the stored
//!   counter stays where it was.
//! - one counter for every kind of name: `GetFileName` reads and writes the one setting
//!   `ApplicationState.Settings.NameParserAutoIncrementNumber`, and the original names a file upload
//!   (`WorkerTask.CreateFileJobTask`, `FileUploadUseNamePattern`), a text task (`WorkerTask.CreateTextUploaderTask`)
//!   and a capture (`TaskHelpers.SaveImageAsFile`) through that one function. `$TS` does the same: `nameFor` in
//!   `upload-tasks-service.ts` (lines 135-137) and `image-task-service.ts` (lines 452-454) both store the number back.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig, settings, solid};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::upload::{Attempt, UploadError, UploadPort, UploadRequest, UploadSettings};
use sx_pipeline_plan::DestinationChoices;

/// Settings that save into `/shots` under `pattern`, with a fresh counter.
fn saving(pattern: &str) -> sx_feature_tasks::pipeline::PipelineSettings {
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.name_pattern = pattern.to_owned();
    s
}

/// A rig that stops every capture at the after-capture window, with the pattern `shot_%i`.
fn rig_with_window() -> Rig {
    let mut s = settings(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE);
    s.name_pattern = "shot_%i".to_owned();
    rig(s)
}

/// The file name the after-capture window of `task` shows.
fn shown_name(r: &Rig, task: u64) -> String {
    r.task(task).payload["dialog"]["fileName"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Presses Continue in the window of `task` with `file_name`.
fn continue_with(r: &mut Rig, task: u64, file_name: &str) {
    // The window answers with its three fields and no destination.
    let choice: Value = json!({
        "fileName": file_name,
        "afterCapture": "SaveImageToFile",
        "afterUpload": "None",
        "destination": null,
    });
    r.answer(task, json!({ "choice": choice.to_string() }));
}

/// Covers: [F-PIPE-31] [F-PIPE-03] a fresh counter names the first capture 1 and the next one 2
#[test]
fn consecutive_captures_are_numbered_from_1() {
    let mut r = rig(saving("shot_%i"));
    // 1. The first capture with a fresh counter
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_1.png"));
    // 2. The second capture takes the next number
    r.capture(2, solid(4, 4));
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot_2.png"));
    // 3. Exactly those two files exist, no gap and no number skipped
    assert!(r.exists("/shots/shot_1.png"));
    assert!(r.exists("/shots/shot_2.png"));
    assert!(!r.exists("/shots/shot_3.png"));
}

/// Covers: [F-PIPE-31] the stored counter is the number the last file used, and looking at a name does not use it up
#[test]
fn the_stored_counter_is_the_last_number_used() {
    let mut r = rig_with_window();
    // 1. Fresh counter: the first window shows 1, and showing it twice does not move the counter
    r.capture(1, solid(4, 4));
    assert_eq!(shown_name(&r, 1), "shot_1.png");
    assert_eq!(shown_name(&r, 1), "shot_1.png");
    // 2. Continue with the shown name: the file takes the number the window showed
    continue_with(&mut r, 1, "shot_1.png");
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_1.png"));
    // 3. One file used one number: the stored counter is 1, so the next window shows 2
    r.capture(2, solid(4, 4));
    assert_eq!(shown_name(&r, 2), "shot_2.png");
    continue_with(&mut r, 2, "shot_2.png");
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot_2.png"));
    // 4. Two files used two numbers: the stored counter is 2, so the third window shows 3
    r.capture(3, solid(4, 4));
    assert_eq!(shown_name(&r, 3), "shot_3.png");
}

/// Covers: [F-PIPE-31] a typed file name skips the parser, so the stored counter stays and the pattern still starts at 1
#[test]
fn a_typed_name_leaves_the_counter_alone() {
    let mut r = rig_with_window();
    // 1. The first capture is saved under a typed name
    r.capture(1, solid(4, 4));
    continue_with(&mut r, 1, "renamed.png");
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/renamed.png"));
    // 2. The counter did not move: the next window still shows number 1
    r.capture(2, solid(4, 4));
    assert_eq!(shown_name(&r, 2), "shot_1.png");
}

/// Covers: [F-PIPE-31] one parse moves the counter once, however many `%i` the pattern holds
#[test]
fn two_tokens_in_one_pattern_share_one_number() {
    let mut r = rig(saving("a%i_b%i"));
    // 1. Both tokens of the first capture show 1
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/a1_b1.png"));
    // 2. The counter moved once: both tokens of the second capture show 2
    r.capture(2, solid(4, 4));
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/a2_b2.png"));
}

/// Covers: [F-PIPE-31] `%i{4}` pads the number with zeros to four digits, starting from 0001
#[test]
fn a_padded_token_starts_at_0001() {
    let mut r = rig(saving("shot_%i{4}"));
    // 1. The first capture
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_0001.png"));
    // 2. The second capture
    r.capture(2, solid(4, 4));
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot_0002.png"));
}

/// An upload destination that records the file name of every request and answers with a link.
#[derive(Default)]
struct NamedPort {
    names: Mutex<Vec<String>>,
}

impl UploadPort for NamedPort {
    fn upload(&self, request: &UploadRequest, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        // The name the destination received is what the tests read
        self.names.lock().unwrap().push(request.file_name.clone());
        Ok(Attempt {
            url: Some("http://h/1".to_owned()),
            ..Attempt::default()
        })
    }
    fn shorten(&self, _url: &str, _destination: &str, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        // No test shortens a link
        Ok(Attempt::default())
    }
    fn share(&self, _url: &str, _destination: &str, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        // No test shares a link
        Ok(Attempt::default())
    }
}

/// A rig whose images upload to a [`NamedPort`], with `FileUploadUseNamePattern` on and the upload name pattern `up_%i`.
fn rig_uploading_by_pattern(pipeline: sx_feature_tasks::pipeline::PipelineSettings) -> (Rig, Arc<NamedPort>) {
    let port = Arc::new(NamedPort::default());
    let handed = Arc::clone(&port);
    let r = common::rig_with(pipeline, move |tasks| {
        // The upload step on the recording destination
        let up = tasks.register_upload(handed).unwrap();
        up.configure(UploadSettings {
            destinations: DestinationChoices {
                image_destination: "Imgur".to_owned(),
                text_destination: String::new(),
                image_file_destination: String::new(),
                text_file_destination: String::new(),
                file_destination: String::new(),
            },
            use_name_pattern: true,
            name_pattern: "up_%i".to_owned(),
            ..UploadSettings::default()
        });
    });
    (r, port)
}

/// Starts a task that only uploads the file at `path` (it must exist in the fake file system).
fn start_upload(r: &mut Rig, task: u64, path: &str) {
    r.k.dispatch_as(
        Origin::Control,
        "tasks.add",
        json!({
            "id": task, "job": "FileUpload", "dataType": "image", "fileName": "ignored.png",
            "plan": { "fixed": [{ "kind": "upload" }] },
            "filePath": path, "payload": { "job": "FileUpload", "dataType": "image" },
        }),
    )
    .unwrap();
    r.pump();
}

/// Starts a text task whose text is saved as a file.
fn start_text(r: &mut Rig, task: u64, text: &str) {
    r.k.dispatch_as(
        Origin::Control,
        "tasks.add",
        json!({
            "id": task, "job": "TextUpload", "dataType": "text", "fileName": "text",
            "plan": { "named": { "name": "text-task", "input": null } },
            "payload": { "text": text },
        }),
    )
    .unwrap();
    r.pump();
}

/// Covers: [F-PIPE-31] [F-UP-06] a file uploaded under the name pattern takes one number per file, the first being 1.
/// Spec: original `WorkerTask.CreateFileJobTask` (`else if (task.Info.TaskSettings.UploadSettings.FileUploadUseNamePattern)`)
/// names the upload with `TaskHelpers.GetFileName(task.Info.TaskSettings, ext)`, which stores
/// `ApplicationState.Settings.NameParserAutoIncrementNumber = nameParser.AutoIncrementNumber;` after every name;
/// `$TS upload-tasks-service.ts` `nameFor`: "The counter moves on after each generated name".
#[test]
fn consecutive_name_pattern_uploads_are_numbered_from_1() {
    let (mut r, port) = rig_uploading_by_pattern(settings(F::empty()));
    r.fs.seed(std::path::Path::new("/in/a.png"), b"A");
    r.fs.seed(std::path::Path::new("/in/b.png"), b"B");
    // 1. The first upload with a fresh counter takes number 1 and keeps its own extension
    start_upload(&mut r, 1, "/in/a.png");
    // 2. The second upload takes the next number
    start_upload(&mut r, 2, "/in/b.png");
    // 3. The destination got exactly these two names, in this order, with no number skipped or repeated
    assert_eq!(*port.names.lock().unwrap(), ["up_1.png", "up_2.png"]);
}

/// Covers: [F-PIPE-31] [F-PIPE-20] a text saved as a file takes one number per file, the first being 1.
/// Spec: original `WorkerTask.CreateTextUploaderTask` names the text with
/// `TaskHelpers.GetFileName(taskSettings, taskSettings.AdvancedSettings.TextFileExtension)` (the same function that
/// seeds `AutoIncrementNumber` from the settings and stores it back); `$TS upload-tasks-service.ts`: "const fileName =
/// nameFor(taskSettings, textOf(taskSettings));".
#[test]
fn consecutive_text_saves_are_numbered_from_1() {
    let mut s = settings(F::empty());
    s.name_pattern = "note_%i".to_owned();
    s.text_task_save_as_file = true;
    let mut r = rig(s);
    // 1. The first text with a fresh counter
    start_text(&mut r, 1, "first");
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/note_1.txt"));
    // 2. The second text takes the next number
    start_text(&mut r, 2, "second");
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/note_2.txt"));
    // 3. Each file holds its own text and no third file exists
    assert_eq!(r.file("/shots/note_1.txt"), b"first");
    assert_eq!(r.file("/shots/note_2.txt"), b"second");
    assert!(!r.exists("/shots/note_3.txt"));
}

/// Covers: [F-PIPE-31] captures and uploads draw from one counter.
/// Spec: `TaskHelpers.GetFileName` seeds `AutoIncrementNumber = ApplicationState.Settings.NameParserAutoIncrementNumber`
/// and writes it back, and it is the one function that names a capture (`SaveImageAsFile`) and a file upload
/// (`CreateFileJobTask`); `$TS` reads `app.nameParserAutoIncrementNumber` in both `image-task-service.ts:452` and
/// `upload-tasks-service.ts:135`. So the number a capture used is not offered again to the upload, nor the upload's
/// number to the next capture.
#[test]
fn uploads_and_captures_share_one_counter() {
    let mut pipeline = settings(F::SAVE_IMAGE_TO_FILE);
    pipeline.name_pattern = "shot_%i".to_owned();
    let (mut r, port) = rig_uploading_by_pattern(pipeline);
    r.fs.seed(std::path::Path::new("/in/a.png"), b"A");
    // 1. The capture takes the first number
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot_1.png"));
    // 2. The upload that follows takes the second, not the first again
    start_upload(&mut r, 2, "/in/a.png");
    assert_eq!(*port.names.lock().unwrap(), ["up_2.png"]);
    // 3. The upload used its number up: the next capture takes the third, not the second again
    r.capture(3, solid(4, 4));
    assert_eq!(r.task(3).file_path.as_deref(), Some("/shots/shot_3.png"));
}
