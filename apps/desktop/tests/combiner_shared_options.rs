//! The image combiner window and the task menu's "Combine horizontally / vertically" share ONE saved setting,
//! `DefaultTaskSettings.ToolsSettings.ImageCombinerOptions` of the application settings (BUG-16).
//!
//! Bug: the combiner window kept its layout in its own file `ImageTools.json` (key `combiner`, members `space`, `wrapAfter`,
//! `orientation` as an index, `alignment` as an index, `autoFill`). So an option set in the window never reached the menu
//! combine, and an option saved in the settings never showed in the window.
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `docs/reseach/shareX_old/<path>`):
//! - Original `ShareX.Tools/Tools/ImageCombiner/ImageCombinerViewModel.cs:74-85`: the window gets the options object and
//!   starts from it (`_isHorizontal = options.Orientation == Horizontal`, `_selectedAlignmentIndex = (int)options.Alignment`,
//!   `_space`, `_wrapAfter`, `_autoFillBackground`). Lines 226-237 `OptionsChanged()`: every change writes `Orientation`,
//!   `Alignment`, `Space`, `WrapAfter`, `AutoFillBackground` back into that same object (`_options`).
//! - Original `ShareX/TaskHelpers.cs:1030-1042` `OpenImageCombiner` hands the window
//!   `taskSettings.ToolsSettingsReference.ImageCombinerOptions`; `TaskSettings.cs:126-136` makes that reference
//!   `ApplicationState.DefaultTaskSettings.ToolsSettings` for the default task settings; `TaskSettings.cs:488` declares the member
//!   `ImageCombinerOptions` of `TaskSettingsTools`. `TaskHelpers.cs:1098-1112` `CombineImages` (the task menu) reads
//!   `taskSettings.ToolsSettings.ImageCombinerOptions` of the same default task settings: ONE object for both.
//! - Original `ImageCombinerOptions.cs:28-35`: `Orientation` (`Vertical`), `Alignment` (`LeftOrTop`), `Space` 0, `WrapAfter` 0,
//!   `AutoFillBackground` true. The settings document spells the members by these names and the enums by member name.
//! - `$TS` `packages/ui-dom/src/tools/image-tools/image-batch-windows.tsx:282-291`: "the saved layout loads once when the window
//!   opens" (`combinerOptions` over the defaults), "every change is saved at once, so the next window and Combine images from the
//!   main window use it" (`saveCombinerOptions`). `$TS` `apps/desktop/src/main/service-map.ts:729-737`: both read and write
//!   `defaultTaskSettings.toolsSettings.imageCombinerOptions`. `$TS` `apps/desktop/src/main/index.ts:545-548` `combineImages`
//!   reads the same member. `$TS` `apps/desktop/e2e/image-tools.test.ts:293-308` pins it: after a change in the window the
//!   saved application settings hold `defaultTaskSettings.toolsSettings.imageCombinerOptions` with `space` 5 and the orientation,
//!   and a new window starts from them.
//! - A member that is missing or of the wrong kind (an enum name that is no member, text where a number belongs) keeps its
//!   default, the other members stay as saved (the rule the task menu already follows, `menu_actions.rs` `combiner_options`).
//!
//! Real: `compose()`, the real settings commands, the real image combiner window (`ToolWindow`, drawn in a kittest harness over
//! the app's own `ReadView`, its intents run in the app like the shell's logic phase), the real `tasks.action` and the image task
//! it starts. Faked, at the OS boundary only: the file system (in memory).
//!
//! Covers: [F-T-09] [FS-15-01] [S-TOOL-01] [F-TASK-29]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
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
use sx_feature_tasks::{TaskRecord, TaskState};
use sx_feature_tools_image::TOOLS_IMAGE_EN;
use sx_feature_tools_image::tools::Tool;
use sx_feature_tools_image::ui::ToolWindow;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{CommandError, ReadView, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore, RecordingClipboard};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The personal folder of the fake machine.
const PERSONAL: &str = "/root/personal";
/// A red picture colour.
const RED: [u8; 4] = [220, 20, 20, 255];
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

