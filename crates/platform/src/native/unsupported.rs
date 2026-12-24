//! One type that implements every fallible platform trait with `Unsupported` (R1-10 step 4, R1-11 step 4).
//!
//! Original: none. Each native card replaces the stubs of its traits; nothing may silently succeed here.

use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSnapshot, CursorSource, DesktopWallpaper, DisplayCaptureRequest,
    ScreenCapturer, ScreenStream, ScreenStreamRequest, ScreenStreamer, WallpaperReader, WindowCaptureRequest,
};
use crate::clipboard::{Clipboard, ClipboardKind};
use crate::dialogs::{Dialogs, FileDialogOptions};
use crate::displays::{DisplayInfo, Displays, DisplaysSink};
use crate::error::{PlatformError, PlatformResult};
use crate::fs::{DirEntry, FileStat, FileSystem, FileWatcher, WatchHandle, WatchSink, WatchSpec};
use crate::history_db::{HistoryDb, HistoryFilter, HistoryItem, HistoryRecord};
use crate::input::{GlobalHotkeys, HotkeySink, HotkeyStatus, InputHooks, InputSynthesizer, MouseSink};
use crate::integration::{Integration, IntegrationKind};
use crate::launcher::Launcher;
use crate::media::{MediaDevice, MediaDevices, PcmStream, SystemAudio};
use crate::ml::{MlDevice, MlRuntime, MlSession, ModelSource};
use crate::net::{
    FtpAccount, FtpClient, HttpClient, HttpOptions, HttpRequest, HttpResponse, InterfaceCounters,
    MailMessage, NetworkStats, OAuthRedirectReceiver, RedirectListener, RemoteSession, SftpAccount,
    SftpClient, SmtpAccount, SmtpClient,
};
use crate::ocr::{OcrEngine, OcrLanguage, OcrOptions, OcrResult};
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::policy::{PolicyMap, PolicySource};
use crate::print::{PrintSettings, Printer};
use crate::process::{Process, ProcessRunner, SpawnRequest};
use crate::secure_store::SecureStore;
use crate::single_instance::{ArgsSink, InstanceRole, SingleInstance};
use crate::sound::{Sound, SoundPlayer};
use crate::tray::{Tray, TrayMenuItem, TraySink};
use crate::updater::{StagedUpdate, Updater};
use crate::windows::{WindowController, WindowInfo, WindowInspector};
use std::path::{Path, PathBuf};
use sx_contracts::cancel::Cancel;
use sx_contracts::image::{EncodedImage, RgbaImage};
use sx_geometry::{Physical, Point};

/// The stand-in for every platform trait on an OS (or build) that has no native implementation yet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unsupported;

/// The one answer of every method here.
fn no<T>(what: &'static str) -> PlatformResult<T> {
    Err(PlatformError::Unsupported(what))
}

impl FileSystem for Unsupported {
    fn read(&self, _: &Path) -> PlatformResult<Vec<u8>> {
        no("fs.read")
    }
    fn write_atomic(&self, _: &Path, _: &[u8], _: bool) -> PlatformResult<()> {
        no("fs.write")
    }
    fn write_if_absent(&self, _: &Path, _: &[u8]) -> PlatformResult<bool> {
        no("fs.write")
    }
    fn append(&self, _: &Path, _: &[u8]) -> PlatformResult<()> {
        no("fs.append")
    }
    fn copy(&self, _: &Path, _: &Path) -> PlatformResult<()> {
        no("fs.copy")
    }
    fn list(&self, _: &Path) -> PlatformResult<Vec<DirEntry>> {
        no("fs.list")
    }
    fn stat(&self, _: &Path) -> PlatformResult<FileStat> {
        no("fs.stat")
    }
    fn rename(&self, _: &Path, _: &Path) -> PlatformResult<()> {
        no("fs.rename")
    }
    fn delete(&self, _: &Path) -> PlatformResult<()> {
        no("fs.delete")
    }
    fn trash(&self, _: &Path) -> PlatformResult<()> {
        no("fs.trash")
    }
    fn create_dir_all(&self, _: &Path) -> PlatformResult<()> {
        no("fs.mkdir")
    }
    fn free_space(&self, _: &Path) -> PlatformResult<u64> {
        no("fs.freeSpace")
    }
}

impl FileWatcher for Unsupported {
    fn watch(&self, _: &Path, _: &WatchSpec, _: WatchSink) -> PlatformResult<Box<dyn WatchHandle>> {
        no("fs.watch")
    }
}

impl Launcher for Unsupported {
    fn open_url(&self, _: &str) -> PlatformResult<()> {
        no("launcher.url")
    }
    fn open_path(&self, _: &Path) -> PlatformResult<()> {
        no("launcher.path")
    }
    fn reveal(&self, _: &Path) -> PlatformResult<()> {
        no("launcher.reveal")
    }
}

impl ProcessRunner for Unsupported {
    fn spawn(&self, _: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        no("process.spawn")
    }
}

