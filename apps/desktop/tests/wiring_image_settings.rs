//! The Image and Advanced pages of the task settings reach the capture pipeline: what the settings window writes into the
//! application document is what the next capture is encoded and saved with (FR-20, v4/03 A-1 and A-1b).
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `TaskHelpers` / `ImageData`):
//! - `$TS` `packages/core/src/features/pipeline/image-pipeline-service.ts` reads `taskSettings.imageSettings` for every image
//!   task: the format (`PNG`, `JPEG`, `GIF`, `BMP`), the JPEG quality, the thumbnail size and name, `FileExistAction`.
//!   A task takes these from the settings document, not from a test command.
//! - The settings schema fills a fresh document with `FileExistAction` = `Ask` and `ThumbnailName` = `-thumbnail`
//!   (`libs/config/src/generated.rs`, `TaskSettingsImage`), `TextTaskSaveAsFile` = true, `UseAfterCaptureTasksDuringFileUpload`
//!   = true and `TextFileExtension` = `txt` (`TaskSettingsAdvanced`).
//! - Flow `docs/flow/` pipeline: the saved file's extension follows the chosen format and the file starts with that format's
//!   signature (PNG `89 50 4E 47`, JPEG `FF D8 FF`, GIF `47 49 46`, BMP `42 4D`).
//!
//! The tests drive the real app path: `compose` (the real tasks pipeline), `settings.load`, `settings.set` as the settings
//! window sends it, the app's runtime settings hook, and real captures. Only the OS is fake (the file system is in memory).
//! They do NOT use `tasks.configure_pipeline`: that test-only command is the route that hid this bug (v4/03 §7).
//! Covers: [F-PIPE-01] [F-SET-14]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::flags::{AfterCaptureTasks, FileExistAction};
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_contracts::shared::task_list::{TaskList, TaskPhase};
use sx_feature_tasks::pipeline::upload::follow_document;
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// The captures are saved here (no dated sub-folder).
const SHOTS: &str = "/p/Screenshots";

/// The app as one run of it: the real catalog over an in-memory platform, with the app's runtime settings hook.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
}

