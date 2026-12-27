//! The image steps of the pipeline (R4-07): encode, save, thumbnail, persist-before-risk, recovery. Ported from:
//! `$TS packages/core/test/services/image-pipeline-service.test.ts` and `image-task-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{noisy, rig, rig_on_clipboard, settings, solid};
use proptest::prelude::*;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use sx_contracts::flags::{AfterCaptureTasks as F, FileExistAction};
use sx_contracts::image::EncodedImage;
use sx_feature_tasks::pipeline::plan_image_steps;
use sx_feature_tasks::policy::is_risky;
use sx_feature_tasks::{AwaitKind, FailKind, TaskState};
use sx_platform::clipboard::{Clipboard, ClipboardKind};
use sx_platform::error::PlatformResult;
use sx_platform::fake::RecordingClipboard;

/// A PNG signature.
const PNG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// Covers: [F-PIPE-04] [F-PIPE-05]
#[test]
fn save_encodes_png_writes_the_file_and_completes() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(8, 8));
    let t = r.task(1);
    assert_eq!(t.state, TaskState::Completed);
    // The file is where the task says and holds a PNG.
    assert_eq!(t.file_path.as_deref(), Some("/shots/shot.png"));
    assert_eq!(r.file("/shots/shot.png")[..8], PNG);
    assert_eq!(t.file_name, "shot.png");
}

/// Covers: [F-PIPE-03] [F-PIPE-06]
#[test]
fn a_png_over_the_auto_jpeg_limit_becomes_a_jpeg_file() {
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.auto_use_jpeg = true;
    s.auto_use_jpeg_size = 1;
    let mut r = rig(s);
    r.capture(1, noisy(48, 48));
    let t = r.task(1);
    // The name takes the extension of the final format; the bytes are a JPEG.
    assert_eq!(t.file_path.as_deref(), Some("/shots/shot.jpg"));
    assert_eq!(r.file("/shots/shot.jpg")[..2], [0xFF, 0xD8]);
    assert!(!r.exists("/shots/shot.png"));
}

/// Covers: [F-PIPE-03]
#[test]
fn the_quality_search_gives_a_jpeg_that_fits_or_the_lowest_quality() {
    let mut fixed = settings(F::SAVE_IMAGE_TO_FILE);
    fixed.auto_use_jpeg = true;
    fixed.auto_use_jpeg_size = 1;
    let mut searched = fixed.clone();
    searched.auto_jpeg_quality = true;
    let mut a = rig(fixed);
    let mut b = rig(searched);
    a.capture(1, noisy(48, 48));
    b.capture(1, noisy(48, 48));
    // Both are JPEGs; the searched one is never larger than the fixed-quality one.
    let (fa, fb) = (a.file("/shots/shot.jpg"), b.file("/shots/shot.jpg"));
    assert_eq!(fa[..2], [0xFF, 0xD8]);
    assert!(fb.len() <= fa.len());
}

/// Covers: [F-PIPE-07]
#[test]
fn auto_jpeg_off_keeps_a_big_png() {
    // The size limit is tiny but the switch is off.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.auto_use_jpeg = false;
    s.auto_use_jpeg_size = 1;
    let mut r = rig(s);
    r.capture(1, noisy(48, 48));
    // The file stays a PNG.
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot.png"));
}

/// Covers: [F-PIPE-08]
#[test]
fn a_taken_name_gets_a_counter_with_unique_name() {
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.file_exist_action = FileExistAction::UniqueName;
    let mut r = rig(s);
    r.fs.seed(std::path::Path::new("/shots/shot.png"), b"old");
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot (2).png"));
    // The older file is untouched.
    assert_eq!(r.file("/shots/shot.png"), b"old");
}

/// Covers: [F-PIPE-08]
#[test]
fn overwrite_replaces_and_cancel_skips_the_save() {
    // Overwrite: an old file is replaced by the PNG.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.file_exist_action = FileExistAction::Overwrite;
    let mut r = rig(s.clone());
    r.fs.seed(std::path::Path::new("/shots/shot.png"), b"old");
    r.capture(1, solid(4, 4));
    assert_eq!(r.file("/shots/shot.png")[..8], PNG);
    // Cancel: the old file stays, the task still completes without a file.
    s.file_exist_action = FileExistAction::Cancel;
    let mut c = rig(s);
    c.fs.seed(std::path::Path::new("/shots/shot.png"), b"old");
    c.capture(1, solid(4, 4));
    // The old bytes are untouched.
    assert_eq!(c.file("/shots/shot.png"), b"old");
    assert_eq!(c.task(1).state, TaskState::Completed);
    assert_eq!(c.task(1).file_path, None);
}

