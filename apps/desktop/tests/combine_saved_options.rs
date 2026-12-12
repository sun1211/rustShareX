//! The task menu's "Combine horizontally / vertically" joins the pictures with the saved image combiner options of the
//! default task settings (`DefaultTaskSettings.ToolsSettings.ImageCombinerOptions`), not with fixed defaults (BUG-15).
//!
//! Bug: the actions `combine-horizontal` and `combine-vertical` of `tasks.action` used `CombinerOptions::default()`, so the
//! space between the pictures, the alignment, the wrap and the background fill the user saved were ignored.
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `TaskHelpers.CombineImages`):
//! - Original `ShareX/TaskHelpers.cs:1098-1112` `CombineImages(imageFiles, orientation, taskSettings)`: the orientation is the
//!   one of the menu entry; the alignment, the space, the wrap and the auto-fill come from
//!   `taskSettings.ToolsSettings.ImageCombinerOptions` of the default task settings; the combined picture runs as an image
//!   task. (`UploadInfoManager.cs:494-506` calls it with `ImageOrientation.Horizontal` / `.Vertical`, only with two or more
//!   picture files selected.) The combiner window edits the same object (`TaskHelpers.cs:1030-1042` `OpenImageCombiner`).
//! - `$TS` `apps/desktop/src/main/index.ts:545-548` `combineImages(paths, orientation)`: `const options =
//!   services.settings.getApplication().defaultTaskSettings.toolsSettings?.imageCombinerOptions ?? createImageCombinerOptions();`
//!   then `imageToolsService.combine({ tool: "combine", options: { ...options, orientation } }, paths)`: the saved options
//!   first, the orientation of the action over them, the defaults only when nothing is saved. (The e2e
//!   `apps/desktop/e2e/image-tools.test.ts:270-310` pins where the options live: `defaultTaskSettings.toolsSettings.imageCombinerOptions`.)
//! - The option defaults (`libs/config` `ImageCombinerOptions`): `Vertical`, `LeftOrTop`, `Space` 0, `WrapAfter` 0, `AutoFillBackground` true.
//! - The layout (`SkiaImageHelpers.CombineImages`, `libs/tools-image` `plan_combine`): the pictures follow each other along the
//!   orientation with `Space` pixels between; across it they sit at the start (`LeftOrTop`) or the end (`RightOrBottom`) of
//!   the row or column, whose size is the largest picture; the canvas is filled with the bottom-right pixel of the first picture.
//!
//! Real: `compose()`, the real settings commands, the real `tasks.action` and the image task it starts. Faked, at the OS
//! boundary only: the file system (in memory).
//!
//! Covers: [F-TASK-29] [FS-19-04]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, compose};
use sharex_desktop::runtime_settings::frame_hook;
use sharex_desktop::upload_host::ProxiedHttp;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::ids::TaskId;
use sx_contracts::origin::Origin;
use sx_feature_tasks::{TaskRecord, TaskState, TasksState};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{CommandError, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore, RecordingClipboard};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;

/// The personal folder of the fake machine.
const PERSONAL: &str = "/root/personal";
/// A red picture colour.
const RED: [u8; 4] = [220, 20, 20, 255];
/// A green picture colour.
const GREEN: [u8; 4] = [10, 200, 30, 255];
/// A blue picture colour.
const BLUE: [u8; 4] = [20, 40, 230, 255];

/// Decodes a PNG into its size and RGBA bytes; `None` when the bytes are no PNG.
fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut reader = png::Decoder::new(bytes).read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).ok()?;
    buffer.truncate(info.buffer_size());
    // The encoder writes RGB for an opaque picture and RGBA otherwise; both are read as RGBA
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        // Other colour types are not what the encoder writes
        png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha | png::ColorType::Indexed => return None,
    };
    Some((info.width, info.height, rgba))
}