/// The five options as the settings document holds them: `Orientation` and `Alignment` by member name, `Space` and
/// `WrapAfter` as numbers, `AutoFillBackground` as a flag. `None` is a member the document does not have.
#[derive(Debug, PartialEq)]
struct Stored {
    orientation: Option<String>,
    alignment: Option<String>,
    space: Option<f64>,
    wrap_after: Option<f64>,
    auto_fill: Option<bool>,
}

/// What the combiner window shows: the picked orientation, the picked alignment (by member name), the numbers and the flag.
#[derive(Debug, PartialEq)]
struct Shown {
    orientation: &'static str,
    alignment: &'static str,
    space: f64,
    wrap_after: f64,
    auto_fill: bool,
}

/// What a window with nothing saved shows: the original's defaults (`ImageCombinerOptions.cs:30-34`).
const DEFAULT_SHOWN: Shown = Shown {
    orientation: "Vertical",
    alignment: "LeftOrTop",
    space: 0.0,
    wrap_after: 0.0,
    auto_fill: true,
};

/// The composed app on fakes, the way `main` builds it.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
    /// Commands a window asked for that the app refused (the shell only logs them).
    refused: Vec<String>,
}

impl App {
    /// Starts the app: seed the saved settings file when there is one, compose, load the settings, install the runtime
    /// settings hook, run one frame.
    fn start(saved_file: Option<&Value>) -> Self {
        let fs = MemoryFileSystem::new();
        // The settings file an earlier run left, before the app reads it
        if let Some(saved) = saved_file {
            fs.seed(
                &PathBuf::from(PERSONAL).join("ApplicationConfig.json"),
                saved.to_string().as_bytes(),
            );
        }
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
        let mut app = Self {
            composed,
            hook,
            fs,
            refused: Vec::new(),
        };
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

    /// Runs the intents a window returned, as the shell's logic phase does (a refused command is only logged there).
    fn run_intents(&mut self, intents: Vec<Intent>) {
        // Only commands matter here; the window opens and closes through the hub
        for intent in intents {
            // A command goes to the dispatcher, then the jobs and effects it started run
            if let Intent::Run(request) = intent {
                let id = request.id.clone();
                let done = self.composed.dispatcher.dispatch(request);
                // The shell logs a refused command and goes on; the test keeps the list for its messages
                if let Err(error) = done {
                    self.refused.push(format!("{id}: {error:?}"));
                }
                self.settle();
            }
        }
    }

    /// Saves one option of the image combiner in the default task settings, as a settings page sends it.
    fn save_option(&mut self, name: &str, value: Value) {
        self.run(
            "settings.set",
            json!({
                "section": "application",
                "path": format!("DefaultTaskSettings.ToolsSettings.ImageCombinerOptions.{name}"),
                "value": value,
            }),
        )
        .unwrap_or_else(|e| panic!("saving {name} failed: {e:?}"));
    }

    /// The five options of `DefaultTaskSettings.ToolsSettings.ImageCombinerOptions` in the application document.
    fn stored(&self) -> Stored {
        let view = self.composed.dispatcher.view();
        let docs = view
            .get::<sx_feature_settings::SettingsDocs>()
            .expect("the settings are loaded");
        // Down to the combiner's options: each level is an object; a missing level means nothing is saved
        let options = docs
            .application
            .as_object()
            .and_then(|o| o.get("DefaultTaskSettings"))
            .and_then(|v| v.as_object())
            .and_then(|o| o.get("ToolsSettings"))
            .and_then(|v| v.as_object())
            .and_then(|o| o.get("ImageCombinerOptions"))
            .and_then(|v| v.as_object());
        let member = |name: &str| options.and_then(|o| o.get(name));
        Stored {
            orientation: member("Orientation").and_then(|v| v.as_str()).map(str::to_owned),
            alignment: member("Alignment").and_then(|v| v.as_str()).map(str::to_owned),
            space: member("Space").and_then(|v| v.as_f64()),
            wrap_after: member("WrapAfter").and_then(|v| v.as_f64()),
            auto_fill: member("AutoFillBackground").and_then(|v| v.as_bool()),
        }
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
        view.get::<sx_feature_tasks::TasksState>()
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

/// The combiner window and what the shell hands it each frame.
struct Rig {
    window: ToolWindow,
    theme: Theme,
    i18n: I18n,
    view: ReadView,
    intents: Intents,
}

impl Rig {
    /// One frame of the window, as the shell draws it.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // The theme and the icon font the shell installs before the first frame
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &self.view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
    }
}

/// The combiner window exactly as the app registers it at start (`image_host.rs`: one `ToolWindow` per tool, over the composed
/// image tools host), drawn in a harness. No session is open yet, as before the user opens the tool.
fn combiner_window(app: &mut App) -> Harness<'static, Rig> {
    let mut i18n = I18n::new();
    // The catalogs the shell loads for this window
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-image", TOOLS_IMAGE_EN).unwrap();
    let rig = Rig {
        window: ToolWindow::new(app.composed.image_tools.clone(), Tool::Combiner),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        view: app.composed.dispatcher.view(),
        intents: Intents::default(),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(980.0, 650.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    frames(&mut h, app, 3);
    h
}

/// Draws `count` frames; after each one the intents the window asked for run in the app, which the next frame then reads.
fn frames(h: &mut Harness<'static, Rig>, app: &mut App, count: usize) {
    // One shell frame per pass: read the store, draw, apply what was asked
    for _ in 0..count {
        // The window reads the store as it is now
        h.state_mut().view = app.composed.dispatcher.view();
        h.run_steps(1);
        let intents = h.state_mut().intents.drain();
        app.run_intents(intents);
    }
}

/// Opens the combiner tool (the hub session the main window's Tools menu and the CLI start) and draws the window.
fn open_tool(h: &mut Harness<'static, Rig>, app: &mut App) {
    app.composed
        .image_tools
        .hub()
        .open_tool(Tool::Combiner, Vec::new());
    frames(h, app, 4);
}

/// Whether a widget with this id is on screen.
fn has(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

/// Clicks the widget with this id and lets the window and the app answer.
fn click(h: &mut Harness<'static, Rig>, app: &mut App, id: &str) {
    assert!(has(h, id), "the window has no widget {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    frames(h, app, 4);
}

/// Whether the radio or check box `id` is on.
fn is_on(h: &Harness<'static, Rig>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id)).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// The number of the number field `id`.
fn number(h: &Harness<'static, Rig>, id: &str) -> f64 {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .numeric_value()
        .unwrap_or_else(|| panic!("the field {id} shows no number"))
}

/// What the window shows now. Panics when no or several choices of a group are on.
fn shown(h: &Harness<'static, Rig>) -> Shown {
    // The orientation radios; exactly one is on
    let orientation = match (
        is_on(h, "s-cb-orientation-vertical"),
        is_on(h, "s-cb-orientation-horizontal"),
    ) {
        (true, false) => "Vertical",
        (false, true) => "Horizontal",
        other => panic!("orientation radios (vertical, horizontal) are {other:?}"),
    };
    // The alignment radios are named after the orientation: left/right in a column, top/bottom in a row
    let (start, end) = if orientation == "Vertical" {
        ("left", "right")
    } else {
        ("top", "bottom")
    };
    // Exactly one of the three alignment radios is on
    let alignment = match (
        is_on(h, &format!("s-cb-alignment-{start}")),
        is_on(h, "s-cb-alignment-center"),
        is_on(h, &format!("s-cb-alignment-{end}")),
    ) {
        (true, false, false) => "LeftOrTop",
        (false, true, false) => "Center",
        (false, false, true) => "RightOrBottom",
        other => panic!("alignment radios (start, center, end) are {other:?}"),
    };
    Shown {
        orientation,
        alignment,
        space: number(h, "s-cb-space"),
        wrap_after: number(h, "s-cb-wrap"),
        auto_fill: is_on(h, "s-cb-autofill"),
    }
}

/// Covers: [F-T-09] [S-TOOL-01]
/// Control (green today, proves the rig and the defaults): with nothing saved the window shows the original's defaults.
#[test]
fn control_with_nothing_saved_the_window_shows_the_defaults() {
    let mut app = App::start(None);
    let mut window = combiner_window(&mut app);
    open_tool(&mut window, &mut app);
    // Vertical, left, no space, no wrap, auto fill on
    assert_eq!(shown(&window), DEFAULT_SHOWN, "the window with nothing saved");
    assert!(app.refused.is_empty(), "refused commands: {:?}", app.refused);
}

/// Covers: [F-T-09] [FS-15-01] [S-TOOL-01] [F-TASK-29]
/// Bug (BUG-16): the window's options went to `ImageTools.json`. Spec (`ImageCombinerViewModel.cs:226-237`,
/// `image-batch-windows.tsx:286-291`, `service-map.ts:729-737`): every change in the window is written to
/// `DefaultTaskSettings.ToolsSettings.ImageCombinerOptions`, under the original's member names, and the task menu's combine
/// that follows uses it. Here: Horizontal, alignment Bottom, space 3, wrap after 4, auto fill off; then "combine-horizontal"
/// on a red 6 x 4 and a blue 6 x 8 picture: 6 + 3 + 6 = 15 wide, 8 high, the red one at the bottom, nothing painted elsewhere.
#[test]
fn an_option_changed_in_the_combiner_window_is_saved_in_the_task_settings_and_the_menu_combine_uses_it() {
    let mut app = App::start(None);
    let mut window = combiner_window(&mut app);
    open_tool(&mut window, &mut app);
    // 1. The user picks the options in the window: orientation first, because the alignment names follow it (Top, Center, Bottom)
    click(&mut window, &mut app, "s-cb-orientation-horizontal");
    click(&mut window, &mut app, "s-cb-alignment-bottom");
    // 2. Space 3 and wrap after 4: each press of the up arrow adds one; space first, three presses
    for _ in 0..3 {
        click(&mut window, &mut app, "s-cb-space-up");
    }
    // Wrap after: four presses
    for _ in 0..4 {
        click(&mut window, &mut app, "s-cb-wrap-up");
    }
    // 3. Auto fill is on by default: one click turns it off
    click(&mut window, &mut app, "s-cb-autofill");
    // Precondition of the test: the window shows what the user picked
    assert_eq!(
        shown(&window),
        Shown {
            orientation: "Horizontal",
            alignment: "RightOrBottom",
            space: 3.0,
            wrap_after: 4.0,
            auto_fill: false,
        },
        "the window after the user's picks"
    );
    let mut failures = Vec::new();
    // 4. The options are in the application settings document, under the original's names
    let stored = app.stored();
    let wanted = Stored {
        orientation: Some("Horizontal".to_owned()),
        alignment: Some("RightOrBottom".to_owned()),
        space: Some(3.0),
        wrap_after: Some(4.0),
        auto_fill: Some(false),
    };
    // Anything else names what the document holds instead
    if stored != wanted {
        failures.push(format!(
            "DefaultTaskSettings.ToolsSettings.ImageCombinerOptions holds {stored:?}, wanted {wanted:?}"
        ));
    }
    // 5. The task menu's combine uses them: a red 6 x 4 and a blue 6 x 8 picture
    let red = app.image_task(1, solid(6, 4, RED));
    let blue = app.image_task(2, solid(6, 8, BLUE));
    let picture = app.combined("combine-horizontal", &[red, blue]);
    // The canvas holds both pictures and the space
    if (picture.0, picture.1) != (15, 8) {
        failures.push(format!(
            "combined picture is {}x{}, wanted 15x8 (space 3)",
            picture.0, picture.1
        ));
    } else {
        // Red at the bottom of the row (rows 4..8), the gap and the part above red unpainted (auto fill off), blue after the gap
        let got = (
            pixel(&picture, 1, 5),
            pixel(&picture, 7, 5)[3],
            pixel(&picture, 1, 1)[3],
            pixel(&picture, 10, 1),
        );
        // Anything else names where the pictures went or what was painted
        if got != (RED, 0, 0, BLUE) {
            failures.push(format!(
                "pixels (red, gap alpha, alpha above red, blue) {got:?}, wanted ({RED:?}, 0, 0, {BLUE:?})"
            ));
        }
    }
    assert!(app.refused.is_empty(), "refused commands: {:?}", app.refused);
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Covers: [F-T-09] [FS-15-01] [S-TOOL-01]
/// Bug (BUG-16): options saved in the settings never showed in the window. Spec (`ImageCombinerViewModel.cs:81-85`,
/// `image-batch-windows.tsx:282-285`, `image-tools.test.ts:297-300`): a window that opens starts from
/// `DefaultTaskSettings.ToolsSettings.ImageCombinerOptions`. The window exists since the app started (it is registered once);
/// the options are saved afterwards, then the tool is opened.
#[test]
fn an_option_saved_in_the_task_settings_shows_in_the_combiner_window_when_it_opens() {
    let mut app = App::start(None);
    let mut window = combiner_window(&mut app);
    // 1. A settings page (or an earlier run of the menu) saved the options, after the window was registered
    app.save_option("Orientation", json!("Horizontal"));
    app.save_option("Alignment", json!("RightOrBottom"));
    app.save_option("Space", json!(7));
    app.save_option("WrapAfter", json!(4));
    app.save_option("AutoFillBackground", json!(false));
    // Precondition of the test: the document holds them
    assert_eq!(
        app.stored(),
        Stored {
            orientation: Some("Horizontal".to_owned()),
            alignment: Some("RightOrBottom".to_owned()),
            space: Some(7.0),
            wrap_after: Some(4.0),
            auto_fill: Some(false),
        },
        "the document after the save"
    );
    // 2. The user opens the combiner
    open_tool(&mut window, &mut app);
    // 3. It shows the saved layout: a row, aligned to the bottom, 7 pixels apart, wrap after 4, auto fill off
    assert_eq!(
        shown(&window),
        Shown {
            orientation: "Horizontal",
            alignment: "RightOrBottom",
            space: 7.0,
            wrap_after: 4.0,
            auto_fill: false,
        },
        "the window opened over the saved options"
    );
    assert!(app.refused.is_empty(), "refused commands: {:?}", app.refused);
}

/// Covers: [F-T-09] [FS-15-01] [S-TOOL-01] [F-TASK-29]
/// Boundary (BUG-16): a saved member that is not valid keeps its default, in the window and in the menu combine alike; the
/// valid members stay as saved. Saved: `Orientation` "Diagonal" and `Space` "wide" (not valid), `Alignment` "LeftOrTop",
/// `WrapAfter` 4 and `AutoFillBackground` false. Window: Vertical, left, space 0, wrap 4, auto fill off. Menu "combine-horizontal"
/// on a red 6 x 4 and a blue 6 x 8 picture: 12 x 8, red at the top (the default alignment), nothing painted under it.
#[test]
fn an_invalid_saved_option_shows_and_combines_with_its_default() {
    // The settings file an earlier run left, with two members that are no valid values
    let saved = json!({
        "DefaultTaskSettings": { "ToolsSettings": { "ImageCombinerOptions": {
            "Orientation": "Diagonal",
            "Alignment": "LeftOrTop",
            "Space": "wide",
            "WrapAfter": 4,
            "AutoFillBackground": false,
        } } }
    });
    let mut app = App::start(Some(&saved));
    let mut window = combiner_window(&mut app);
    open_tool(&mut window, &mut app);
    let mut failures = Vec::new();
    // 1. The window: the invalid members are the defaults, the valid ones as saved
    let wanted = Shown {
        orientation: "Vertical",
        alignment: "LeftOrTop",
        space: 0.0,
        wrap_after: 4.0,
        auto_fill: false,
    };
    let got = shown(&window);
    // Anything else names what the window shows
    if got != wanted {
        failures.push(format!("the window shows {got:?}, wanted {wanted:?}"));
    }
    // 2. The menu combine: a red 6 x 4 and a blue 6 x 8 picture
    let red = app.image_task(1, solid(6, 4, RED));
    let blue = app.image_task(2, solid(6, 8, BLUE));
    let picture = app.combined("combine-horizontal", &[red, blue]);
    // The default space is 0: the pictures touch
    if (picture.0, picture.1) != (12, 8) {
        failures.push(format!(
            "combined picture is {}x{}, wanted 12x8 (space 0)",
            picture.0, picture.1
        ));
    } else {
        // Red at the top (default alignment), under red nothing painted (auto fill off), blue right of red
        let got = (
            pixel(&picture, 1, 1),
            pixel(&picture, 1, 5)[3],
            pixel(&picture, 7, 1),
        );
        // Anything else names where the pictures went or what was painted
        if got != (RED, 0, BLUE) {
            failures.push(format!(
                "pixels (red, alpha under red, blue) {got:?}, wanted ({RED:?}, 0, {BLUE:?})"
            ));
        }
    }
    assert!(app.refused.is_empty(), "refused commands: {:?}", app.refused);
    assert!(
        failures.is_empty(),
        "{} problems:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