/// Covers: [F-PIPE-08]
#[test]
fn ask_pauses_for_the_file_exists_window_and_obeys_the_answer() {
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.file_exist_action = FileExistAction::Ask;
    let mut r = rig(s);
    r.fs.seed(std::path::Path::new("/shots/shot.png"), b"old");
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::FileExists));
    // Nothing was written yet.
    assert_eq!(r.file("/shots/shot.png"), b"old");
    r.answer(1, json!({ "choice": "overwrite" }));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.file("/shots/shot.png")[..8], PNG);
}

/// Covers: [F-PIPE-09]
#[test]
fn save_with_dialog_writes_the_chosen_path_and_a_cancel_skips_it() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE_WITH_DIALOG));
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::SavePath));
    r.answer(1, json!({ "path": "/chosen/mine.png" }));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/chosen/mine.png"));
    assert_eq!(r.file("/chosen/mine.png")[..8], PNG);
    // A cancelled dialog skips the save and the task goes on.
    let mut c = rig(settings(F::SAVE_IMAGE_TO_FILE_WITH_DIALOG));
    c.capture(1, solid(4, 4));
    c.answer(1, json!("reject"));
    assert_eq!(c.task(1).state, TaskState::Completed);
    assert_eq!(c.task(1).file_path, None);
}

/// Covers: [F-PIPE-10] [F-PIPE-11]
#[test]
fn the_thumbnail_is_a_jpeg_next_to_the_file_and_small_images_get_none() {
    // An 8 px wide thumbnail box that only applies to bigger pictures.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE | F::SAVE_THUMBNAIL_IMAGE_TO_FILE);
    s.thumbnail_width = 8;
    s.thumbnail_height = 0;
    s.thumbnail_name = "_th".to_owned();
    s.thumbnail_check_size = true;
    let mut r = rig(s);
    r.capture(1, solid(32, 32));
    // The thumbnail is a JPEG beside the saved file.
    let thumb = r.task(1).result.thumbnail_path.clone().unwrap();
    assert!(thumb.starts_with("/shots/") && thumb.ends_with(".jpg"), "{thumb}");
    assert_eq!(r.file(&thumb)[..2], [0xFF, 0xD8]);
    // Smaller than the thumbnail box: none is made and nothing fails.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE | F::SAVE_THUMBNAIL_IMAGE_TO_FILE);
    s.thumbnail_width = 64;
    s.thumbnail_height = 64;
    s.thumbnail_name = "_th".to_owned();
    s.thumbnail_check_size = true;
    let mut small = rig(s);
    small.capture(1, solid(8, 8));
    // The task completes without a thumbnail.
    assert_eq!(small.task(1).state, TaskState::Completed);
    assert_eq!(small.task(1).result.thumbnail_path, None);
}

/// Covers: [F-PIPE-12] [FS-06-01]
#[test]
fn a_risky_flag_persists_the_capture_into_the_recovery_folder_first() {
    // OCR leaves the capture's safe path; no hook is installed, the step is skipped and the task completes.
    let mut r = rig(settings(F::DO_OCR));
    r.capture(1, solid(4, 4));
    let t = r.task(1);
    assert!(t.persisted);
    let name = t.recovery_name.clone().unwrap();
    assert_eq!(r.file(&format!("/recovery/{name}"))[..8], PNG);
}

/// Covers: [F-PIPE-12] [FS-06-02]
#[test]
fn a_failing_program_never_loses_the_capture() {
    let mut r = rig(settings(F::PERFORM_ACTIONS));
    let mut s = settings(F::PERFORM_ACTIONS | F::SAVE_IMAGE_TO_FILE);
    s.has_active_actions = true;
    r.pipe.configure(s);
    *r.hooks.fail_actions.lock().unwrap() = true;
    r.capture(1, solid(4, 4));
    let t = r.task(1);
    // The action failed, but the saved file exists and the task did not report success.
    assert_eq!(t.state, TaskState::Failed(FailKind::Step));
    assert!(r.exists("/shots/shot.png"));
}

