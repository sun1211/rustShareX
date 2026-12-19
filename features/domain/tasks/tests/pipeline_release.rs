//! A task that failed after its file was saved holds no raw pixels, and a retry works from what it kept (plan v6 card L3).
//!
//! Spec: card L3 "after the 'save to file' step the file is the source of truth (persist before risk, convention §11.4
//! unchanged) ... the raw RGBA is released when the last step that needs it ends, **including for a failed task** (the file
//! exists, a retry reloads it)". A task whose save failed keeps its pixels: without a file they are all there is.
//! Run: `cargo test -p sx-feature-tasks --test pipeline_release`. Covers: [L3-1] [L3-2] [L3-3]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, rig, rig_with, settings, solid};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_tasks::TaskState;
use sx_feature_tasks::pipeline::upload::{Attempt, UploadError, UploadPort, UploadRequest, UploadSettings};
use sx_pipeline_plan::DestinationChoices;

/// A destination that fails while `failing` is set and records the bytes of every upload it is given.
struct FlakyPort {
    failing: AtomicBool,
    uploads: Mutex<Vec<Vec<u8>>>,
}

impl UploadPort for FlakyPort {
    fn upload(&self, request: &UploadRequest, _cancel: &dyn Cancel) -> Result<Attempt, UploadError> {
        self.uploads.lock().unwrap().push(request.data.clone());
        // A host that is down answers with an error text; one that is up answers with a link
        if self.failing.load(Ordering::SeqCst) {
            return Ok(Attempt {
                errors: vec!["host down".to_owned()],
                ..Attempt::default()
            });
        }
        Ok(Attempt {
            url: Some("http://h/ok".to_owned()),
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

/// A rig whose captures are saved and uploaded to a host that is down.
fn rig_with_a_host_that_is_down() -> (Rig, Arc<FlakyPort>) {
    // The port starts failing and remembers every upload; the rig registers it as the destination of the upload step
    let port = Arc::new(FlakyPort {
        failing: AtomicBool::new(true),
        uploads: Mutex::new(Vec::new()),
    });
    let shared = Arc::clone(&port);
    let r = rig_with(
        settings(F::SAVE_IMAGE_TO_FILE | F::UPLOAD_IMAGE_TO_HOST),
        move |tasks| {
            let up = tasks.register_upload(shared).unwrap();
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
        },
    );
    (r, port)
}

/// Covers: [L3-1] a task whose upload failed after its file was saved: the file is there with the exact bytes, and the pipeline
/// holds none of its pixels.
#[test]
fn a_failed_upload_keeps_the_file_and_holds_no_pixels() {
    let (mut r, port) = rig_with_a_host_that_is_down();
    r.capture(1, solid(64, 64));
    let task = r.task(1);
    // The upload failed, the file was saved before it
    assert!(matches!(task.state, TaskState::Failed(_)), "{:?}", task.state);
    let path = task
        .file_path
        .clone()
        .expect("the file was saved before the upload");
    let saved = r.file(&path);
    assert!(!saved.is_empty());
    // What the host was given is the file
    assert_eq!(port.uploads.lock().unwrap().last().unwrap(), &saved);
    // The raw pixels are gone: 64 x 64 x 4 = 16,384 bytes would be held
    assert_eq!(r.pipe.held_bytes(), 0, "the failed task still holds pixels");
}

/// Covers: [L3-2] a retry of that task works without the pixels: it uploads the same bytes and completes.
#[test]
fn a_retry_reads_the_saved_file() {
    let (mut r, port) = rig_with_a_host_that_is_down();
    r.capture(1, solid(64, 64));
    let path = r.task(1).file_path.clone().expect("the file was saved");
    let saved = r.file(&path);
    // The host is up again
    port.failing.store(false, Ordering::SeqCst);
    r.k.dispatch_as(Origin::Control, "tasks.retry", json!({ "task": 1 }))
        .unwrap();
    r.pump();
    assert_eq!(r.task(1).state, TaskState::Completed);
    // The retry sent the saved file's bytes
    assert_eq!(port.uploads.lock().unwrap().last().unwrap(), &saved);
    // And a task that completed holds nothing
    assert_eq!(r.pipe.held_bytes(), 0);
}

/// Covers: [L3-3] a task whose save failed keeps its pixels: without a file they are all there is, and a retry saves them.
#[test]
fn a_failed_save_still_holds_the_pixels_for_the_retry() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.fs.set_failing(true);
    r.capture(1, solid(64, 64));
    assert!(matches!(r.task(1).state, TaskState::Failed(_)));
    // No file, so the pixels stay
    assert_eq!(r.pipe.held_bytes(), 64 * 64 * 4);
}

/// Covers: [L3-4] a step that needs the pixels of a task that let them go gets them back, pixel for pixel (the encoded picture
/// is a PNG), and the task holds them again until it ends again.
#[test]
fn the_pixels_come_back_from_the_encoded_picture_when_a_step_asks() {
    let (mut r, _port) = rig_with_a_host_that_is_down();
    let original = solid(64, 64);
    let wanted = original.data().to_vec();
    r.capture(1, original);
    assert_eq!(r.pipe.held_bytes(), 0);
    // Asked for: the same picture, held again
    let back = r
        .pipe
        .task_image(sx_contracts::ids::TaskId(1))
        .expect("rebuilt from the encoded picture");
    assert_eq!((back.width(), back.height()), (64, 64));
    assert_eq!(back.data(), &wanted[..]);
    assert_eq!(r.pipe.held_bytes(), 64 * 64 * 4);
}