impl Tray for Unsupported {
    fn set_visible(&self, _: bool) -> PlatformResult<()> {
        no("tray")
    }
    fn set_tooltip(&self, _: &str) -> PlatformResult<()> {
        no("tray")
    }
    fn set_menu(&self, _: Vec<TrayMenuItem>) -> PlatformResult<()> {
        no("tray")
    }
    fn set_sink(&self, _: TraySink) -> PlatformResult<()> {
        no("tray")
    }
    fn show_menu(&self) -> PlatformResult<()> {
        no("tray")
    }
}

impl Dialogs for Unsupported {
    fn open_files(&self, _: &FileDialogOptions) -> PlatformResult<Vec<PathBuf>> {
        no("dialogs")
    }
    fn save_file(&self, _: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        no("dialogs")
    }
    fn pick_folder(&self, _: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        no("dialogs")
    }
    fn pick_color(&self, _: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
        no("dialogs")
    }
}

impl SoundPlayer for Unsupported {
    fn play(&self, _: &Sound) -> PlatformResult<()> {
        no("sound")
    }
}

impl Printer for Unsupported {
    fn print(&self, _: &RgbaImage, _: &PrintSettings) -> PlatformResult<()> {
        no("print")
    }
}

impl Integration for Unsupported {
    fn set_enabled(&self, _: IntegrationKind, _: bool) -> PlatformResult<()> {
        no("integration")
    }
    fn is_enabled(&self, _: IntegrationKind) -> PlatformResult<bool> {
        no("integration")
    }
}

impl PolicySource for Unsupported {
    fn read(&self) -> PlatformResult<PolicyMap> {
        no("policy")
    }
}

impl PermissionInspector for Unsupported {
    fn status(&self, _: PermissionKind) -> PlatformResult<PermissionStatus> {
        no("permissions")
    }
    fn request(&self, _: PermissionKind) -> PlatformResult<PermissionStatus> {
        no("permissions")
    }
}

impl SingleInstance for Unsupported {
    fn acquire(&self) -> PlatformResult<InstanceRole> {
        no("singleInstance")
    }
    fn forward(&self, _: Vec<String>) -> PlatformResult<()> {
        no("singleInstance")
    }
    fn set_receiver(&self, _: ArgsSink) -> PlatformResult<()> {
        no("singleInstance")
    }
    fn release(&self) -> PlatformResult<()> {
        no("singleInstance")
    }
}

impl Updater for Unsupported {
    fn stage(&self, _: &str, _: &str, _: &str) -> PlatformResult<StagedUpdate> {
        no("updater")
    }
    fn pending(&self) -> PlatformResult<Option<StagedUpdate>> {
        no("updater")
    }
    fn apply_on_quit(&self) -> PlatformResult<()> {
        no("updater")
    }
}

// Traits of R1-11: capture, input, media, network and data. Every method answers `Unsupported`.

impl Displays for Unsupported {
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>> {
        no("displays")
    }
    fn set_change_sink(&self, _: DisplaysSink) -> PlatformResult<()> {
        no("displays")
    }
}

impl ScreenCapturer for Unsupported {
    fn supports(&self) -> Vec<CaptureSupport> {
        Vec::new()
    }
    fn capture_displays(
        &self,
        _: &DisplayCaptureRequest,
        _: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        no("capture.displays")
    }
    fn capture_window(&self, _: &WindowCaptureRequest, _: &dyn Cancel) -> PlatformResult<CapturedFrame> {
        no("capture.window")
    }
}

impl CursorSource for Unsupported {
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
        no("capture.cursor")
    }
}

impl WallpaperReader for Unsupported {
    fn read(&self) -> PlatformResult<Option<DesktopWallpaper>> {
        no("wallpaper.read")
    }
}

impl WindowInspector for Unsupported {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        no("window.active")
    }
    fn list_windows(&self, _: bool) -> PlatformResult<Vec<WindowInfo>> {
        no("window.list")
    }
}

impl WindowController for Unsupported {
    fn can_set_top_most(&self) -> bool {
        false
    }
    fn set_top_most(&self, _: &str, _: bool) -> PlatformResult<()> {
        no("window.topMost")
    }
    fn set_borderless(&self, _: &str, _: bool) -> PlatformResult<()> {
        no("window.borderless")
    }
    fn set_cursor_position(&self, _: Point<Physical>) -> PlatformResult<()> {
        no("cursor.warp")
    }
}

impl GlobalHotkeys for Unsupported {
    fn register(&self, _: &str, _: &str) -> PlatformResult<()> {
        no("hotkeys.global")
    }
    fn unregister(&self, _: &str) -> PlatformResult<()> {
        no("hotkeys.global")
    }
    fn status(&self, _: &str) -> HotkeyStatus {
        HotkeyStatus::Failed("not supported on this platform".into())
    }
    fn set_sink(&self, _: HotkeySink) -> PlatformResult<()> {
        no("hotkeys.global")
    }
}

impl InputSynthesizer for Unsupported {
    fn scroll(&self, _: Point<Physical>, _: i32) -> PlatformResult<()> {
        no("input.scroll")
    }
    fn key(&self, _: &str) -> PlatformResult<()> {
        no("input.key")
    }
}