/// Covers: [FS-06-03]
#[test]
fn a_full_disk_fails_the_save_and_a_retry_succeeds_with_the_same_pixels() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.fs.set_failing(true);
    r.capture(1, solid(4, 4));
    // The save failed: no half-written file, no panic, the task is failed and listed.
    assert!(matches!(r.task(1).state, TaskState::Failed(FailKind::Step)));
    assert!(!r.exists("/shots/shot.png"));
    // The disk works again: retrying finishes from the pixels still held.
    r.fs.set_failing(false);
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.retry",
        json!({ "task": 1 }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.file("/shots/shot.png")[..8], PNG);
}

/// Covers: [FS-06-04]
#[test]
fn a_capture_without_pixels_fails_cleanly() {
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    // No pixels were stored for this task: the step fails with a plain error, never a panic.
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.start_image",
        json!({ "task": 9, "blob": 0 }),
    )
    .unwrap();
    r.pump();
    assert!(matches!(r.task(9).state, TaskState::Failed(FailKind::Step)));
}

/// Covers: [F-PIPE-13]
#[test]
fn copy_image_puts_a_png_on_the_clipboard_and_pin_runs_its_hook() {
    use sx_platform::clipboard::Clipboard;
    // Both flags are on.
    let mut r = rig(settings(F::COPY_IMAGE_TO_CLIPBOARD | F::PIN_TO_SCREEN));
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::Completed);
    // The clipboard got a PNG.
    let image = r.clipboard.read_image().unwrap().unwrap();
    assert_eq!(image.bytes[..8], PNG);
    // The pin hook ran once.
    assert_eq!(*r.hooks.calls.lock().unwrap(), ["pin"]);
}

/// A clipboard that takes pixels, as the one of Linux and Windows; the rest goes to the recording clipboard.
struct PixelClipboard {
    inner: RecordingClipboard,
    /// Width, height and bytes of each picture given as pixels.
    pixels: Mutex<Vec<(u32, u32, Vec<u8>)>>,
}

impl Clipboard for PixelClipboard {
    fn takes_pixels(&self) -> bool {
        true
    }
    fn write_pixels(&self, width: u32, height: u32, rgba: &[u8]) -> PlatformResult<()> {
        self.pixels.lock().unwrap().push((width, height, rgba.to_vec()));
        Ok(())
    }
    fn supports(&self) -> Vec<ClipboardKind> {
        self.inner.supports()
    }
    fn read_text(&self) -> PlatformResult<Option<String>> {
        self.inner.read_text()
    }
    fn write_text(&self, text: &str) -> PlatformResult<()> {
        self.inner.write_text(text)
    }
    fn read_image(&self) -> PlatformResult<Option<EncodedImage>> {
        self.inner.read_image()
    }
    fn write_image(&self, png: &[u8]) -> PlatformResult<()> {
        self.inner.write_image(png)
    }
    fn read_files(&self) -> PlatformResult<Vec<PathBuf>> {
        self.inner.read_files()
    }
    fn write_files(&self, paths: &[PathBuf]) -> PlatformResult<()> {
        self.inner.write_files(paths)
    }
    fn read_html(&self) -> PlatformResult<Option<String>> {
        self.inner.read_html()
    }
    fn write_html(&self, html: &str) -> PlatformResult<()> {
        self.inner.write_html(html)
    }
    fn clear(&self) -> PlatformResult<()> {
        Clipboard::clear(&self.inner)
    }
}

/// Covers: [F-PIPE-13] (PLAN-001 R3) no PNG is made for a clipboard that wants pixels; the pixels are the captured ones.
#[test]
fn copy_image_hands_pixels_to_a_clipboard_that_takes_them() {
    let taker = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&taker);
    let mut r = rig_on_clipboard(
        settings(F::COPY_IMAGE_TO_CLIPBOARD),
        |_| {},
        |builder| builder,
        move |inner| {
            let clipboard = Arc::new(PixelClipboard {
                inner,
                pixels: Mutex::default(),
            });
            *slot.lock().unwrap() = Some(Arc::clone(&clipboard));
            clipboard
        },
    );
    // Every pixel differs, so a wrong order or size shows
    let picture = noisy(4, 4);
    let expected = (4, 4, picture.data().to_vec());
    r.capture(1, picture);
    assert_eq!(r.task(1).state, TaskState::Completed);
    let clipboard = taker.lock().unwrap().take().unwrap();
    assert_eq!(*clipboard.pixels.lock().unwrap(), [expected]);
    // `write_image` was never called
    assert_eq!(r.clipboard.writes(), []);
}