/// The pixel `(x, y)` of a decoded picture.
fn pixel(picture: &(u32, u32, Vec<u8>), x: u32, y: u32) -> [u8; 4] {
    let at = ((y * picture.0 + x) * 4) as usize;
    [
        picture.2[at],
        picture.2[at + 1],
        picture.2[at + 2],
        picture.2[at + 3],
    ]
}

/// A `w` x `h` picture of one colour.
fn solid(w: u32, h: u32, colour: [u8; 4]) -> RgbaImage {
    RgbaImage::new(w, h, colour.repeat((w * h) as usize)).unwrap()
}

/// The composed app on fakes, the way `main` builds it.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
}

impl App {
    /// Starts the app: compose, load the settings documents, install the runtime settings hook, run one frame.
    fn start() -> Self {
        let fs = MemoryFileSystem::new();
        let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/root")));
        // The settings save splits secrets off first, so a secret store must exist
        platform.secure_store = Arc::new(MemorySecureStore::new());
        // The default after-capture tasks copy the picture to the clipboard, so the task needs one that takes it
        platform.clipboard = Arc::new(RecordingClipboard::new());
        let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
        // The runtime the shell attaches in `Shell::new`: task steps, jobs and effects run through it
        let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
            .expect("start the runtime");
        composed.dispatcher.attach_runtime(runtime);
        composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load the settings");
        // The same hook `lib.rs` installs: it hands the settings document to the capture pipeline
        let http = Arc::new(ProxiedHttp::new(Arc::clone(&composed.platform.http)));
        let hook = frame_hook(
            Arc::clone(&composed.pipeline),
            PathBuf::from(PERSONAL),
            http,
            Box::new(|_| {}),
        );
        let mut app = Self { composed, hook, fs };
        app.frame();
        app
    }

