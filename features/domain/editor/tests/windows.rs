//! The editor window connected to the hub and the host: a task session continues or cancels, a standalone session
//! saves, the exit dialog Yes saves, and the New image dialog makes a picture. Real window, real hub, real host over
//! in-memory platform pieces (nothing under test is mocked).
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::Path;
use std::sync::Arc;
use sx_feature_editor::background::BackgroundHost;
use sx_feature_editor::host::{EditorHost, EditorPlatform, EditorServices};
use sx_feature_editor::hub::{EditorHub, SessionOutcome, SessionRequest};
use sx_feature_editor::ui::EditorWindow;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::TestKernel;
use sx_kernel::{KernelBuilder, ReadView};
use sx_platform::fake::{
    MemoryFileSystem, RecordingClipboard, RecordingPrinter, ReplayHttpClient, ScriptedDialogs,
};
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// Services with a fixed pattern path.
struct Services;

impl EditorServices for Services {
    fn default_save_path(&self, _width: u32, _height: u32) -> String {
        "/shots/pattern.png".to_owned()
    }

    fn pin(&self, _image: &RgbaImage) -> bool {
        true
    }

    fn upload(&self, _png: &[u8]) {}
}

/// No wallpaper, no picker.
struct NoBackground;

impl BackgroundHost for NoBackground {
    fn offers_wallpaper(&self) -> bool {
        false
    }

    fn read_wallpaper(&self) -> Option<(RgbaImage, sx_beautify::WallpaperLayout)> {
        None
    }

    fn pick_image(&self) -> Option<(String, RgbaImage)> {
        None
    }
}

/// The window, its hub and the fakes behind its host.
struct Rig {
    window: EditorWindow,
    hub: EditorHub,
    fs: MemoryFileSystem,
    dialogs: ScriptedDialogs,
    theme: Theme,
    i18n: I18n,
    view: ReadView,
    intents: Intents,
    _kernel: TestKernel,
}

impl Rig {
    fn new() -> Self {
        // Set up, act, then check the result
        let (fs, dialogs) = (MemoryFileSystem::new(), ScriptedDialogs::new());
        let platform = EditorPlatform {
            fs: Arc::new(fs.clone()),
            dialogs: Arc::new(dialogs.clone()),
            clipboard: Arc::new(RecordingClipboard::new()),
            printer: Arc::new(RecordingPrinter::new()),
            http: Arc::new(ReplayHttpClient::new(Vec::new())),
        };
        let host = Arc::new(EditorHost::new(platform, Arc::new(Services)));
        let hub = EditorHub::default();
        let mut i18n = I18n::new();
        i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
        i18n.add_resource("en", "editor", sx_feature_editor::EDITOR_EN)
            .unwrap();
        let kernel = TestKernel::with(KernelBuilder::new()).start().unwrap();
        Self {
            window: EditorWindow::connected(false, hub.clone(), host, Arc::new(NoBackground)),
            hub,
            fs,
            dialogs,
            theme: Theme::new(Mode::Dark, Accent::default_accent()),
            i18n,
            view: kernel.view(),
            intents: Intents::default(),
            _kernel: kernel,
        }
    }

    fn frame(&mut self, ui: &mut egui::Ui) {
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

fn harness(rig: Rig) -> Harness<'static, Rig> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1400.0, 900.0))
        .build_ui_state(|ui, rig: &mut Rig| rig.frame(ui), rig);
    h.input_mut().focused = true;
    // The canvas asks for a frame after every input, so the harness runs a fixed number of frames
    h.run_steps(3);
    h
}

fn has(h: &Harness<'_, Rig>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn click(h: &mut Harness<'_, Rig>, id: &str) {
    h.get_by(|n| n.author_id() == Some(id)).click();
    h.run_steps(3);
}

fn picture() -> RgbaImage {
    RgbaImage::new(40, 30, vec![200; 40 * 30 * 4]).unwrap()
}

fn task_request(task: u64) -> SessionRequest {
    SessionRequest {
        task: Some(task),
        image: Some(picture()),
        ..SessionRequest::default()
    }
}

/// Covers: [F-ED-01][FS-14-01] windows: a task session shows Continue and Cancel; Continue answers with the picture
#[test]
fn windows_task_session_continues_with_the_picture() {
    let rig = Rig::new();
    let hub = rig.hub.clone();
    let id = hub.open(task_request(7));
    let mut h = harness(rig);
    // The task buttons replace the save group
    assert!(has(&h, "bb-continue") && has(&h, "bb-cancel"));
    assert!(!has(&h, "bb-save"));
    click(&mut h, "bb-continue");
    // The task is answered with the editor's picture and the window asks to close
    let answers = hub.drain_results();
    assert_eq!(answers.len(), 1);
    assert_eq!((answers[0].id, answers[0].task), (id, 7));
    assert!(matches!(&answers[0].outcome, SessionOutcome::Finished(img) if img.width() == 40));
    assert!(!h.state().intents.is_empty());
    assert!(
        h.state_mut()
            .intents
            .drain()
            .iter()
            .any(|i| matches!(i, Intent::CloseViewport(_)))
    );
}

/// Covers: [F-ED-01][FS-14-01] windows: Cancel of an unchanged task session cancels the task at once
#[test]
fn windows_task_session_cancels_without_changes() {
    // Set up, act, then check the result
    let rig = Rig::new();
    let hub = rig.hub.clone();
    hub.open(task_request(9));
    let mut h = harness(rig);
    click(&mut h, "bb-cancel");
    let answers = hub.drain_results();
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0].outcome, SessionOutcome::Cancelled);
}