/// Covers: [F-PIPE-14]
#[test]
fn a_missing_hook_skips_the_step_and_the_task_completes() {
    // Printing has no hook in the rig: skipped, not failed.
    let mut r = rig(settings(F::SEND_IMAGE_TO_PRINTER));
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::Completed);
}

/// Covers: [F-PIPE-15]
#[test]
fn effects_that_leave_nothing_stop_the_task_quietly() {
    // The effects hook answers with nothing.
    let mut r = rig(settings(F::ADD_IMAGE_EFFECTS | F::SAVE_IMAGE_TO_FILE));
    *r.hooks.empty_effects.lock().unwrap() = true;
    r.capture(1, solid(4, 4));
    // The task stops before saving.
    assert_eq!(r.task(1).state, TaskState::Stopped);
    assert!(!r.exists("/shots/shot.png"));
}

/// Covers: [F-PIPE-16]
#[test]
fn annotate_persists_first_then_saves_the_edited_picture() {
    let mut r = rig(settings(F::ANNOTATE_IMAGE | F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::AwaitingUser(AwaitKind::Editor));
    // Before the editor opened the capture was already on the disk.
    assert!(r.task(1).persisted);
    // The editor hands back a bigger picture.
    r.pipe.put_edited(sx_contracts::ids::TaskId(1), solid(6, 6));
    r.answer(1, json!("accept"));
    let t = r.task(1);
    assert_eq!(t.state, TaskState::Completed);
    let saved = sx_codecs::decode_image(&r.file("/shots/shot.png"), false).unwrap();
    assert_eq!((saved.width(), saved.height()), (6, 6));
}

/// Covers: [F-PIPE-16]
#[test]
fn closing_the_editor_stops_the_task_but_keeps_the_recovery_copy() {
    // The task waits in the editor; the user closes it.
    let mut r = rig(settings(F::ANNOTATE_IMAGE | F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(4, 4));
    r.answer(1, json!("cancel"));
    let t = r.task(1);
    // Stopped, but the capture is still on the disk.
    assert_eq!(t.state, TaskState::Stopped);
    assert!(r.exists(&format!("/recovery/{}", t.recovery_name.unwrap())));
}

/// Covers: [F-PIPE-12]
#[test]
fn no_flag_set_plans_a_risky_step_before_the_capture_is_on_the_disk() {
    // I16 over a few hand-picked sets.
    for flags in [
        F::DO_OCR,
        F::ANNOTATE_IMAGE,
        F::UPLOAD_IMAGE_TO_HOST | F::COPY_IMAGE_TO_CLIPBOARD,
    ] {
        let steps = plan_image_steps(flags, true);
        assert_safe(&steps);
    }
}

/// Every risky step comes after a saving step.
fn assert_safe(steps: &[sx_feature_tasks::StepSpec]) {
    let mut saved = false;
    // Walk the plan in order.
    for step in steps {
        // A risky step must find the capture saved already.
        if is_risky(&step.kind) {
            assert!(saved, "{} before any save in {steps:?}", step.kind);
        }
        // A saving step makes the later risky steps safe.
        if ["save-file", "save-with-dialog", "persist-recovery"].contains(&step.kind.as_str()) {
            saved = true;
        }
    }
}

proptest! {
    /// Covers: [FS-06-05]
    #[test]
    fn i16_holds_for_any_flag_set(bits in 0u32..(1 << 22), actions in any::<bool>()) {
        let flags = F::from_bits_truncate(bits);
        assert_safe(&plan_image_steps(flags, actions));
    }
}

/// Covers: [F-PIPE-28][FS-06-06] the sub-folder pattern names the folder under the screenshots root
#[test]
fn the_sub_folder_pattern_names_the_folder_under_the_save_root() {
    // 1. A fixed pattern becomes a folder below the root
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.save_sub_folder_pattern = "daily".to_owned();
    let mut r = rig(s);
    r.capture(1, solid(8, 8));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/daily/shot.png"));
    // 2. An empty pattern keeps the root
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    r.capture(1, solid(8, 8));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/shot.png"));
    // 3. A date token is expanded, never kept literally
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.save_sub_folder_pattern = "%y".to_owned();
    let mut r = rig(s);
    r.capture(1, solid(8, 8));
    let path = r.task(1).file_path.unwrap_or_default();
    assert!(
        path.starts_with("/shots/") && path.ends_with("/shot.png") && !path.contains('%'),
        "{path}"
    );
}

/// Covers: [F-RGN-21][FS-05-10] a window capture takes the window pattern with the process name; a region keeps the plain pattern
#[test]
fn a_captured_window_names_the_file_with_the_window_pattern() {
    let mut cfg = settings(F::SAVE_IMAGE_TO_FILE);
    cfg.name_pattern_active_window = "win-%pn".to_owned();
    let mut r = rig(cfg);
    // 1. A picture that knows its window uses the window pattern
    r.pipe.put_image(sx_contracts::ids::TaskId(1), solid(8, 8));
    r.pipe.put_window(
        sx_contracts::ids::TaskId(1),
        Some("Notes - Editor".to_owned()),
        Some("notes".to_owned()),
    );
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.start_image",
        json!({ "task": 1, "blob": 0 }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.task(1).file_name, "win-notes.png");
    // 2. A picture without a window keeps the plain pattern
    r.capture(2, solid(8, 8));
    assert_eq!(r.task(2).file_name, "shot.png");
}

/// Covers: [F-PIPE-12] [FS-06-02]
#[test]
fn a_failed_save_keeps_a_recovery_copy() {
    // Regression: a save that failed left the capture only in memory, so quitting lost it.
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE));
    // A file sits where the save folder should be: only saving fails, the recovery folder stays writable.
    r.fs.seed(std::path::Path::new("/shots"), b"not a folder");
    r.capture(1, solid(4, 4));
    let t = r.task(1);
    // The failure is still reported, and the capture is on the disk.
    assert_eq!(t.state, TaskState::Failed(FailKind::Step));
    assert!(t.persisted);
    let copy = format!("/recovery/{}", t.recovery_name.unwrap());
    assert_eq!(r.file(&copy)[..8], PNG);
    // A retry that fails again keeps the first copy instead of writing another one (the marker would be overwritten).
    r.fs.seed(std::path::Path::new(&copy), b"first copy");
    r.k.dispatch_as(
        sx_contracts::origin::Origin::Control,
        "tasks.retry",
        json!({ "task": 1 }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.task(1).state, TaskState::Failed(FailKind::Step));
    assert_eq!(r.file(&copy), b"first copy");
}

/// Covers: [F-PIPE-09] [F-PIPE-12]
#[test]
fn a_failed_save_as_keeps_a_recovery_copy() {
    // Regression: the chosen path could not be written and nothing else held the capture.
    let mut r = rig(settings(F::SAVE_IMAGE_TO_FILE_WITH_DIALOG));
    r.fs.seed(std::path::Path::new("/chosen"), b"not a folder");
    r.capture(1, solid(4, 4));
    r.answer(1, json!({ "path": "/chosen/mine.png" }));
    let t = r.task(1);
    assert_eq!(t.state, TaskState::Failed(FailKind::Step));
    assert_eq!(
        r.file(&format!("/recovery/{}", t.recovery_name.unwrap()))[..8],
        PNG
    );
}

/// Covers: [F-PIPE-08]
#[test]
fn a_skipped_save_with_nothing_risky_after_it_leaves_no_recovery_copy() {
    // The user declined the save and nothing else needs the capture: no file appears anywhere.
    let mut s = settings(F::SAVE_IMAGE_TO_FILE);
    s.file_exist_action = FileExistAction::Cancel;
    let mut r = rig(s);
    r.fs.seed(std::path::Path::new("/shots/shot.png"), b"old");
    r.capture(1, solid(4, 4));
    assert_eq!(r.task(1).state, TaskState::Completed);
    assert_eq!(r.task(1).recovery_name, None);
}