    /// One frame of the app: the hook looks at the settings.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// Runs what the app has queued until nothing runs: effects, job completions, timers.
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(20);
        // Each pass handles what has arrived; handled commands may start more work
        loop {
            // Effects run on one worker; once it answered, their completions are in the inbox
            if let Some(runtime) = self.composed.dispatcher.runtime() {
                runtime.effects.flush();
            }
            // New commands ran: their jobs and effects may need another pass
            if !self.composed.dispatcher.pump(256).is_empty() {
                continue;
            }
            let running = self
                .composed
                .dispatcher
                .runtime()
                .map_or(0, |runtime| runtime.jobs.running_count());
            // Nothing arrived and nothing runs: settled
            if running == 0 {
                break;
            }
            assert!(Instant::now() < deadline, "{running} jobs did not finish");
            // A job is still on its pool: wait a moment for its completion
            std::thread::sleep(Duration::from_millis(1));
        }
        self.frame();
    }

    /// Runs a command as the UI sends it and settles; returns the output or the error.
    fn run(&mut self, id: &str, params: Value) -> Result<Value, CommandError> {
        let done = self
            .composed
            .dispatcher
            .dispatch(Request::new(id, Origin::Ui).params(params))
            .map(|d| d.output);
        self.settle();
        done
    }

    /// Saves one option of the image combiner in the default task settings, as the settings pages send it.
    fn save_option(&mut self, name: &str, value: Value) {
        self.run(
            "settings.set",
            json!({
                "section": "application",
                "path": format!("DefaultTaskSettings.ToolsSettings.ImageCombinerOptions.{name}"),
                "value": value.clone(),
            }),
        )
        .unwrap_or_else(|e| panic!("saving {name} failed: {e:?}"));
        // The precondition of every test below: the option is in the application document, where `$TS` reads it
        let view = self.composed.dispatcher.view();
        let docs = view
            .get::<sx_feature_settings::SettingsDocs>()
            .expect("the settings are loaded");
        // Down to the combiner's options: each level is an object
        let options = docs
            .application
            .as_object()
            .and_then(|o| o.get("DefaultTaskSettings"))
            .and_then(|v| v.as_object())
            .and_then(|o| o.get("ToolsSettings"))
            .and_then(|v| v.as_object())
            .and_then(|o| o.get("ImageCombinerOptions"))
            .and_then(|v| v.as_object());
        let leaf = options.and_then(|o| o.get(name));
        // The option as text or as number, whichever it is
        let stored = (leaf.and_then(|v| v.as_str()), leaf.and_then(|v| v.as_f64()));
        assert_eq!(
            stored,
            (value.as_str(), value.as_f64()),
            "the option {name} is not in the settings document"
        );
    }

    /// A capture of the picture that is saved to a file; returns the task id.
    fn image_task(&mut self, id: u64, picture: RgbaImage) -> u64 {
        self.composed.pipeline.put_image(TaskId(id), picture);
        self.run(
            "tasks.start_image",
            json!({ "task": id, "blob": 0, "afterCapture": AfterCaptureTasks::SAVE_IMAGE_TO_FILE.bits() }),
        )
        .expect("start the capture");
        id
    }

    /// Every record of the queue.
    fn records(&self) -> Vec<TaskRecord> {
        let view = self.composed.dispatcher.view();
        view.get::<TasksState>()
            .map(|s| s.queue.records.clone())
            .unwrap_or_default()
    }

    /// `tasks.action` on `ids` as the main window sends it, then the picture the new task saved: size and RGBA.
    /// Panics with what was found when the action did not make exactly one finished task with a PNG.
    fn combined(&mut self, action: &str, ids: &[u64]) -> (u32, u32, Vec<u8>) {
        let before = self.records().len();
        let answer = self
            .run("tasks.action", json!({ "action": action, "ids": ids }))
            .unwrap_or_else(|e| panic!("tasks.action {action} failed: {e:?}"));
        // The action ran
        assert_eq!(answer["done"], json!(true), "{action} answered {answer}");
        let records = self.records();
        // Exactly one task was added: the combined picture
        let added: Vec<&TaskRecord> = records.iter().filter(|r| !ids.contains(&r.id.0)).collect();
        assert_eq!(
            (added.len(), records.len()),
            (1, before + 1),
            "{action} added {} tasks",
            added.len()
        );
        let task = added[0];
        // The new task finished and saved the combined picture
        assert_eq!(
            task.state,
            TaskState::Completed,
            "{action}: the new task is {:?}",
            task.state
        );
        let file = task.file_path.clone().expect("the new task has a file");
        let bytes = self.fs.read(Path::new(&file)).expect("the saved file exists");
        decode_png(&bytes).expect("the saved file is a PNG")
    }
}

/// Covers: [F-TASK-29] [FS-19-04]
/// Control (green today, proves the rig and the defaults): with no saved option the pictures follow each other with no space,
/// in the orientation of the action. Red (task 1) and blue (task 2) of 6 x 4 pixels, selection [red, blue].
#[test]
fn control_without_saved_options_the_combine_uses_the_defaults() {
    // (action, size of the combined picture, the pixel inside the first picture, the pixel inside the second)
    let rows = [
        ("combine-horizontal", (12, 4), (1, 1), (7, 1)),
        ("combine-vertical", (6, 8), (1, 1), (1, 5)),
    ];
    // One fresh app per orientation
    for (action, size, first_at, second_at) in rows {
        let mut app = App::start();
        let red = app.image_task(1, solid(6, 4, RED));
        let blue = app.image_task(2, solid(6, 4, BLUE));
        let picture = app.combined(action, &[red, blue]);
        // The size is the sum along the orientation, the first picture first
        assert_eq!((picture.0, picture.1), size, "{action}: size");
        assert_eq!(
            (
                pixel(&picture, first_at.0, first_at.1),
                pixel(&picture, second_at.0, second_at.1)
            ),
            (RED, BLUE),
            "{action}: pixels"
        );
    }
}

