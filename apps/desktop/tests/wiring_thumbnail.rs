//! A plain click on a thumbnail in the main window runs the `ThumbnailClickAction`; with the default (`Default`) a picture
//! opens the image viewer on the shown pictures (BUG-10).
//!
//! Spec (`$TS` = commit `6f1119d1`, read with `git show 6f1119d1:<path>`; the original is `MainWindow.ExecuteThumbnailClick`):
//! - Original `ShareX/Presentation/MainWindow/MainWindow.axaml.cs:1445-1462` `ThumbnailViewClickAction.Default`: when the
//!   task's file exists and is a picture, the viewer opens on `ThumbnailItems` whose file exists and is a picture, in the
//!   order shown, at `Math.Max(0, Array.IndexOf(images, filePath))`; an existing file that is not a picture is opened with
//!   the system (`FileHelpers.OpenFile`); a task without an existing file does nothing (`ThumbnailItemViewModel.cs:98`
//!   `IsClickable`). `:1463-1468` `OpenImageViewer`: the viewer opens on that one picture. `:1469-1471` `OpenFile`.
//! - `$TS` `packages/core/src/services/task-actions-service.ts:158-171` `thumbnailClick`: the same, with `viewImages(shown,
//!   Math.max(0, shown.indexOf(first.info.filePath)))` for the pictures, `service.run("open-file")` for another file and
//!   `NOT_APPLICABLE` when the file is gone; `OpenImageViewer` is `viewImages([file], 0)`.
//! - `$TS` `packages/ui-dom/src/main-window/main-window.tsx:151-157` `onTileClick`: a plain click selects the tile and runs
//!   the action; a Ctrl (Cmd on macOS) or Shift click only changes the selection.
//! - `$TS` `apps/desktop/e2e/task-actions.test.ts:208-212` "Default opens the viewer on the picture"; the Rust E2E
//!   `image_viewer_cases.rs:223` is ignored for exactly this ("the Default thumbnail click on a picture tile opens the viewer
//!   on the shown pictures; Ctrl+click only selects").
//! - The picture types are the task image extensions (`libs/pipeline-plan` `TASK_IMAGE_EXTENSIONS`, `$TS` `isImageFile`);
//!   here `.png` is a picture and `.txt` is not.
//!
//! The tests drive the real app path: `compose` (the real tasks pipeline, task list and viewer hub), `settings.load`, the runtime
//! settings frame hook, finished tasks made by real captures and a real file task, the REAL `MainWindow` drawn in a kittest
//! harness with the tile files read through the platform file system, and the intents it returns dispatched as the shell does.
//! Only the OS is fake: the file system (in memory) and the launcher (`RecordingLauncher`, which refuses paths that do not
//! exist). Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]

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
use sx_contracts::shared::task_list::{TaskList, TaskPhase};
use sx_feature_main_window::ui::{Files, HostParts, MainWindow};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{ReadView, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakePaths, LaunchCall, MemoryFileSystem, MemorySecureStore, RecordingLauncher};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// The captures `pic_1.png` .. `pic_4.png` are saved here.
const SHOTS: &str = "/p/Screenshots";
/// The file task that is not a picture.
const NOTES: &str = "/docs/notes.txt";

/// The paths of the pictures a viewer lists, as the spec derives them: the three that exist, in the order shown.
fn pics() -> Vec<String> {
    (1..=3).map(|n| format!("{SHOTS}/pic_{n}.png")).collect()
}

/// The app as one run of it: the real catalog over an in-memory platform, with the app's runtime settings hook.
struct App {
    composed: Composed,
    hook: FrameHook,
    fs: MemoryFileSystem,
    launcher: RecordingLauncher,
}

