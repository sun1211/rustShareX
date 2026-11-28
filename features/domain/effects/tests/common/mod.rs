//! A host over the real packaging service on the in-memory file system; it records what the screen asked the machine.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use sx_effects::ImagePreset;
use sx_feature_effects::host::{BrowseKind, EffectsHost};
use sx_feature_effects::service::{EffectsFiles, PackStatus, PackagerDefaults};
use sx_platform::fake::MemoryFileSystem;
use sx_raster::RgbaImage;

/// The image effects folder of the tests.
pub const FOLDER: &str = "/fx";

/// What the host was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    OpenFolder(String),
    OpenPage,
    OpenImage,
    CopyImage,
    Stage,
    Save(Option<String>),
    Browse(BrowseKind),
}

/// The recording host.
pub struct FakeHost {
    pub fs: Arc<MemoryFileSystem>,
    pub files: EffectsFiles,
    pub calls: RefCell<Vec<Call>>,
    pub picked: RefCell<Option<String>>,
}

impl FakeHost {
    pub fn new() -> Self {
        let fs = Arc::new(MemoryFileSystem::new());
        fs.seed(Path::new("/fx/.keep"), b"");
        Self {
            files: EffectsFiles::new(fs.clone(), FOLDER),
            fs,
            calls: RefCell::new(Vec::new()),
            picked: RefCell::new(None),
        }
    }

    /// The bytes of a file of the in-memory system.
    pub fn fs_read(&self, path: &str) -> Vec<u8> {
        use sx_platform::fs::FileSystem;
        self.fs.read(Path::new(path)).unwrap()
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }
}

impl EffectsHost for FakeHost {
    fn packager_defaults(&self, preset_name: &str) -> PackagerDefaults {
        self.files.defaults(preset_name)
    }
    fn package(&self, preset: &ImagePreset, assets: &str, output: &str, overwrite: bool) -> PackStatus {
        self.files.package(preset, assets, output, overwrite)
    }
    fn import_package(&self, path: &str) -> Result<ImagePreset, &'static str> {
        self.files.import(Path::new(path))
    }
    fn browse(&self, kind: BrowseKind, _current: &str) -> Option<String> {
        self.calls.borrow_mut().push(Call::Browse(kind));
        self.picked.borrow().clone()
    }
    fn open_folder(&self, path: &str) {
        self.calls.borrow_mut().push(Call::OpenFolder(path.to_owned()));
    }
    fn open_page(&self) {
        self.calls.borrow_mut().push(Call::OpenPage);
    }
    fn load_image(&self, _path: &str) -> Option<RgbaImage> {
        None
    }
    fn open_image(&self, _image: &RgbaImage) {
        self.calls.borrow_mut().push(Call::OpenImage);
    }
    fn copy_image(&self, _image: &RgbaImage) {
        self.calls.borrow_mut().push(Call::CopyImage);
    }
    fn stage_image(&self, _image: &RgbaImage) -> Option<String> {
        self.calls.borrow_mut().push(Call::Stage);
        Some("/tmp-staged/image-effects-result.png".to_owned())
    }
    fn save_image(&self, _image: &RgbaImage, start: Option<&str>) -> Option<String> {
        self.calls.borrow_mut().push(Call::Save(start.map(str::to_owned)));
        Some("/out/result.png".to_owned())
    }
}