/// A fresh install: nothing edited, the schema defaults in the document.
fn fresh() -> App {
    let fs = MemoryFileSystem::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new` (task steps run through it)
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    // The same hook `lib.rs` installs: it hands the document to the capture pipeline
    let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
    let hook = frame_hook(
        Arc::clone(&composed.pipeline),
        PathBuf::from(PERSONAL),
        http,
        Box::new(|_| {}),
    );
    let mut app = App { composed, hook, fs };
    // The first frame hands the loaded document over
    app.frame();
    app
}

/// A fresh install whose captures are named `shot_<n>` and saved straight into the screenshots folder.
fn started() -> App {
    let mut app = fresh();
    app.set(
        "DefaultTaskSettings.UploadSettings.NameFormatPattern",
        json!("shot_%i"),
    );
    app.set("SaveImageSubFolderPattern", json!(""));
    app
}

impl App {
    /// A setting of the application document, as the settings pages send it.
    fn set(&mut self, path: &str, value: Value) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application", "path": path, "value": value,
            })))
            .unwrap_or_else(|e| panic!("set {path}: {e:?}"));
        self.frame();
    }

    /// One frame of the app: the hook looks at the settings.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// The phase of a task, `None` when the list has no row for it yet.
    fn phase(&self, id: u64) -> Option<TaskPhase> {
        let view = self.composed.dispatcher.view();
        view.get::<TaskList>()?
            .rows
            .iter()
            .find(|r| r.id == TaskId(id))
            .map(|r| r.phase)
    }

    /// Pumps the app until the task is completed (10 s at most).
    fn wait_completed(&mut self, id: u64) {
        let end = Instant::now() + Duration::from_secs(10);
        // Pump until the row of the task says completed or the time runs out
        loop {
            // Done
            if self.phase(id) == Some(TaskPhase::Completed) {
                return;
            }
            assert!(
                Instant::now() < end,
                "task {id} did not complete: {:?}",
                self.phase(id)
            );
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A capture of `image` with the flags `flags`, run to its end.
    fn capture_with(&mut self, id: u64, image: RgbaImage, flags: AfterCaptureTasks) {
        self.composed.pipeline.put_image(TaskId(id), image);
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": id, "blob": 0, "afterCapture": flags.bits(),
            })))
            .expect("start the task");
        self.wait_completed(id);
        // The next frame lets the app see what the capture changed
        self.frame();
    }

    /// A small flat picture that is only saved.
    fn capture(&mut self, id: u64) {
        self.capture_with(id, flat(8, 8), AfterCaptureTasks::SAVE_IMAGE_TO_FILE);
    }

    /// The files of the screenshots folder, sorted by name.
    fn saved(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .fs
            .list(Path::new(SHOTS))
            .map(|entries| entries.into_iter().map(|e| e.name).collect())
            .unwrap_or_default();
        names.sort();
        names
    }

    /// The bytes of a saved file.
    fn bytes(&self, name: &str) -> Vec<u8> {
        self.fs
            .read(Path::new(&format!("{SHOTS}/{name}")))
            .expect("the file exists")
    }
}

/// A flat grey picture.
fn flat(width: u32, height: u32) -> RgbaImage {
    RgbaImage::new(width, height, vec![200; (width * height * 4) as usize]).unwrap()
}

/// A noisy picture: JPEG at a low quality is much smaller than at a high one (a flat picture is tiny at both).
fn noisy(width: u32, height: u32) -> RgbaImage {
    // A fixed pseudo-random sequence (an LCG), so the picture is the same on every run
    let mut seed: u32 = 12345;
    let data = (0..width * height * 4)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        })
        .collect();
    RgbaImage::new(width, height, data).unwrap()
}

/// Spec: the saved file's extension follows the format of the Image page, and its first bytes are that format's signature.
#[test]
fn the_image_format_of_the_settings_document_decides_the_saved_file() {
    let mut app = started();
    // One capture per format; each file has the extension and the signature of its format
    for (n, (format, ext, magic)) in [
        ("JPEG", "jpg", &[0xff, 0xd8, 0xff][..]),
        ("GIF", "gif", &[0x47, 0x49, 0x46][..]),
        ("BMP", "bmp", &[0x42, 0x4d][..]),
        ("PNG", "png", &[0x89, 0x50, 0x4e, 0x47][..]),
    ]
    .into_iter()
    .enumerate()
    {
        app.set("DefaultTaskSettings.ImageSettings.ImageFormat", json!(format));
        app.capture(n as u64 + 1);
        let name = app
            .saved()
            .into_iter()
            .find(|f| f.ends_with(&format!(".{ext}")))
            .unwrap_or_else(|| panic!("no .{ext} file for {format}: {:?}", app.saved()));
        assert_eq!(&app.bytes(&name)[..magic.len()], magic, "{format}: {name}");
    }
}

/// Spec: a lower JPEG quality gives a smaller file (`ImageJPEGQuality`).
#[test]
fn the_jpeg_quality_of_the_settings_document_changes_the_file_size() {
    let mut app = started();
    app.set("DefaultTaskSettings.ImageSettings.ImageFormat", json!("JPEG"));
    let mut sizes = Vec::new();
    // The low quality first, then the high one
    for (n, quality) in [10, 95].into_iter().enumerate() {
        app.set(
            "DefaultTaskSettings.ImageSettings.ImageJPEGQuality",
            json!(quality),
        );
        app.capture_with(n as u64 + 1, noisy(96, 96), AfterCaptureTasks::SAVE_IMAGE_TO_FILE);
        sizes.push(app.bytes(&format!("shot_{}.jpg", n + 1)).len());
    }
    assert!(
        sizes[0] < sizes[1],
        "quality 10 -> {} bytes, quality 95 -> {} bytes",
        sizes[0],
        sizes[1]
    );
}

/// Spec: `FileExistAction` Overwrite replaces the taken file, UniqueName keeps both.
#[test]
fn the_file_exists_action_of_the_settings_document_decides_what_a_taken_name_does() {
    let mut app = started();
    // A fixed name, so the second capture finds the first one's file
    app.set(
        "DefaultTaskSettings.UploadSettings.NameFormatPattern",
        json!("same"),
    );
    // 1. Overwrite: two captures leave one file
    app.set(
        "DefaultTaskSettings.ImageSettings.FileExistAction",
        json!("Overwrite"),
    );
    app.capture(1);
    app.capture(2);
    assert_eq!(app.saved(), ["same.png"], "Overwrite keeps one file");
    // 2. UniqueName: a third capture adds a second file beside it
    app.set(
        "DefaultTaskSettings.ImageSettings.FileExistAction",
        json!("UniqueName"),
    );
    app.capture(3);
    assert_eq!(app.saved().len(), 2, "UniqueName keeps both: {:?}", app.saved());
}

/// Spec: a thumbnail has the size and the name suffix of the Image page.
#[test]
fn the_thumbnail_size_and_name_of_the_settings_document_decide_the_thumbnail_file() {
    let mut app = started();
    app.set("DefaultTaskSettings.ImageSettings.ThumbnailWidth", json!(16));
    app.set("DefaultTaskSettings.ImageSettings.ThumbnailHeight", json!(0));
    app.set("DefaultTaskSettings.ImageSettings.ThumbnailName", json!("-small"));
    app.capture_with(
        1,
        flat(64, 64),
        AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::SAVE_THUMBNAIL_IMAGE_TO_FILE,
    );
    let names = app.saved();
    // The thumbnail is the file with the chosen suffix
    let thumb = names
        .iter()
        .find(|n| n.contains("-small"))
        .unwrap_or_else(|| panic!("no -small file in {names:?}"));
    let picture = sx_codecs::decode_image(&app.bytes(thumb), true).expect("a picture");
    assert_eq!(picture.width(), 16, "the thumbnail is as wide as ThumbnailWidth");
}

/// Spec (A-1b): a fresh install uses the schema defaults, not the pipeline's built-in ones: a taken name asks, the thumbnail
/// suffix is `-thumbnail`, text is saved as a file, and the after-capture tasks run during a file upload.
#[test]
fn a_fresh_install_uses_the_schema_defaults() {
    // Nothing is edited: the document holds the schema defaults
    let app = fresh();
    let s = app.composed.pipeline.settings();
    // Each member the pipeline reads equals the schema default of the Image and Advanced pages
    assert_eq!(s.file_exist_action, FileExistAction::Ask, "FileExistAction");
    assert_eq!(s.thumbnail_name, "-thumbnail", "ThumbnailName");
    assert!(s.text_task_save_as_file, "TextTaskSaveAsFile");
    assert!(
        s.use_after_capture_tasks_during_file_upload,
        "UseAfterCaptureTasksDuringFileUpload"
    );
    assert_eq!(s.text_file_extension, "txt", "TextFileExtension");
}

/// Spec: the Advanced page's members follow an edit of the document (the text file extension, the two switches).
#[test]
fn the_advanced_page_members_follow_an_edit_of_the_settings_document() {
    let mut app = started();
    // Edit the three members through the document, as the Advanced page does
    app.set(
        "DefaultTaskSettings.AdvancedSettings.TextFileExtension",
        json!("md"),
    );
    app.set(
        "DefaultTaskSettings.AdvancedSettings.TextTaskSaveAsFile",
        json!(false),
    );
    app.set(
        "DefaultTaskSettings.AdvancedSettings.UseAfterCaptureTasksDuringFileUpload",
        json!(false),
    );
    // The pipeline now holds the edited values
    let s = app.composed.pipeline.settings();
    assert_eq!(s.text_file_extension, "md");
    assert!(!s.text_task_save_as_file);
    assert!(!s.use_after_capture_tasks_during_file_upload);
}

/// Spec (FR-22): the effects members of the Image page follow an edit of the document: the preset list, the selected index and
/// the two switches (random pick, window after capture).
#[test]
fn the_image_effects_members_follow_an_edit_of_the_settings_document() {
    let mut app = started();
    // A fresh install ships one preset, selected, with both switches off
    let s = app.composed.pipeline.settings();
    assert_eq!(s.image_effect_presets.len(), 1);
    assert_eq!(s.selected_image_effect_preset, 0);
    assert!(!s.use_random_image_effect && !s.show_image_effects_window_after_capture);
    // Edit all four through the document, as the Image page and the effects window do
    app.set(
        "DefaultTaskSettings.ImageSettings.ImageEffectPresets",
        json!([{ "Name": "a", "Effects": [] }, { "Name": "b", "Effects": [] }]),
    );
    app.set(
        "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
        json!(1),
    );
    app.set(
        "DefaultTaskSettings.ImageSettings.UseRandomImageEffect",
        json!(true),
    );
    app.set(
        "DefaultTaskSettings.ImageSettings.ShowImageEffectsWindowAfterCapture",
        json!(true),
    );
    // The pipeline now holds the edited values
    let s = app.composed.pipeline.settings();
    let names: Vec<&str> = s
        .image_effect_presets
        .iter()
        .map(|p| p["Name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["a", "b"]);
    assert_eq!(s.selected_image_effect_preset, 1);
    assert!(s.use_random_image_effect && s.show_image_effects_window_after_capture);
}

/// Spec (FR-21, `$ORIG` `TaskHelpers.GetScreenshotsFolder`): the default task settings' screenshots folder override follows an
/// edit of the document, off at the start.
#[test]
fn the_screenshots_folder_override_of_the_default_task_settings_follows_an_edit_of_the_document() {
    let mut app = started();
    // The schema default: no override, no folder
    let s = app.composed.pipeline.settings();
    assert_eq!(
        (s.override_screenshots_folder, s.screenshots_folder.as_str()),
        (false, "")
    );
    // The two members of the General page, edited through the document
    app.set("DefaultTaskSettings.OverrideScreenshotsFolder", json!(true));
    app.set("DefaultTaskSettings.ScreenshotsFolder", json!("/pics/%y"));
    let s = app.composed.pipeline.settings();
    assert_eq!(
        (s.override_screenshots_folder, s.screenshots_folder.as_str()),
        (true, "/pics/%y")
    );
}

/// Edge case (invalid input): a member of the wrong kind, an unknown action name and a number that does not fit change nothing.
#[test]
fn a_member_with_the_wrong_kind_or_an_impossible_value_leaves_the_pipeline_alone() {
    let app = fresh();
    let pipe = &app.composed.pipeline;
    let before = pipe.settings();
    // A number as the format, an action name the schema does not have, a quality beyond `i32`, text as switches
    let bad = json!({ "DefaultTaskSettings": {
        "ImageSettings": {
            "ImageFormat": 7,
            "FileExistAction": "Bogus",
            "ImageJPEGQuality": 5_000_000_000_i64,
            "ThumbnailCheckSize": "yes",
        },
        "AdvancedSettings": { "TextTaskSaveAsFile": "no", "TextFileExtension": null },
    } });
    // The first reading of this document: every member it has is offered to the pipeline
    follow_document(pipe, None, &bad);
    assert_eq!(pipe.settings(), before, "no bad member may change the pipeline");
}

/// Edge case (boundary): 0 is a value (`ThumbnailHeight` 0 keeps the proportion), not a missing member, and 100 is the top
/// JPEG quality; both follow an edit.
#[test]
fn the_boundary_values_of_the_image_page_follow_an_edit() {
    let mut app = started();
    // A thumbnail height first, then 0 again: the edit to 0 must reach the pipeline
    app.set("DefaultTaskSettings.ImageSettings.ThumbnailHeight", json!(90));
    assert_eq!(app.composed.pipeline.settings().thumbnail_height, 90);
    app.set("DefaultTaskSettings.ImageSettings.ThumbnailHeight", json!(0));
    assert_eq!(app.composed.pipeline.settings().thumbnail_height, 0);
    // The top JPEG quality
    app.set("DefaultTaskSettings.ImageSettings.ImageJPEGQuality", json!(100));
    assert_eq!(app.composed.pipeline.settings().jpeg_quality, 100);
}

/// Covers: [F-PIPE-01] [F-SET-14] FR-70 (v4/03 A-1c): the four format options of the Image page reach the encoder: BMP bit
/// depth, GIF quality, PNG filter and JPEG subsampling.
/// Spec: `$TS` `packages/core/src/features/pipeline/encoding.ts:33-38` passes `imageBMPBitDepth`, `imageGIFQuality`,
/// `imagePNGFilter` and `imageJPEGSubsampling` to the encoders; the Image page shows each only for its format.
///
/// A saved file of `format` (extension `ext`) taken after the document says `member` = `value`.
fn saved_with(app: &mut App, n: u64, format: &str, ext: &str, member: &str, value: Value) -> Vec<u8> {
    app.set("DefaultTaskSettings.ImageSettings.ImageFormat", json!(format));
    app.set(&format!("DefaultTaskSettings.ImageSettings.{member}"), value);
    app.capture_with(n, noisy(64, 64), AfterCaptureTasks::SAVE_IMAGE_TO_FILE);
    app.bytes(&format!("shot_{n}.{ext}"))
}

/// Spec: BMP `Bit32` writes 32 bits per pixel and `Bit24` 24 (the bits-per-pixel field of the info header, bytes 28..30).
#[test]
fn the_bmp_bit_depth_of_the_settings_document_decides_the_bits_per_pixel() {
    let mut app = started();
    // The bits-per-pixel field of the BMP info header
    let bits = |bytes: &[u8]| u16::from_le_bytes([bytes[28], bytes[29]]);
    let thirty_two = saved_with(&mut app, 1, "BMP", "bmp", "ImageBMPBitDepth", json!("Bit32"));
    let twenty_four = saved_with(&mut app, 2, "BMP", "bmp", "ImageBMPBitDepth", json!("Bit24"));
    assert_eq!((bits(&thirty_two), bits(&twenty_four)), (32, 24));
}

/// Spec: GIF quality `Grayscale` writes grey pixels only (R = G = B), `Adaptive` keeps the colours of a coloured picture.
#[test]
fn the_gif_quality_of_the_settings_document_decides_the_colours() {
    let mut app = started();
    // The decoded picture's pixels: is every one grey?
    let all_grey = |bytes: &[u8]| {
        // The pixels are RGBA, four bytes each
        let image = sx_codecs::decode_image(bytes, true).unwrap();
        image
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| p[0] == p[1] && p[1] == p[2])
    };
    let grey = saved_with(&mut app, 1, "GIF", "gif", "ImageGIFQuality", json!("Grayscale"));
    let adaptive = saved_with(&mut app, 2, "GIF", "gif", "ImageGIFQuality", json!("Adaptive"));
    // Every grey pixel has equal channels; the adaptive picture of noisy colours does not
    assert!(all_grey(&grey), "Grayscale left colours in the file");
    assert!(!all_grey(&adaptive), "Adaptive lost the colours");
}

/// Spec: a PNG filter other than the default changes the encoded bytes (`None` and `Paeth` give different files).
#[test]
fn the_png_filter_of_the_settings_document_changes_the_encoded_file() {
    let mut app = started();
    let none = saved_with(&mut app, 1, "PNG", "png", "ImagePNGFilter", json!("None"));
    let paeth = saved_with(&mut app, 2, "PNG", "png", "ImagePNGFilter", json!("Paeth"));
    assert_ne!(none, paeth, "the filter did not reach the encoder");
}

/// Spec: JPEG subsampling 4:4:4 keeps the colour planes whole, so its file is larger than 4:2:0 for a coloured picture.
#[test]
fn the_jpeg_subsampling_of_the_settings_document_changes_the_file_size() {
    let mut app = started();
    let small = saved_with(
        &mut app,
        1,
        "JPEG",
        "jpg",
        "ImageJPEGSubsampling",
        json!("Downsample420"),
    );
    let large = saved_with(
        &mut app,
        2,
        "JPEG",
        "jpg",
        "ImageJPEGSubsampling",
        json!("Downsample444"),
    );
    assert!(
        small.len() < large.len(),
        "4:2:0 {} bytes, 4:4:4 {} bytes",
        small.len(),
        large.len()
    );
}

/// Edge case (invalid): a filter or subsampling of the wrong kind, and a bit depth that is not a name, change nothing.
#[test]
fn a_format_option_of_the_wrong_kind_leaves_the_pipeline_alone() {
    let app = fresh();
    let pipe = &app.composed.pipeline;
    let before = pipe.settings();
    // Lists and switches are no stored enum; numbers are no depth name
    let bad = json!({ "DefaultTaskSettings": { "ImageSettings": {
        "ImagePNGFilter": [1, 2], "ImageJPEGSubsampling": true, "ImageGIFQuality": 3, "ImageBMPBitDepth": null,
    } } });
    follow_document(pipe, None, &bad);
    assert_eq!(pipe.settings(), before, "no bad member may change the pipeline");
}
