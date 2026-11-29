//! The data tools' edge over the platform traits: files for the metadata tool, the folder lister, the hash reader, the
//! QR capture environment, the dialogs and the upload hand-over. The rules live in the services; this only adapts IO.
//!
//! Original: `MetadataReader`/`MetadataStripper` file access, `DirectoryIndexer`, `HashChecker`, `QRCodeForm`.

use super::host::ToolsIo;
use super::hub::DataToolsHub;
use crate::indexer::service::IndexEnv;
use crate::metadata::service::{MetadataFiles, OpenedFile};
use crate::ocr::real::RegionPng;
use crate::qr::service::QrEnv;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::cancel::CancelToken;
use sx_metadata::{MetadataFileInfo, MetadataSource, Patch};
use sx_platform::bundle::Platform;
use sx_platform::capture::{DisplayCaptureRequest, ScreenCapturer};
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::fs::FileSystem;
use sx_platform::time::Clock;
use sx_raster::RgbaImage;
use sx_tools_data::hash::{HashFile, HashFileSource};
use sx_tools_data::indexer::{IndexerEntry, IndexerSource, ListError};

/// Bytes per chunk the hash reader hands over.
const CHUNK: usize = 1 << 20;

/// Locks, treating poison as still usable.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Random access to a file on disk.
struct DiskSource {
    file: Mutex<File>,
    size: u64,
}

impl MetadataSource for DiskSource {
    fn size(&self) -> u64 {
        self.size
    }

    fn read(&self, offset: u64, length: u64) -> Vec<u8> {
        let mut file = lock(&self.file);
        // A failed seek reads as the end of the file
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return Vec::new();
        }
        let mut out = Vec::new();
        // `take` bounds the read to the asked length; a read error keeps what arrived
        let _ = Read::by_ref(&mut *file).take(length).read_to_end(&mut out);
        out
    }
}

/// Milliseconds since the epoch of a file time.
fn millis(time: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    let since = time.ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(since.as_millis()).ok()
}

/// Metadata files on the local disk.
pub struct DiskMetadataFiles {
    clock: Arc<dyn Clock>,
}

impl DiskMetadataFiles {
    /// Files read with the local offset of `clock`.
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self { clock }
    }
}

impl MetadataFiles for DiskMetadataFiles {
    fn open(&self, path: &str) -> Option<OpenedFile> {
        // A missing file or a folder is not openable
        let file = File::open(path).ok()?;
        let meta = file.metadata().ok().filter(|m| m.is_file())?;
        let name = Path::new(path).file_name()?.to_string_lossy().into_owned();
        // The extension keeps its dot, as the reader expects
        let extension = Path::new(path)
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let info = MetadataFileInfo {
            name,
            extension,
            created_ms: millis(meta.created()),
            modified_ms: millis(meta.modified()),
            offset_minutes: self.clock.utc_offset_minutes(),
        };
        Some(OpenedFile {
            source: Box::new(DiskSource {
                file: Mutex::new(file),
                size: meta.len(),
            }),
            info,
        })
    }

    fn rewrite(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        // Written beside the file first, then moved over it, so a failed write never damages the original
        let target = PathBuf::from(path);
        let mut temp = target.clone().into_os_string();
        temp.push(".sxtmp");
        let temp = PathBuf::from(temp);
        std::fs::write(&temp, bytes).map_err(|e| e.to_string())?;
        // A failed move removes the temporary file so nothing is left behind
        std::fs::rename(&temp, &target).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            e.to_string()
        })
    }

    fn patch(&self, path: &str, patches: &[Patch]) -> Result<(), String> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        // The writes go in order, each at its own offset
        for patch in patches {
            // Each case has its own outcome
            let (offset, bytes) = match patch {
                Patch::Bytes { offset, bytes } => (*offset, bytes.clone()),
                Patch::Zeros { offset, count } => (*offset, vec![0u8; usize::try_from(*count).unwrap_or(0)]),
            };
            file.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            file.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        file.flush().map_err(|e| e.to_string())
    }
}

/// Folder listing over the platform file system; hidden means a leading dot (macOS and Linux).
pub struct FsIndexerSource {
    fs: Arc<dyn FileSystem>,
}

impl FsIndexerSource {
    /// A lister over `fs`.
    pub fn new(fs: Arc<dyn FileSystem>) -> Self {
        Self { fs }
    }
}