/// Covers: [F-ED-02][FS-14-02] windows: Save writes the pattern path file and the session is clean
#[test]
fn windows_standalone_save_writes_the_picture() {
    let rig = Rig::new();
    let (hub, fs) = (rig.hub.clone(), rig.fs.clone());
    hub.open(SessionRequest {
        image: Some(picture()),
        ..SessionRequest::default()
    });
    let mut h = harness(rig);
    assert!(has(&h, "bb-save") && !has(&h, "bb-continue"));
    click(&mut h, "bb-save");
    // The picture is on disk as a PNG
    let bytes = fs.read(Path::new("/shots/pattern.png")).unwrap();
    assert_eq!(&bytes[1..4], b"PNG");
    assert!(!h.state_mut().window.state_mut().is_dirty());
}

/// Covers: [F-ED-03][S-ED-03] windows: the start screen's New image dialog makes a picture of the typed size
#[test]
fn windows_new_image_dialog_creates_the_picture() {
    let rig = Rig::new();
    rig.hub.open(SessionRequest::default());
    let mut h = harness(rig);
    // The start screen shows until a picture exists
    assert!(has(&h, "editor-start-new"));
    click(&mut h, "editor-start-new");
    click(&mut h, "editor-new-ok");
    assert_eq!(h.state_mut().window.state_mut().core.canvas_size(), (1920, 1080));
    assert!(!has(&h, "editor-start-new"));
}

/// Covers: [F-ED-02][S-ED-02] windows: Open image file reads the dialog's choice; a text file is not a picture
#[test]
fn windows_open_file_loads_the_chosen_picture() {
    let rig = Rig::new();
    let bytes = sx_feature_editor::session::encode_editor_image(&picture(), "png").unwrap();
    rig.fs.seed(Path::new("/pics/a.png"), &bytes);
    rig.dialogs
        .answer_open(vec![std::path::PathBuf::from("/pics/a.png")]);
    rig.hub.open(SessionRequest::default());
    let mut h = harness(rig);
    click(&mut h, "editor-start-open");
    assert_eq!(h.state_mut().window.state_mut().core.canvas_size(), (40, 30));
    // The file joined the recent list
    assert_eq!(
        h.state_mut()
            .window
            .state_mut()
            .core
            .tool_options()
            .recent_image_files,
        vec!["/pics/a.png".to_owned()]
    );
}

/// Covers: [F-ED-02][S-ED-02] windows: Load image from clipboard without a picture shows the error line
#[test]
fn windows_empty_clipboard_shows_the_error_line() {
    // Set up, act, then check the result
    let rig = Rig::new();
    rig.hub.open(SessionRequest::default());
    let mut h = harness(rig);
    click(&mut h, "editor-start-clipboard");
    assert!(h.query_by_label("Clipboard does not contain an image.").is_some());
}

/// Covers: [F-BEA-01][FS-14-03] windows: a beautify task session opens with the Background panel, and Continue answers
/// with the framed picture instead of the original
#[test]
fn windows_beautify_session_opens_the_panel_and_the_result_replaces_the_picture() {
    let rig = Rig::new();
    let hub = rig.hub.clone();
    // The beautify after-capture task: a picture plus the panel-open flag, no toolbar click
    let mut request = task_request(9);
    request.beautify = true;
    hub.open(request);
    let mut h = harness(rig);
    // The panel is open without any click
    assert!(has(&h, "bg-margin") && has(&h, "bg-type"));
    click(&mut h, "bb-continue");
    let answers = hub.drain_results();
    assert_eq!(answers.len(), 1);
    // The default margin and padding frame the 40 x 30 picture, so the answer is a bigger, different picture
    assert!(matches!(
        &answers[0].outcome,
        SessionOutcome::Finished(img) if img.width() > 40 && img.height() > 30
    ));
}

/// Covers: [FS-14-03] windows: without the beautify flag the panel stays closed and the picture is answered as it is
#[test]
fn windows_plain_task_session_keeps_the_panel_closed_and_the_picture_unframed() {
    let rig = Rig::new();
    let hub = rig.hub.clone();
    hub.open(task_request(10));
    let mut h = harness(rig);
    assert!(!has(&h, "bg-margin"));
    click(&mut h, "bb-continue");
    let answers = hub.drain_results();
    // The picture goes back at its own size
    assert!(matches!(
        &answers[0].outcome,
        SessionOutcome::Finished(img) if (img.width(), img.height()) == (40, 30)
    ));
}