/// The tasks of the list, oldest first, as the main window shows them (`ShowMostRecentTaskFirst` is off):
/// 1 `pic_1.png`, 2 `notes.txt` (not a picture), 3 `pic_2.png`, 4 `pic_3.png`, 5 `pic_4.png` (its file is deleted afterwards).
fn start() -> App {
    let fs = MemoryFileSystem::new();
    // The launcher refuses a path that is not in the file system, like the OS would
    let launcher = RecordingLauncher::with_fs(fs.clone());
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.launcher = Arc::new(launcher.clone());
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new` (task steps run through it); the real clock, no waker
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
    let mut app = App {
        composed,
        hook,
        fs,
        launcher,
    };
    // Numbered names, and no dated sub-folder (the paths stay the same on every day)
    app.set(
        "DefaultTaskSettings.UploadSettings.NameFormatPattern",
        json!("pic_%i"),
    );
    app.set("SaveImageSubFolderPattern", json!(""));
    app.frame();
    // The task list: four captures and a text file, each finished before the next starts
    app.capture(1);
    app.file_task(2, NOTES);
    app.capture(3);
    app.capture(4);
    app.capture(5);
    // A picture in the folder that no task shows: the viewer lists the shown tasks' pictures (spec), never the whole folder,
    // and its name sorts first so a folder listing would differ in content and in order
    app.fs
        .seed(Path::new(&format!("{SHOTS}/aaa_other.png")), b"not a task");
    // The last picture's file is gone (moved or deleted since the capture)
    app.fs.delete(Path::new(&format!("{SHOTS}/pic_4.png"))).unwrap();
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
            .expect("set a setting");
        self.frame();
    }

    /// One frame of the app: the hook looks at the settings.
    fn frame(&mut self) {
        (self.hook)(&mut self.composed.dispatcher);
    }

    /// Pumps the app until the task is completed (10 s at most).
    fn wait_completed(&mut self, id: u64) {
        let end = Instant::now() + Duration::from_secs(10);
        // Pump until the row of the task says completed or the time runs out
        loop {
            let view = self.composed.dispatcher.view();
            let rows = view.get::<TaskList>().map(|l| l.rows.clone()).unwrap_or_default();
            // The row of this task, once the queue has it
            if rows
                .iter()
                .any(|r| r.id == TaskId(id) && r.phase == TaskPhase::Completed)
            {
                // Done
                return;
            }
            assert!(Instant::now() < end, "task {id} did not complete: {rows:?}");
            self.composed.dispatcher.pump(256);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A capture of a small picture that is only saved, run to its end.
    fn capture(&mut self, id: u64) {
        self.composed
            .pipeline
            .put_image(TaskId(id), RgbaImage::new(8, 8, vec![200; 8 * 8 * 4]).unwrap());
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_image", Origin::Control).params(json!({
                "task": id, "blob": 0, "afterCapture": AfterCaptureTasks::SAVE_IMAGE_TO_FILE.bits(),
            })))
            .expect("start the task");
        self.wait_completed(id);
        // The next frame lets the app see what the capture changed
        self.frame();
    }

    /// A file task on a file that exists (a task for a dropped or watched file).
    fn file_task(&mut self, id: u64, path: &str) {
        self.fs.seed(Path::new(path), b"hello");
        self.composed
            .dispatcher
            .dispatch(Request::new("tasks.start_file", Origin::Control).params(json!({
                "task": id, "path": path,
            })))
            .expect("start the file task");
        self.wait_completed(id);
        self.frame();
    }

    /// Runs the intents a window returned, as the shell's logic phase does (a refused command is only logged there).
    fn run_intents(&mut self, intents: Vec<Intent>) {
        // Only commands matter here; the viewer window itself is not drawn by this test
        for intent in intents {
            // A command goes to the dispatcher, then the jobs it started are pumped
            if let Intent::Run(request) = intent {
                let _ = self.composed.dispatcher.dispatch(request);
                self.composed.dispatcher.pump(256);
            }
        }
    }

    /// The viewers open now: each one's picture paths and selected index.
    fn viewers(&self) -> Vec<(Vec<String>, usize)> {
        let hub = &self.composed.viewer;
        // The newest open viewer is the one the window shows; the count says how many exist
        hub.current()
            .and_then(|id| hub.session(id))
            .map(|s| (s.files, s.index))
            .into_iter()
            .take(hub.count())
            .collect()
    }

    /// The launches the OS was asked for.
    fn launches(&self) -> Vec<LaunchCall> {
        self.launcher.calls()
    }
}

/// The window the test draws and what the shell hands it each frame.
struct Rig {
    window: MainWindow,
    theme: Theme,
    i18n: I18n,
    view: ReadView,
    intents: Intents,
}

impl Rig {
    /// One frame of the window, as the shell draws it.
    fn frame(&mut self, ui: &mut egui::Ui) {
        // The theme, the icon font and the text fonts the shell installs before the first frame
        self.theme.apply(ui.ctx());
        sx_ui_kit::icons::install(ui.ctx());
        sx_ui_kit::fonts::install(ui.ctx());
        let mut cx = WindowCx {
            theme: &self.theme,
            view: &self.view,
            i18n: &self.i18n,
            intents: &mut self.intents,
        };
        self.window.show(ui, &mut cx);
    }
}

/// The main window over the app's task list, its tile pictures read through the platform file system (as `lib.rs:224`).
fn open_main(app: &App) -> Harness<'static, Rig> {
    let (reader, checker): (Arc<dyn FileSystem>, Arc<dyn FileSystem>) =
        (Arc::new(app.fs.clone()), Arc::new(app.fs.clone()));
    let files = Files {
        read: Arc::new(move |path| reader.read(Path::new(path)).ok()),
        exists: Arc::new(move |path| checker.stat(Path::new(path)).is_ok()),
    };
    let mut i18n = I18n::new();
    // The catalogs the shell loads for this window
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("main-window", sx_feature_main_window::MAIN_WINDOW_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let rig = Rig {
        window: MainWindow::with_parts(HostParts {
            files: Some(files),
            ..HostParts::default()
        }),
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
        i18n,
        view: app.composed.dispatcher.view(),
        intents: Intents::default(),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    h.run_steps(3);
    h
}

/// Clicks the tile of task `id` (with `modifiers` held) and runs what the window asked for in the app.
fn click_tile(h: &mut Harness<'static, Rig>, app: &mut App, id: u64, modifiers: egui::Modifiers) {
    h.get_by(|n| n.author_id() == Some(format!("s-main-tile-{id}").as_str()))
        .click_modifiers(modifiers);
    // A few frames: the click, the window's reaction, the intents it returns
    for _ in 0..4 {
        h.run_steps(1);
        let intents = h.state_mut().intents.drain();
        app.run_intents(intents);
    }
}

/// Whether the tile of task `id` is drawn selected.
fn is_selected(h: &Harness<'static, Rig>, id: u64) -> Option<bool> {
    h.get_by(|n| n.author_id() == Some(format!("s-main-tile-{id}").as_str()))
        .accesskit_node()
        .is_selected()
}

/// Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]
/// Control (green today, proves the rig): with the click action `OpenFile` a click on a picture tile opens that file with the
/// system, so a click reaches the app and the launcher is observed.
#[test]
fn control_the_open_file_action_opens_the_clicked_file_with_the_system() {
    // 1. The user chose "Open file" as the thumbnail click action
    let mut app = start();
    app.set("ThumbnailClickAction", json!("OpenFile"));
    let mut h = open_main(&app);
    // 2. A plain click on the picture of task 3
    click_tile(&mut h, &mut app, 3, egui::Modifiers::NONE);
    // 3. The file was handed to the system, no viewer opened
    assert_eq!(
        app.launches(),
        vec![LaunchCall::Path(PathBuf::from(format!("{SHOTS}/pic_2.png")))]
    );
    assert_eq!(app.viewers(), Vec::<(Vec<String>, usize)>::new());
}

/// Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]
/// Bug (BUG-10): with the default `Default` action a click only selected the tile.
/// Spec (`MainWindow.axaml.cs:1445-1462`, `task-actions-service.ts:162-166`): the viewer opens on the pictures shown whose file
/// exists (`pic_1`, `pic_2`, `pic_3`: not the text file, not the picture whose file is gone) with the clicked one current.
#[test]
fn a_default_click_on_a_picture_opens_the_viewer_on_the_shown_pictures_with_the_clicked_one_current() {
    // 1. The default click action; a plain click on the second picture (task 3)
    let mut app = start();
    let mut h = open_main(&app);
    click_tile(&mut h, &mut app, 3, egui::Modifiers::NONE);
    // 2. One viewer: the three existing pictures in the order shown, the clicked one (index 1) selected; nothing was launched
    assert_eq!(app.viewers(), vec![(pics(), 1)], "launches: {:?}", app.launches());
    assert_eq!(app.launches(), Vec::<LaunchCall>::new());
    // 3. The viewer closes; a click on the third picture (task 4) makes it the current one (index 2)
    let id = app.composed.viewer.current().expect("the viewer is open");
    app.composed.viewer.close(id);
    click_tile(&mut h, &mut app, 4, egui::Modifiers::NONE);
    assert_eq!(app.viewers(), vec![(pics(), 2)]);
}

/// Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]
/// Bug (BUG-10): see above. Spec (`MainWindow.axaml.cs:1457-1459`, `task-actions-service.ts:163`): a file that is not a picture
/// is opened with the system; the viewer does not open for it.
#[test]
fn a_default_click_on_a_file_that_is_not_a_picture_opens_it_with_the_system() {
    // 1. The default click action; a plain click on the text file (task 2)
    let mut app = start();
    let mut h = open_main(&app);
    click_tile(&mut h, &mut app, 2, egui::Modifiers::NONE);
    // 2. The system was asked to open the file; no viewer
    assert_eq!(
        app.launches(),
        vec![LaunchCall::Path(PathBuf::from(NOTES))],
        "viewers: {:?}",
        app.viewers()
    );
    assert_eq!(app.viewers(), Vec::<(Vec<String>, usize)>::new());
}

/// Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]
/// Boundary (spec `MainWindow.axaml.cs:1447` and `ThumbnailItemViewModel.cs:98`, `task-actions-service.ts:163`): a task whose file
/// is gone does nothing on a click, with no viewer and no launch. Green today; it guards the fix against an error or a blank viewer.
#[test]
fn a_default_click_on_a_task_whose_file_is_gone_does_nothing() {
    // 1. The picture of task 5 was deleted after its capture
    let mut app = start();
    let mut h = open_main(&app);
    click_tile(&mut h, &mut app, 5, egui::Modifiers::NONE);
    // 2. Nothing opened and nothing was launched; the tile is selected as any click does
    assert_eq!(app.viewers(), Vec::<(Vec<String>, usize)>::new());
    assert_eq!(app.launches(), Vec::<LaunchCall>::new());
    assert_eq!(is_selected(&h, 5), Some(true));
}

/// Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]
/// Boundary (spec `main-window.tsx:151-157`): a Ctrl click (Cmd on macOS) only changes the selection, it never runs the action.
/// Green today; it guards the fix against opening the viewer on a selection click.
#[test]
fn a_ctrl_click_only_selects_the_tile() {
    // 1. A Ctrl click on a picture tile (task 3)
    let mut app = start();
    let mut h = open_main(&app);
    click_tile(&mut h, &mut app, 3, egui::Modifiers::CTRL);
    // 2. The tile is selected and nothing opened
    assert_eq!(is_selected(&h, 3), Some(true));
    assert_eq!(app.viewers(), Vec::<(Vec<String>, usize)>::new());
    assert_eq!(app.launches(), Vec::<LaunchCall>::new());
}

/// Covers: [F-VIEW-01] [S-VIEW-01] [FS-14-13] [FS-16-04]
/// Found while reading the spec (the same click path): `thumbnail_action` maps `OpenImageViewer` to `open-file`, so the system
/// opens the file. Spec (`MainWindow.axaml.cs:1463-1468`, `task-actions-service.ts:172-175`): the viewer opens on that one
/// picture (`viewImages([file], 0)`), only for an existing picture.
#[test]
fn the_open_image_viewer_action_opens_the_viewer_on_that_one_picture() {
    // 1. The user chose "Open image viewer"; a plain click on the second picture (task 3)
    let mut app = start();
    app.set("ThumbnailClickAction", json!("OpenImageViewer"));
    let mut h = open_main(&app);
    click_tile(&mut h, &mut app, 3, egui::Modifiers::NONE);
    // 2. The viewer lists only that picture; the system was not asked to open anything
    assert_eq!(
        app.viewers(),
        vec![(vec![format!("{SHOTS}/pic_2.png")], 0)],
        "launches: {:?}",
        app.launches()
    );
    assert_eq!(app.launches(), Vec::<LaunchCall>::new());
}