impl IndexerSource for FsIndexerSource {
    fn list(&self, folder: &str) -> Result<Vec<IndexerEntry>, ListError> {
        let entries = self.fs.list(Path::new(folder)).map_err(|_| ListError)?;
        // Each entry is statted for its size; one that vanished meanwhile is skipped
        Ok(entries
            .into_iter()
            .filter_map(|entry| {
                let stat = self.fs.stat(&Path::new(folder).join(&entry.name)).ok()?;
                Some(IndexerEntry {
                    is_hidden: entry.name.starts_with('.'),
                    name: entry.name,
                    is_directory: entry.is_dir,
                    size: stat.size,
                })
            })
            .collect())
    }

    fn join(&self, folder: &str, name: &str) -> String {
        Path::new(folder).join(name).to_string_lossy().into_owned()
    }
}

/// A file read in chunks.
struct DiskHashFile {
    file: File,
    size: u64,
}

impl HashFile for DiskHashFile {
    fn size(&self) -> u64 {
        self.size
    }

    fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, String> {
        let mut buffer = vec![0u8; CHUNK];
        let read = self.file.read(&mut buffer).map_err(|e| e.to_string())?;
        // Zero bytes is the end of the file
        if read == 0 {
            return Ok(None);
        }
        buffer.truncate(read);
        Ok(Some(buffer))
    }
}

/// Files of the local disk for the hash checker.
pub struct DiskHashFiles;

impl HashFileSource for DiskHashFiles {
    fn open(&self, path: &str) -> Option<Box<dyn HashFile>> {
        // Only an existing file is hashable
        let file = File::open(path).ok()?;
        let size = file.metadata().ok().filter(|m| m.is_file())?.len();
        Some(Box::new(DiskHashFile { file, size }))
    }
}

/// Writes a generated file into `dir` and queues it for the upload pipeline.
#[derive(Clone)]
pub struct UploadHandOver {
    fs: Arc<dyn FileSystem>,
    clock: Arc<dyn Clock>,
    dir: PathBuf,
    hub: DataToolsHub,
}

impl UploadHandOver {
    /// A hand-over writing into `dir`.
    pub fn new(fs: Arc<dyn FileSystem>, clock: Arc<dyn Clock>, dir: PathBuf, hub: DataToolsHub) -> Self {
        Self { fs, clock, dir, hub }
    }

    /// Persists `bytes` as `<stem>-<ms>.<extension>` and queues it (the file exists before the task, §11.4).
    fn hand_over(&self, stem: &str, extension: &str, bytes: &[u8]) {
        let name = format!(
            "{stem}-{}.{}",
            self.clock.now_ms(),
            extension.trim_start_matches('.')
        );
        let path = self.dir.join(name);
        // A folder that cannot be made or a write that fails queues nothing
        if self.fs.create_dir_all(&self.dir).is_err() || self.fs.write_atomic(&path, bytes, false).is_err() {
            return;
        }
        self.hub.push_upload(path.to_string_lossy().into_owned());
    }
}

impl IndexEnv for UploadHandOver {
    fn now_ms(&self) -> i64 {
        i64::try_from(self.clock.now_ms()).unwrap_or(0)
    }

    fn upload_text(&self, text: &str, extension: &str) {
        self.hand_over("index", extension, text.as_bytes());
    }
}

/// The QR tool's screen access and upload hand-over.
pub struct PlatformQrEnv {
    capturer: Arc<dyn ScreenCapturer>,
    region: Arc<dyn RegionPng>,
    upload: UploadHandOver,
}

impl PlatformQrEnv {
    /// An environment over `platform`; regions come from `region`.
    pub fn new(platform: &Platform, region: Arc<dyn RegionPng>, upload: UploadHandOver) -> Self {
        Self {
            capturer: Arc::clone(&platform.capturer),
            region,
            upload,
        }
    }
}

impl QrEnv for PlatformQrEnv {
    fn capture_screen(&self) -> Option<RgbaImage> {
        // A refused capture (no permission) scans nothing
        let frames = self
            .capturer
            .capture_displays(&DisplayCaptureRequest::default(), &CancelToken::default())
            .ok()?;
        let frame = frames.into_iter().next()?;
        RgbaImage::new(frame.image.width, frame.image.height, frame.image.data.to_vec()).ok()
    }

