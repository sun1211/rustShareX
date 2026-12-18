//! The pictures the pipeline hands to the windows are small (plan v6 card L1).
//!
//! Spec: card L1 (1) "a 192 px max-edge thumbnail is made once per capture from the in-memory pixels; the toast uses it",
//! (2) "the task preview pane uses a preview image (max edge at most 1024 px)", (3) "no code hands a file larger than 1 MP to
//! egui". The capture's own file stays what it is; the toast and the preview window get pictures of their own, and the menu
//! that copies the preview's picture still copies the whole one.
//! Run: `cargo test -p sx-feature-tasks --test thumbnails`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{Rig, noisy, rig, settings, solid};
use serde_json::{Value, json};
use sx_codecs::{PngOptions, decode_image, encode_png};
use sx_contracts::flags::AfterCaptureTasks as F;
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::preview_view_of;

/// The size of the picture stored at `path` in the rig's file system.
fn size_of(r: &Rig, path: &str) -> (u32, u32) {
    let image = decode_image(&r.file(path), true).unwrap();
    (image.width(), image.height())
}

/// The `context` of the first toast the pipeline asked for.
fn toast(r: &Rig) -> Value {
    r.recorded().of("notifications.show")[0]["context"].clone()
}

/// Covers: [L1-1] the toast's picture is a thumbnail of at most 192 pixels, not the capture's file.
#[test]
fn the_toast_picture_is_a_192_px_thumbnail_not_the_capture_file() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, noisy(1000, 600));
    let context = toast(&r);
    let file = context["filePath"].as_str().unwrap();
    let picture = context["imagePath"].as_str().unwrap();
    // 1. The toast picture is a file of its own, 192 px on the long side, with the proportions kept (600 * 192 / 1000 = 115)
    assert_ne!(picture, file);
    assert_eq!(size_of(&r, picture), (192, 115));
    // 2. The actions of the toast still act on the capture's own file, whole
    assert_eq!(size_of(&r, file), (1000, 600));
    assert_eq!(context["isImageFile"], true);
}

/// Covers: [L1-1] a picture that already fits is not enlarged.
#[test]
fn a_picture_that_already_fits_keeps_its_size() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(100, 60));
    let picture = toast(&r)["imagePath"].as_str().unwrap().to_owned();
    assert_eq!(size_of(&r, &picture), (100, 60));
}

/// Covers: [L1-1] a task that has no pixels (a file that was dropped on the app) gets its thumbnail from its file.
#[test]
fn a_file_task_gets_its_thumbnail_from_the_file() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    // A file on disk with no pixels in the store: the task starts on the file
    let png = encode_png(&noisy(800, 400), &PngOptions::default())
        .unwrap()
        .bytes
        .unwrap();
    r.fs.seed(std::path::Path::new("/in/a.png"), &png);
    r.k.dispatch_as(
        Origin::Control,
        "tasks.start_file",
        json!({ "task": 1, "path": "/in/a.png" }),
    )
    .unwrap();
    r.pump();
    let context = toast(&r);
    let picture = context["imagePath"].as_str().unwrap();
    assert_ne!(picture, "/in/a.png");
    assert_eq!(size_of(&r, picture), (192, 96));
}

/// Covers: [L1-2] the picture the after-capture window shows is at most 1024 px; the file the menu copies stays whole.
#[test]
fn the_after_capture_window_shows_a_preview_of_at_most_1024_px_and_copies_the_whole_picture() {
    let mut r = rig(settings(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE));
    r.capture(1, noisy(2000, 1200));
    let dialog = r.task(1).payload["dialog"].clone();
    let image = &dialog["image"];
    // 1. The size the window prints is the capture's
    assert_eq!(
        (image["width"].as_u64(), image["height"].as_u64()),
        (Some(2000), Some(1200))
    );
    // 2. The picture egui loads is the small one
    let view = preview_view_of(image["path"].as_str().unwrap());
    let (w, h) = size_of(&r, &view);
    assert_eq!((w, h), (1024, 614));
    // 3. The file the preview menu copies is the whole picture
    assert_eq!(size_of(&r, image["path"].as_str().unwrap()), (2000, 1200));
}

/// Covers: [L1-2] both preview files go when the task goes.
#[test]
fn cancelling_the_window_removes_both_preview_files() {
    let mut r = rig(settings(F::SHOW_AFTER_CAPTURE_WINDOW | F::SAVE_IMAGE_TO_FILE));
    // The window opens with its two pictures on disk
    r.capture(1, solid(300, 200));
    let image = r.task(1).payload["dialog"]["image"].clone();
    let whole = image["path"].as_str().unwrap().to_owned();
    let view = preview_view_of(&whole);
    assert!(r.exists(&whole) && r.exists(&view));
    r.answer(1, json!("cancel"));
    assert!(!r.exists(&whole), "{whole}");
    assert!(!r.exists(&view), "{view}");
}

/// Covers: [L1-1] thumbnails left by an earlier run of the app (task numbers restart in every run) never take the new one: the
/// newest by age stay, not the highest by number.
#[test]
fn old_thumbnails_with_higher_task_numbers_do_not_delete_the_new_one() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    // 1. One capture shows where the thumbnails live
    r.capture(50, solid(40, 30));
    let first = toast(&r)["imagePath"].as_str().unwrap().to_owned();
    let dir = std::path::Path::new(&first).parent().unwrap().to_owned();
    // 2. Twelve thumbnails of an earlier run, with numbers above the next task's, written after the first one
    for number in 100..112 {
        r.fs.seed(&dir.join(format!("thumb-{number}.png")), b"old");
    }
    // 3. The next task has the number 1: its thumbnail is the newest file and must still be there when the toast is shown
    r.capture(1, solid(40, 30));
    let newest = r.recorded().of("notifications.show")[1]["context"]["imagePath"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        r.exists(&newest),
        "{newest} was deleted before its toast could show it"
    );
    // 4. The folder keeps only the last few thumbnails
    let kept = (0..200)
        .filter(|n| r.exists(&dir.join(format!("thumb-{n}.png")).to_string_lossy()))
        .count();
    assert!(kept <= 8, "{kept} thumbnails are kept");
}