/// Covers: [F-TASK-29] [FS-19-04]
/// Bug (BUG-15): a saved `Space` of 3 pixels was ignored. Spec (`TaskHelpers.cs:1098-1112`, `index.ts:545-548`): the pictures
/// are 3 pixels apart, and the gap shows the background fill (the first picture's bottom-right pixel, red). The orientation is
/// the action's, never the saved one: for the vertical action the saved orientation is `Horizontal` on purpose.
#[test]
fn a_saved_space_between_the_pictures_is_used_and_the_action_decides_the_orientation() {
    // (action, the orientation that is saved, size, a pixel in the first picture, in the gap, in the second picture)
    let rows = [
        ("combine-horizontal", "Vertical", (15, 4), (1, 1), (7, 1), (10, 1)),
        ("combine-vertical", "Horizontal", (6, 11), (1, 1), (1, 5), (1, 8)),
    ];
    let mut failures = Vec::new();
    // One fresh app per orientation
    for (action, saved_orientation, size, first_at, gap_at, second_at) in rows {
        let mut app = App::start();
        let red = app.image_task(1, solid(6, 4, RED));
        let blue = app.image_task(2, solid(6, 4, BLUE));
        // The user saved a space of 3 pixels (and an orientation the action must override)
        app.save_option("Space", json!(3));
        app.save_option("Orientation", json!(saved_orientation));
        let picture = app.combined(action, &[red, blue]);
        // The canvas holds the pictures and the space
        if (picture.0, picture.1) != size {
            failures.push(format!(
                "{action}: combined picture is {}x{}, wanted {}x{}",
                picture.0, picture.1, size.0, size.1
            ));
            continue;
        }
        // First picture, the gap (background fill = the first picture's bottom-right pixel), second picture
        let got = (
            pixel(&picture, first_at.0, first_at.1),
            pixel(&picture, gap_at.0, gap_at.1),
            pixel(&picture, second_at.0, second_at.1),
        );
        // Anything else names where the pictures went
        if got != (RED, RED, BLUE) {
            failures.push(format!(
                "{action}: pixels (first, gap, second) {got:?}, wanted (red, red, blue)"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of 2 actions ignored the saved space:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Covers: [F-TASK-29] [FS-19-04]
/// Bug (BUG-15): the saved options are read as a whole, not only the space. Spec: with `Alignment` `RightOrBottom` the pictures
/// sit at the end of the row, and the empty part is filled with the first picture's bottom-right pixel. First picture 6 x 4
/// (red above, green below, so its bottom-right pixel is green), second 6 x 8 blue, horizontal, no space: the canvas is 12 x 8,
/// the first picture is on the bottom (rows 4..8), and the 6 x 4 area above it is green.
#[test]
fn a_saved_alignment_is_used_and_the_empty_part_takes_the_first_pictures_last_pixel() {
    // 1. The first picture: two red rows over two green rows
    let mut app = App::start();
    let mut data = RED.repeat(6 * 2);
    data.extend(GREEN.repeat(6 * 2));
    let first = app.image_task(1, RgbaImage::new(6, 4, data).unwrap());
    let second = app.image_task(2, solid(6, 8, BLUE));
    // 2. The user saved the alignment to the end of the row
    app.save_option("Alignment", json!("RightOrBottom"));
    // 3. Combine horizontally
    let picture = app.combined("combine-horizontal", &[first, second]);
    // 4. The canvas is as high as the larger picture
    assert_eq!((picture.0, picture.1), (12, 8), "size");
    // 5. Above the first picture the fill, in the first picture its red and green rows, then the second picture
    assert_eq!(
        (
            pixel(&picture, 1, 1),
            pixel(&picture, 1, 5),
            pixel(&picture, 1, 7),
            pixel(&picture, 7, 1)
        ),
        (GREEN, RED, GREEN, BLUE),
        "pixels (above the first picture, its red rows, its green rows, the second picture)"
    );
}