impl InputHooks for Unsupported {
    fn start(&self, _: MouseSink) -> PlatformResult<()> {
        no("input.hooks")
    }
    fn stop(&self) -> PlatformResult<()> {
        no("input.hooks")
    }
}

impl Clipboard for Unsupported {
    fn supports(&self) -> Vec<ClipboardKind> {
        Vec::new()
    }
    fn read_text(&self) -> PlatformResult<Option<String>> {
        no("clipboard.text")
    }
    fn write_text(&self, _: &str) -> PlatformResult<()> {
        no("clipboard.text")
    }
    fn read_image(&self) -> PlatformResult<Option<EncodedImage>> {
        no("clipboard.image")
    }
    fn write_image(&self, _: &[u8]) -> PlatformResult<()> {
        no("clipboard.image")
    }
    fn read_files(&self) -> PlatformResult<Vec<PathBuf>> {
        no("clipboard.files")
    }
    fn write_files(&self, _: &[PathBuf]) -> PlatformResult<()> {
        no("clipboard.files")
    }
    fn read_html(&self) -> PlatformResult<Option<String>> {
        no("clipboard.html")
    }
    fn write_html(&self, _: &str) -> PlatformResult<()> {
        no("clipboard.html")
    }
    fn clear(&self) -> PlatformResult<()> {
        no("clipboard")
    }
}

impl MediaDevices for Unsupported {
    fn audio_inputs(&self) -> PlatformResult<Vec<MediaDevice>> {
        no("media.audioInputs")
    }
    fn loopback_devices(&self) -> PlatformResult<Vec<MediaDevice>> {
        no("media.loopback")
    }
    fn cameras(&self) -> PlatformResult<Vec<MediaDevice>> {
        no("media.cameras")
    }
    fn refresh(&self) -> PlatformResult<()> {
        no("media.refresh")
    }
}

impl ScreenStreamer for Unsupported {
    fn start(&self, _: &ScreenStreamRequest) -> PlatformResult<Box<dyn ScreenStream>> {
        no("screen.stream")
    }
}

impl SystemAudio for Unsupported {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        no("record.systemAudio")
    }
}

impl HttpClient for Unsupported {
    fn request(&self, _: &HttpRequest, _: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        no("net.http")
    }
}

impl FtpClient for Unsupported {
    fn connect(&self, _: &FtpAccount, _: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>> {
        no("upload.ftp")
    }
}

impl SftpClient for Unsupported {
    fn connect(&self, _: &SftpAccount, _: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>> {
        no("upload.sftp")
    }

    fn host_key(&self, _: &SftpAccount, _: &dyn Cancel) -> PlatformResult<String> {
        no("upload.sftp")
    }

    fn connect_trusting(
        &self,
        _: &SftpAccount,
        _: &str,
        _: &dyn Cancel,
    ) -> PlatformResult<Box<dyn RemoteSession>> {
        no("upload.sftp")
    }
}

impl SmtpClient for Unsupported {
    fn send(&self, _: &MailMessage, _: &SmtpAccount, _: &dyn Cancel) -> PlatformResult<()> {
        no("upload.smtp")
    }
}

impl OAuthRedirectReceiver for Unsupported {
    fn start(&self) -> PlatformResult<Box<dyn RedirectListener>> {
        no("oauth.redirect")
    }
}

impl NetworkStats for Unsupported {
    fn counters(&self) -> PlatformResult<Vec<InterfaceCounters>> {
        no("net.stats")
    }
}

impl SecureStore for Unsupported {
    fn get(&self, _: &str) -> PlatformResult<Option<String>> {
        no("secureStore")
    }
    fn set(&self, _: &str, _: &str) -> PlatformResult<()> {
        no("secureStore")
    }
    fn delete(&self, _: &str) -> PlatformResult<()> {
        no("secureStore")
    }
}

impl HistoryDb for Unsupported {
    fn add(&self, _: &HistoryItem) -> PlatformResult<i64> {
        no("history")
    }
    fn query(&self, _: &HistoryFilter) -> PlatformResult<Vec<HistoryRecord>> {
        no("history")
    }
    fn by_ids(&self, _: &[i64]) -> PlatformResult<Vec<HistoryRecord>> {
        no("history")
    }
    fn update(&self, _: &HistoryRecord) -> PlatformResult<()> {
        no("history")
    }
    fn delete(&self, _: &[i64]) -> PlatformResult<()> {
        no("history")
    }
    fn import_legacy(&self, _: &[HistoryItem]) -> PlatformResult<()> {
        no("history")
    }
}

impl OcrEngine for Unsupported {
    fn languages(&self) -> PlatformResult<Vec<OcrLanguage>> {
        no("ocr")
    }
    fn recognize(&self, _: &EncodedImage, _: &OcrOptions, _: &dyn Cancel) -> PlatformResult<OcrResult> {
        no("ocr")
    }
}

impl MlRuntime for Unsupported {
    fn load(&self, _: &ModelSource, _: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        no("ml")
    }
}