    fn capture_region(&self) -> Option<RgbaImage> {
        // A cancelled selection or a picture that does not decode scans nothing
        let png = self.region.region_png()?;
        sx_codecs::decode_image(&png, false).ok()
    }

    fn run_image_task(&self, png: &[u8]) {
        self.upload.hand_over("qrcode", "png", png);
    }
}

/// The user questions over the platform dialogs; messages go to `on_message`.
pub struct PlatformToolsIo {
    dialogs: Arc<dyn Dialogs>,
    clipboard: Arc<dyn Clipboard>,
    on_message: Box<dyn Fn(&str) + Send + Sync>,
}

impl PlatformToolsIo {
    /// Questions over `dialogs`, text copies over `clipboard`; `on_message` shows what the tools say.
    pub fn new(
        dialogs: Arc<dyn Dialogs>,
        clipboard: Arc<dyn Clipboard>,
        on_message: Box<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        Self {
            dialogs,
            clipboard,
            on_message,
        }
    }

    /// Options with a title only.
    fn options(title: &str, file_name: Option<&str>) -> FileDialogOptions {
        FileDialogOptions {
            title: title.to_owned(),
            directory: None,
            extensions: Vec::new(),
            file_name: file_name.map(str::to_owned),
        }
    }
}

impl ToolsIo for PlatformToolsIo {
    fn pick_file(&self) -> Option<String> {
        // A failed or cancelled dialog is a cancel
        let picked = self
            .dialogs
            .open_files(&Self::options("Select file", None))
            .ok()?;
        picked.first().map(|p| p.to_string_lossy().into_owned())
    }

    fn pick_folder(&self) -> Option<String> {
        let picked = self
            .dialogs
            .pick_folder(&Self::options("Select folder", None))
            .ok()??;
        Some(picked.to_string_lossy().into_owned())
    }

    fn pick_save(&self, suggested: &str) -> Option<String> {
        let picked = self
            .dialogs
            .save_file(&Self::options("Save as", Some(suggested)))
            .ok()??;
        Some(picked.to_string_lossy().into_owned())
    }

    fn say(&self, text: &str) {
        (self.on_message)(text);
    }

    fn copy_text(&self, text: &str) {
        // A clipboard that refuses is not worth interrupting the user for
        let _ = self.clipboard.write_text(text);
    }
}

/// The data tools over `platform`: generated files for upload go into `upload_dir`, regions come from `region`, and
/// `on_message` shows what the tools say.
pub fn platform_tools(
    platform: &Platform,
    upload_dir: PathBuf,
    region: Arc<dyn RegionPng>,
    on_message: Box<dyn Fn(&str) + Send + Sync>,
) -> super::host::DataTools {
    // The steps below run in order in `platform_tools`
    // Each step feeds the next one in `platform_tools`
    use crate::hash::host::HashHost;
    use crate::indexer::service::IndexerService;
    use crate::metadata::service::MetadataService;
    use crate::qr::service::QrService;
    use sx_platform::time::SystemClock;
    use sx_tools_data::hash::HashCheckSession;
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let hub = DataToolsHub::new();
    let hand_over = UploadHandOver::new(
        Arc::clone(&platform.fs),
        Arc::clone(&clock),
        upload_dir,
        hub.clone(),
    );
    let env = PlatformQrEnv::new(platform, region, hand_over.clone());
    // Each hash session counts its own milliseconds from the start of the check
    let hash_clock = Arc::clone(&clock);
    let factory: crate::hash::host::SessionFactory = Arc::new(move |path: &str| {
        let clock = Arc::clone(&hash_clock);
        HashCheckSession::new(Box::new(DiskHashFiles), Box::new(move || clock.now_ms()), path)
    });
    super::host::DataTools::new(
        hub,
        QrService::new(
            Arc::clone(&platform.fs),
            Arc::clone(&platform.clipboard),
            Arc::new(env),
        ),
        HashHost::new(factory, ""),
        MetadataService::new(Arc::new(DiskMetadataFiles::new(Arc::clone(&clock)))),
        IndexerService::new(
            Arc::clone(&platform.fs),
            Arc::new(FsIndexerSource::new(Arc::clone(&platform.fs))),
            Arc::new(hand_over),
        ),
        Arc::new(PlatformToolsIo::new(
            Arc::clone(&platform.dialogs),
            Arc::clone(&platform.clipboard),
            on_message,
        )),
    )
}
