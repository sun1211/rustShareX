//! The data tools over real adapters for the window tests: real files on disk for the hash and metadata tools, a
//! memory file system for the QR and indexer tools, scripted pickers.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use sx_feature_tools_data::DataTools;
use sx_feature_tools_data::data_tools::real::{
    DiskHashFiles, DiskMetadataFiles, FsIndexerSource, UploadHandOver,
};
use sx_feature_tools_data::data_tools::{DataToolsHub, ToolsIo};
use sx_feature_tools_data::hash::host::HashHost;
use sx_feature_tools_data::indexer::service::IndexerService;
use sx_feature_tools_data::metadata::service::MetadataService;
use sx_feature_tools_data::qr::service::{QrEnv, QrService};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_platform::fake::{FakeClock, MemoryFileSystem, RecordingClipboard};
use sx_platform::time::Clock;
use sx_raster::RgbaImage;
use sx_tools_data::hash::HashCheckSession;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the pickers answer and what the tools said; everything is recorded.
#[derive(Default)]
pub struct ScriptIo {
    pub file: Mutex<Option<String>>,
    pub folder: Mutex<Option<String>>,
    pub save: Mutex<Option<String>>,
    pub said: Mutex<Vec<String>>,
    pub copied: Mutex<Vec<String>>,
}

impl ToolsIo for ScriptIo {
    fn pick_file(&self) -> Option<String> {
        self.file.lock().unwrap().clone()
    }
    fn pick_folder(&self) -> Option<String> {
        self.folder.lock().unwrap().clone()
    }
    fn pick_save(&self, _suggested: &str) -> Option<String> {
        self.save.lock().unwrap().clone()
    }
    fn say(&self, text: &str) {
        self.said.lock().unwrap().push(text.to_owned());
    }
    fn copy_text(&self, text: &str) {
        self.copied.lock().unwrap().push(text.to_owned());
    }
}

/// A screen with nothing on it that records the pictures handed to the image task pipeline.
#[derive(Default, Clone)]
pub struct EmptyScreen {
    pub tasks: Arc<Mutex<Vec<Vec<u8>>>>,
}

impl QrEnv for EmptyScreen {
    fn capture_screen(&self) -> Option<RgbaImage> {
        None
    }
    fn capture_region(&self) -> Option<RgbaImage> {
        None
    }
    fn run_image_task(&self, png: &[u8]) {
        self.tasks.lock().unwrap().push(png.to_vec());
    }
}

/// Everything a window test touches.
pub struct Fixture {
    pub tools: DataTools,
    pub io: Arc<ScriptIo>,
    pub fs: Arc<MemoryFileSystem>,
    pub clipboard: RecordingClipboard,
    pub screen: EmptyScreen,
    pub dir: PathBuf,
}

/// A fresh fixture; `name` keeps each test's disk folder apart.
pub fn fixture(name: &str) -> Fixture {
    // The steps below run in order in `fixture`
    // Each step feeds the next one in `fixture`
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("data-tools-ui")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let io = Arc::new(ScriptIo::default());
    let screen = EmptyScreen::default();
    let fs = Arc::new(MemoryFileSystem::new());
    let clipboard = RecordingClipboard::new();
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new(1_700_000_000_000, 0));
    let hub = DataToolsHub::new();
    let hand_over = UploadHandOver::new(fs.clone(), clock.clone(), PathBuf::from("/uploads"), hub.clone());
    let factory: sx_feature_tools_data::hash::host::SessionFactory =
        Arc::new(|path: &str| HashCheckSession::new(Box::new(DiskHashFiles), Box::new(|| 0), path));
    let tools = DataTools::new(
        hub,
        QrService::new(fs.clone(), Arc::new(clipboard.clone()), Arc::new(screen.clone())),
        HashHost::new(factory, ""),
        MetadataService::new(Arc::new(DiskMetadataFiles::new(clock))),
        IndexerService::new(
            fs.clone(),
            Arc::new(FsIndexerSource::new(fs.clone())),
            Arc::new(hand_over),
        ),
        io.clone(),
    );
    Fixture {
        tools,
        io,
        fs,
        clipboard,
        screen,
        dir,
    }
}

impl Fixture {
    /// Writes a file under the fixture's disk folder and returns its path.
    pub fn disk_file(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Puts a file in the memory file system.
    pub fn mem_file(&self, path: &str, bytes: &[u8]) {
        self.fs.seed(Path::new(path), bytes);
    }
}

pub fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-data", sx_feature_tools_data::TOOLS_DATA_EN)
        .unwrap();
    i18n
}

pub fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}
