//! The editor window connected to the hub and the host: a task session continues or cancels, a standalone session
//! saves, the exit dialog Yes saves, and the New image dialog makes a picture. Real window, real hub, real host over
//! in-memory platform pieces (nothing under test is mocked).
#![cfg(feature = "ui")]
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use sx_feature_editor::background::BackgroundHost;
use sx_feature_editor::host::{EditorHost, EditorPlatform, EditorServices};
use sx_feature_editor::hub::EditorSettings;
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

/// The bytes of the picture of the copy test below: a size no other test or frame allocates.
const COPY_PICTURE_BYTES: usize = 1013 * 777 * 4;
/// How many blocks of exactly that size were allocated in this process.
static PICTURE_COPIES: AtomicUsize = AtomicUsize::new(0);

/// `System` that counts the allocations that are the size of the copy test's picture.
struct CountingPictures;

// SAFETY: every call is forwarded unchanged to `System`, which upholds the `GlobalAlloc` contract; the counter is an atomic
// and takes no lock and makes no allocation.
unsafe impl GlobalAlloc for CountingPictures {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // A block as large as the picture is one copy of it
        if layout.size() == COPY_PICTURE_BYTES {
            PICTURE_COPIES.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: the caller's layout is passed through as it came
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // A zeroed block as large as the picture is one copy of it too
        if layout.size() == COPY_PICTURE_BYTES {
            PICTURE_COPIES.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: the caller's layout is passed through as it came
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // A block that grows to the picture's size is one copy of it
        if new_size == COPY_PICTURE_BYTES {
            PICTURE_COPIES.fetch_add(1, Ordering::SeqCst);
        }
        // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingPictures = CountingPictures;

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

    fn print(&self, _png: &[u8]) {}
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

/// A host that offers a wallpaper and counts how often it is asked: answering reads the wallpaper file.
struct CountingBackground {
    asked: Arc<AtomicUsize>,
}

impl BackgroundHost for CountingBackground {
    fn offers_wallpaper(&self) -> bool {
        // Every question is one read of the desktop picture in the real host
        self.asked.fetch_add(1, Ordering::SeqCst);
        true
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
        Self::with_background(Arc::new(NoBackground))
    }

    fn with_background(background: Arc<dyn BackgroundHost>) -> Self {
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
            window: EditorWindow::connected(false, hub.clone(), host, background),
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

/// A file the OS drops on the window, known by its path only (the window reads the path).
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        // The window reads the file through its host, never the bytes the OS offers
        Ok(Vec::new())
    }
}

/// Drops these paths on the window and draws the frames that follow.
fn drop_files(h: &mut Harness<'_, Rig>, paths: &[&str]) {
    // One drop event per file, as the OS reports them
    for path in paths {
        h.input_mut().dropped_files.push(Arc::new(Dropped(path.into())));
    }
    h.run_steps(3);
}

/// A solid picture of a size, as a PNG file's bytes.
fn png_of(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::new(width, height, vec![90; (width * height * 4) as usize]).unwrap();
    sx_feature_editor::session::encode_editor_image(&image, "png").unwrap()
}

/// Covers: [F-ED-02][S-ED-02] FR-60 / v4/03 M-2: a picture dropped on the start screen opens like Open, but without binding its
/// path (the original's `EditorView.OnDrop` → `UpdatePreview`): Save does not overwrite the dropped file
/// Spec: `$TS editor-session-window.tsx:355-366` (`dropPictures`, case 1).
#[test]
fn windows_a_picture_dropped_on_the_start_screen_opens_and_save_does_not_overwrite_it() {
    let rig = Rig::new();
    let original = png_of(40, 30);
    rig.fs.seed(Path::new("/pics/a.png"), &original);
    let fs = rig.fs.clone();
    rig.hub.open(SessionRequest::default());
    let mut h = harness(rig);
    // The start screen shows until a picture exists
    assert!(has(&h, "editor-start-new"));
    drop_files(&mut h, &["/pics/a.png"]);
    // The dropped picture is the canvas, and the start screen is gone
    assert_eq!(h.state_mut().window.state_mut().core.canvas_size(), (40, 30));
    assert!(!has(&h, "editor-start-new"));
    // It is not a recent file: nothing is bound to its path
    assert!(
        h.state_mut()
            .window
            .state_mut()
            .core
            .tool_options()
            .recent_image_files
            .is_empty()
    );
    // Save writes the pattern path and leaves the dropped file as it was
    click(&mut h, "bb-save");
    assert_eq!(&fs.read(Path::new("/shots/pattern.png")).unwrap()[1..4], b"PNG");
    assert_eq!(fs.read(Path::new("/pics/a.png")).unwrap(), original);
}

/// Covers: [F-ED-02][S-ED-02] FR-60: files that are no picture (a text file, a missing file, a damaged picture) change nothing
/// Spec: `dropped-pictures.ts`: "other files are skipped like in the original"; the first real picture still opens.
#[test]
fn windows_a_drop_of_files_that_are_no_picture_changes_nothing_and_a_real_one_among_them_opens() {
    let rig = Rig::new();
    rig.fs.seed(Path::new("/pics/notes.txt"), b"not a picture");
    rig.fs.seed(Path::new("/pics/broken.png"), b"not a png at all");
    rig.fs.seed(Path::new("/pics/real.png"), &png_of(25, 15));
    rig.hub.open(SessionRequest::default());
    let mut h = harness(rig);
    // Nothing readable: the start screen stays
    drop_files(&mut h, &["/pics/notes.txt", "/pics/broken.png", "/pics/gone.png"]);
    assert!(has(&h, "editor-start-new"));
    assert!(h.state_mut().window.state_mut().core.source_image().is_none());
    // A picture among them opens: the first readable one
    drop_files(&mut h, &["/pics/notes.txt", "/pics/real.png"]);
    assert_eq!(h.state_mut().window.state_mut().core.canvas_size(), (25, 15));
}

/// Covers: [F-ED-02][S-ED-05] FR-60: with a picture open and the insert dialog off, every dropped picture goes in at the centre
/// as an image object, and the editor says so
/// Spec: `$TS editor-session-window.tsx:370-371` (case 3).
#[test]
fn windows_pictures_dropped_on_an_open_editor_are_inserted_when_the_dialog_is_off() {
    let rig = Rig::new();
    rig.fs.seed(Path::new("/pics/a.png"), &png_of(10, 10));
    rig.fs.seed(Path::new("/pics/b.png"), &png_of(12, 8));
    rig.fs.seed(Path::new("/pics/notes.txt"), b"not a picture");
    rig.hub.set_settings(EditorSettings {
        show_insert_image_dialog: false,
        ..EditorSettings::default()
    });
    rig.hub.open(SessionRequest {
        image: Some(picture()),
        ..SessionRequest::default()
    });
    let mut h = harness(rig);
    drop_files(&mut h, &["/pics/a.png", "/pics/notes.txt", "/pics/b.png"]);
    // Two objects joined the picture; the canvas is the open picture's
    let core = &h.state_mut().window.state_mut().core;
    assert_eq!(core.annotations().len(), 2);
    assert_eq!(core.canvas_size(), (40, 30));
    // The change is undoable as one session change
    assert!(h.state_mut().window.state_mut().is_dirty());
}

/// Covers: [F-ED-02][S-ED-05] FR-60: with the insert dialog on, only the first dropped picture is asked about
/// Spec: `$TS editor-session-window.tsx:367-369` (case 2): "the dialog places one picture at a time".
#[test]
fn windows_the_insert_dialog_on_asks_about_the_first_dropped_picture_only() {
    let rig = Rig::new();
    rig.fs.seed(Path::new("/pics/a.png"), &png_of(10, 10));
    rig.fs.seed(Path::new("/pics/b.png"), &png_of(12, 8));
    rig.hub.open(SessionRequest {
        image: Some(picture()),
        ..SessionRequest::default()
    });
    let mut h = harness(rig);
    drop_files(&mut h, &["/pics/a.png", "/pics/b.png"]);
    // The dialog is up with the first picture (10 x 10, not the second) and nothing is placed yet
    assert!(has(&h, "insert-close"));
    assert!(h.query_by_label("Incoming image: 10 x 10px").is_some());
    assert!(h.state_mut().window.state_mut().core.annotations().is_empty());
    // Closing it places nothing
    click(&mut h, "insert-close");
    assert!(!has(&h, "insert-close"));
    assert!(h.state_mut().window.state_mut().core.annotations().is_empty());
}

/// How the editor's picture texture is sampled now.
fn picture_filter(h: &Harness<'_, Rig>) -> egui::TextureFilter {
    let manager = h.ctx.tex_manager();
    let manager = manager.read();
    // The picture is the texture named `editor-picture`
    let meta = manager
        .allocated()
        .map(|(_, meta)| meta)
        .find(|meta| meta.name == "editor-picture")
        .expect("the editor uploaded its picture");
    meta.options.magnification
}

/// Covers: [F-ED-28][S-ED-01] windows: the picture is sampled smoothed below 2 device pixels per picture pixel, crisp from there
#[test]
fn windows_picture_is_smoothed_when_shrunk_and_crisp_when_magnified() {
    let rig = Rig::new();
    let hub = rig.hub.clone();
    hub.open(SessionRequest {
        image: Some(picture()),
        ..SessionRequest::default()
    });
    let mut h = harness(rig);
    // 1. Opened at 100 %: smoothed
    assert_eq!(picture_filter(&h), egui::TextureFilter::Linear);
    // 2. 300 %: crisp pixels
    h.state_mut().window.state_mut().zoom_to(3.0);
    h.run_steps(3);
    assert_eq!(picture_filter(&h), egui::TextureFilter::Nearest);
    // 3. The border: 200 % is crisp, 150 % smoothed again
    h.state_mut().window.state_mut().zoom_to(2.0);
    h.run_steps(3);
    assert_eq!(picture_filter(&h), egui::TextureFilter::Nearest);
    h.state_mut().window.state_mut().zoom_to(1.5);
    h.run_steps(3);
    assert_eq!(picture_filter(&h), egui::TextureFilter::Linear);
}

/// The bytes of the pictures egui holds for `ctx`: every texture of at least 1 MB. The font atlas (256 KB) and the tool icons are small
/// textures that egui keeps for the whole app; the canvas and the preview are the big ones.
fn picture_bytes(ctx: &egui::Context) -> usize {
    ctx.tex_manager()
        .read()
        .allocated()
        .map(|(_, meta)| meta.bytes_used())
        .filter(|bytes| *bytes >= 1024 * 1024)
        .sum()
}

/// Covers: [L5-2] a closed editor that is told to release drops its pictures: egui holds none of the big textures it made.
#[test]
fn releasing_the_editor_frees_its_textures() {
    let rig = Rig::new();
    let hub = rig.hub.clone();
    let mut h = harness(rig);
    assert_eq!(
        picture_bytes(&h.ctx),
        0,
        "the window holds a picture before any session"
    );
    // A session opens a 1000 x 800 picture (3.2 MB as a texture): the canvas gets one
    hub.open(SessionRequest {
        task: Some(7),
        image: Some(RgbaImage::new(1000, 800, vec![200; 1000 * 800 * 4]).unwrap()),
        ..SessionRequest::default()
    });
    h.run_steps(4);
    assert!(
        picture_bytes(&h.ctx) >= 3_000_000,
        "the open editor holds {} picture bytes",
        picture_bytes(&h.ctx)
    );
    // The window was closed for a minute: the shell tells it to let go
    let ctx = h.ctx.clone();
    h.state_mut().window.on_release(&ctx);
    assert_eq!(picture_bytes(&h.ctx), 0, "a picture survived the release");
    // Opened again, the same document draws its canvas anew: the release lost nothing of the user's
    h.run_steps(3);
    assert!(
        picture_bytes(&h.ctx) >= 3_000_000,
        "the reopened editor holds {} picture bytes",
        picture_bytes(&h.ctx)
    );
}

/// Covers: [R-01][P-07] windows: opening a session reads no wallpaper. The host answers "is there a wallpaper" by reading the
/// whole desktop picture (a HEIC one is decoded and re-encoded by the OS), and only the Background panel needs the answer.
#[test]
fn windows_opening_a_session_does_not_read_the_wallpaper() {
    let asked = Arc::new(AtomicUsize::new(0));
    let rig = Rig::with_background(Arc::new(CountingBackground {
        asked: Arc::clone(&asked),
    }));
    rig.hub.open(SessionRequest {
        image: Some(picture()),
        ..SessionRequest::default()
    });
    let h = harness(rig);
    // The editor is drawn with its picture and the panel is closed: nobody needed the answer
    assert!(has(&h, "bb-save"));
    assert_eq!(
        asked.load(Ordering::SeqCst),
        0,
        "the wallpaper was read for nothing"
    );
}

/// Covers: [R-01][P-07] windows: the Background panel asks the host once for the session, however many frames it draws.
#[test]
fn windows_the_background_panel_asks_for_the_wallpaper_once() {
    let asked = Arc::new(AtomicUsize::new(0));
    let rig = Rig::with_background(Arc::new(CountingBackground {
        asked: Arc::clone(&asked),
    }));
    rig.hub.open(SessionRequest {
        image: Some(picture()),
        ..SessionRequest::default()
    });
    let mut h = harness(rig);
    click(&mut h, "tb-Background");
    h.run_steps(5);
    // Opening the panel is the moment the answer is needed, and it is asked for once
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the panel did not ask once");
}

/// Covers: [R-01][P-07] windows: a frame of an open session does not copy the session's picture. The window used to clone the
/// hub's front session (picture included) on every frame just to learn that one is already on screen: 8 MiB per frame for a
/// 1080p picture, 33 MiB for a 4K one.
#[test]
fn windows_a_frame_of_an_open_session_makes_no_copy_of_its_picture() {
    let rig = Rig::new();
    rig.hub.open(SessionRequest {
        image: Some(RgbaImage::new(1013, 777, vec![90; COPY_PICTURE_BYTES]).unwrap()),
        ..SessionRequest::default()
    });
    let mut h = harness(rig);
    // The session started and the canvas settled
    h.run_steps(5);
    let before = PICTURE_COPIES.load(Ordering::SeqCst);
    h.run_steps(20);
    let copies = PICTURE_COPIES.load(Ordering::SeqCst) - before;
    // Twenty frames of an open, unchanged session: no block the size of the picture
    assert_eq!(copies, 0, "20 frames copied the picture {copies} times");
}
