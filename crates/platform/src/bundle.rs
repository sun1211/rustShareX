//! `Platform`: every platform trait of one OS (or of the fakes) in one value, handed to the kernel's job and effect
//! environments by the composition root (architect §7.11, §9.1).
//!
//! Original: none. `Clock` and `Random` are not part of it: the kernel owns the clock its scheduler uses, and libraries
//! receive a `Clock`/`Random` explicitly.

use crate::capture::{CursorSource, ScreenCapturer, ScreenStreamer, WallpaperReader};
use crate::clipboard::Clipboard;
use crate::dialogs::Dialogs;
use crate::displays::Displays;
use crate::fs::{FileSystem, FileWatcher, Paths};
use crate::history_db::HistoryDb;
use crate::input::{GlobalHotkeys, InputHooks, InputSynthesizer};
use crate::integration::Integration;
use crate::launcher::Launcher;
use crate::media::{MediaDevices, SystemAudio};
use crate::ml::MlRuntime;
use crate::native::unsupported::Unsupported;
use crate::net::{FtpClient, HttpClient, NetworkStats, OAuthRedirectReceiver, SftpClient, SmtpClient};
use crate::ocr::OcrEngine;
use crate::permissions::PermissionInspector;
use crate::policy::PolicySource;
use crate::print::Printer;
use crate::process::ProcessRunner;
use crate::secure_store::SecureStore;
use crate::single_instance::SingleInstance;
use crate::sound::SoundPlayer;
use crate::tray::Tray;
use crate::updater::Updater;
use crate::windows::{WindowController, WindowInspector};
use std::sync::Arc;

/// All platform services. Fields are public: the composition root fills them, jobs and effects read them.
#[derive(Clone)]
pub struct Platform {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// Folder watching.
    pub watcher: Arc<dyn FileWatcher>,
    /// Well-known folders.
    pub paths: Arc<dyn Paths>,
    /// Monitors.
    pub displays: Arc<dyn Displays>,
    /// Screenshots.
    pub capturer: Arc<dyn ScreenCapturer>,
    /// The screen as a stream.
    pub screen_streamer: Arc<dyn ScreenStreamer>,
    /// Window list.
    pub windows: Arc<dyn WindowInspector>,
    /// Window changes.
    pub window_controller: Arc<dyn WindowController>,
    /// Cursor image.
    pub cursor: Arc<dyn CursorSource>,
    /// Wallpaper.
    pub wallpaper: Arc<dyn WallpaperReader>,
    /// Global hotkeys.
    pub hotkeys: Arc<dyn GlobalHotkeys>,
    /// Input synthesis.
    pub input: Arc<dyn InputSynthesizer>,
    /// Mouse hook.
    pub hooks: Arc<dyn InputHooks>,
    /// Clipboard.
    pub clipboard: Arc<dyn Clipboard>,
    /// Open URLs and paths.
    pub launcher: Arc<dyn Launcher>,
    /// Child processes.
    pub process: Arc<dyn ProcessRunner>,
    /// Tray icon.
    pub tray: Arc<dyn Tray>,
    /// Native dialogs (UI layer only).
    pub dialogs: Arc<dyn Dialogs>,
    /// Sounds.
    pub sound: Arc<dyn SoundPlayer>,
    /// Printing.
    pub printer: Arc<dyn Printer>,
    /// File associations, Send To, run at login.
    pub integration: Arc<dyn Integration>,
    /// System policies.
    pub policy: Arc<dyn PolicySource>,
    /// OS permissions.
    pub permissions: Arc<dyn PermissionInspector>,
    /// Single-instance lock.
    pub single_instance: Arc<dyn SingleInstance>,
    /// Update staging.
    pub updater: Arc<dyn Updater>,
    /// Interface counters.
    pub network_stats: Arc<dyn NetworkStats>,
    /// Secrets.
    pub secure_store: Arc<dyn SecureStore>,
    /// History database.
    pub history: Arc<dyn HistoryDb>,
    /// HTTP.
    pub http: Arc<dyn HttpClient>,
    /// FTP.
    pub ftp: Arc<dyn FtpClient>,
    /// SFTP.
    pub sftp: Arc<dyn SftpClient>,
    /// SMTP.
    pub smtp: Arc<dyn SmtpClient>,
    /// OAuth loopback.
    pub oauth: Arc<dyn OAuthRedirectReceiver>,
    /// Audio and video devices.
    pub media: Arc<dyn MediaDevices>,
    /// System audio.
    pub system_audio: Arc<dyn SystemAudio>,
    /// OCR.
    pub ocr: Arc<dyn OcrEngine>,
    /// ONNX runtime.
    pub ml: Arc<dyn MlRuntime>,
}

impl Platform {
    /// Every service answers `Unsupported` (composition roots build before the native cards land); `fs` and `paths`
    /// are supplied because start-up cannot run without them.
    pub fn unsupported(fs: Arc<dyn FileSystem>, paths: Arc<dyn Paths>) -> Self {
        let u = Arc::new(Unsupported);
        Self {
            fs,
            watcher: u.clone(),
            paths,
            displays: u.clone(),
            capturer: u.clone(),
            screen_streamer: u.clone(),
            windows: u.clone(),
            window_controller: u.clone(),
            cursor: u.clone(),
            wallpaper: u.clone(),
            hotkeys: u.clone(),
            input: u.clone(),
            hooks: u.clone(),
            clipboard: u.clone(),
            launcher: u.clone(),
            process: u.clone(),
            tray: u.clone(),
            dialogs: u.clone(),
            sound: u.clone(),
            printer: u.clone(),
            integration: u.clone(),
            policy: u.clone(),
            permissions: u.clone(),
            single_instance: u.clone(),
            updater: u.clone(),
            network_stats: u.clone(),
            secure_store: u.clone(),
            history: u.clone(),
            http: u.clone(),
            ftp: u.clone(),
            sftp: u.clone(),
            smtp: u.clone(),
            oauth: u.clone(),
            media: u.clone(),
            system_audio: u.clone(),
            ocr: u.clone(),
            ml: u,
        }
    }
}
