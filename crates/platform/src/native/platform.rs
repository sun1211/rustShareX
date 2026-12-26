//! The native `Platform` of the OS this is built for: every backend that exists, `Unsupported` for the rest (card R5-08a,
//! gap K10).
//!
//! Ported from: architect §9.1 step 6 (the composition root builds one platform bundle). A backend that has no
//! native implementation yet stays `Unsupported`; the card that adds one moves its field into `platform` and updates
//! the `native_platform_lists_its_backends` test.

use crate::bundle::Platform;
use crate::error::{PlatformError, PlatformResult};
use crate::native::common::net::{
    NativeFtpClient, NativeFtpConfig, NativeHttpClient, NativeHttpConfig, NativeNetworkStats,
    NativeOAuthConfig, NativeOAuthReceiver, NativeSftpClient, NativeSftpConfig, NativeSmtpClient,
    NativeSmtpConfig,
};
use crate::native::common::updater::NativeUpdater;
use crate::native::desktop::hotkeys::NativeHotkeys;
use crate::native::desktop::secure_store::NativeSecureStore;
use crate::native::desktop::tray::NativeTray;
use crate::native::shell::dialogs::NativeDialogs;
use crate::native::shell::files::NativeFileSystem;
use crate::native::shell::guard::GuardedRunner;
use crate::native::shell::history_db::NativeHistoryDb;
use crate::native::shell::launcher::NativeLauncher;
use crate::native::shell::paths::NativePaths;
use crate::native::shell::policy::NativePolicySource;
#[cfg(not(target_os = "windows"))]
use crate::native::shell::print::LpPrinter;
use crate::native::shell::process::NativeProcessRunner;
use crate::native::shell::single_instance::NativeSingleInstance;
use crate::native::shell::sound::NativeSoundPlayer;
use crate::native::shell::watcher::NativeFileWatcher;
use crate::process::ProcessRunner;
use std::path::PathBuf;
use std::sync::Arc;

// The OS backends of R5-02 and R5-03: one unit type per OS that implements every trait
#[cfg(target_os = "linux")]
use crate::native::linux::LinuxPlatform as OsPlatform;
#[cfg(target_os = "macos")]
use crate::native::macos::MacPlatform as OsPlatform;
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
use crate::native::unsupported::Unsupported as OsPlatform;
#[cfg(target_os = "windows")]
use crate::native::windows::WindowsPlatform as OsPlatform;

/// What the native bundle needs that is not discoverable from the OS.
#[derive(Clone, Debug)]
pub struct NativeConfig {
    /// The login name (macOS per-user preferences, policies).
    pub user_name: String,
    /// The Keychain service name of the secure store.
    pub secure_service: String,
    /// The single-instance identity (lock file name); the lock lives in the temp folder.
    pub instance_id: String,
    /// The history database file; `None` keeps it in memory (`-sandbox`).
    pub history_db: Option<PathBuf>,
    /// The program that ends FFmpeg with the app (`shell::guard`); `None` starts FFmpeg without that help.
    pub guard: Option<String>,
}

/// Builds the platform bundle of this OS.
pub fn platform(config: &NativeConfig) -> PlatformResult<Platform> {
    let paths = Arc::new(NativePaths::detect());
    let fs = Arc::new(NativeFileSystem);
    let mut bundle = Platform::unsupported(fs.clone(), paths.clone());
    // Which struct this is depends on the OS; what it cannot do answers `Unsupported`
    let os = Arc::new(OsPlatform);
    bundle.displays = os.clone();
    bundle.capturer = os.clone();
    bundle.windows = os.clone();
    bundle.window_controller = os.clone();
    bundle.cursor = os.clone();
    bundle.wallpaper = os.clone();
    bundle.input = os.clone();
    // The global mouse hook only listens (D5)
    bundle.hooks = os.clone();
    // The clipboard is `NSPasteboard` on macOS and `arboard` elsewhere
    #[cfg(target_os = "macos")]
    {
        bundle.clipboard = os.clone();
    }
    #[cfg(not(target_os = "macos"))]
    {
        bundle.clipboard = Arc::new(crate::native::desktop::clipboard::NativeClipboard::default());
    }
    // Microphones, loopback devices and cameras (D5)
    bundle.media = os.clone();
    // The OCR engine of this OS (D5, ADR 0014)
    bundle.ocr = os.clone();
    // The ONNX runtime (`ort`, loaded dynamically) and system audio (D5, ADR 0020)
    bundle.ml = os.clone();
    bundle.system_audio = os.clone();
    bundle.screen_streamer = os.clone();
    bundle.permissions = os;
    // The shell group of R5-01.
    bundle.watcher = Arc::new(NativeFileWatcher);
    bundle.launcher = Arc::new(NativeLauncher::new());
    // Only the desktop app can stand between itself and FFmpeg
    let process: Arc<dyn ProcessRunner> = match config.guard.clone() {
        Some(guard) => Arc::new(GuardedRunner { guard }),
        None => Arc::new(NativeProcessRunner),
    };
    bundle.process = process.clone();
    // Printing goes through CUPS `lp`, staged in the temp folder, and through GDI on Windows
    #[cfg(not(target_os = "windows"))]
    {
        bundle.printer = Arc::new(LpPrinter::new(process, bundle.paths.temp()));
    }
    #[cfg(target_os = "windows")]
    {
        bundle.printer = Arc::new(crate::native::windows::GdiPrinter);
    }
    bundle.dialogs = Arc::new(NativeDialogs);
    bundle.sound = Arc::new(NativeSoundPlayer::new(paths_cache(&bundle), fs));
    bundle.policy = Arc::new(NativePolicySource::new(&config.user_name));
    bundle.single_instance = Arc::new(NativeSingleInstance::new(
        &bundle.paths.temp(),
        &config.instance_id,
    ));
    // A history file persists across runs; no path keeps it in memory.
    bundle.history = match &config.history_db {
        Some(path) => Arc::new(NativeHistoryDb::open(path)?),
        None => Arc::new(NativeHistoryDb::open_in_memory()?),
    };
    // The desktop group of R5-04.
    bundle.hotkeys = Arc::new(NativeHotkeys::new()?);
    bundle.tray = Arc::new(NativeTray::new());
    bundle.secure_store = Arc::new(NativeSecureStore::new(&config.secure_service));
    // The network clients of R7-01, with their default configuration.
    bundle.network_stats = Arc::new(NativeNetworkStats);
    // An e2e build sends provider hosts to its mock host (`SHAREX_E2E_UPLOAD_SERVER`); other runs forward unchanged
    bundle.http = Arc::new(super::common::net::MockHostHttpClient::new(
        NativeHttpClient::new(NativeHttpConfig::default())?,
        super::common::net::mock_host_from_env(),
    ));
    bundle.ftp = Arc::new(NativeFtpClient::new(NativeFtpConfig::default()));
    bundle.sftp = Arc::new(NativeSftpClient::new(NativeSftpConfig::default()));
    bundle.smtp = Arc::new(NativeSmtpClient::new(NativeSmtpConfig::default()));
    bundle.oauth = Arc::new(NativeOAuthReceiver::new(NativeOAuthConfig::default()));
    // The updater downloads with the bundle's HTTP client and stages in the cache folder (E4)
    bundle.updater = Arc::new(NativeUpdater::new(
        bundle.http.clone(),
        bundle.paths.cache().join("updates"),
    ));
    // integration keeps its `Unsupported` answer.
    Ok(bundle)
}

/// The cache folder the sound player stages built-in sounds in.
fn paths_cache(bundle: &Platform) -> PathBuf {
    bundle.paths.cache()
}

/// Whether an error is the `Unsupported` kind.
pub fn is_unsupported(error: &PlatformError) -> bool {
    matches!(error, PlatformError::Unsupported(_))
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    /// The config of a test: in-memory history, a test-only keychain service and instance id.
    fn config() -> NativeConfig {
        NativeConfig {
            user_name: "tester".to_owned(),
            secure_service: "ShareX-native-platform-test".to_owned(),
            instance_id: "native-platform-test".to_owned(),
            history_db: None,
            guard: None,
        }
    }

    /// Covers: [R5-08a] the native fields are native and the rest answer `Unsupported`; a card that adds a backend
    /// moves its probe from the second list to the first.
    #[test]
    fn native_platform_lists_its_backends() {
        // Only one hotkey manager can exist at a time in a process.
        let _serial = crate::native::desktop::HOTKEY_TESTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let p = platform(&config()).expect("the macOS platform builds");
        // Native backends do not answer `Unsupported`.
        assert!(p.displays.list().is_ok(), "displays are native");
        assert!(p.network_stats.counters().is_ok(), "network stats are native");
        assert!(!p.paths.config().as_os_str().is_empty(), "paths are native");
        // OCR is Apple Vision (D5): it lists languages instead of answering `Unsupported`.
        assert!(p.ocr.languages().is_ok_and(|l| !l.is_empty()), "ocr is native");
        // The updater is native (E4): asking what is staged is an answer, not `Unsupported`.
        assert!(p.updater.pending().is_ok(), "updater is native");
        // The mouse hook is a macOS event tap (D5): stopping one that never started is an answer, not `Unsupported`.
        assert!(p.hooks.stop().is_ok(), "hooks are native");
        // Media devices come from AVFoundation (D5): listing them is an answer, not `Unsupported`.
        assert!(p.media.audio_inputs().is_ok(), "media is native");
        // The ONNX runtime judges a model source before it loads the library (D5): a source without a path is refused as
        // invalid, not as `Unsupported`.
        assert!(
            p.ml.load(&crate::ml::ModelSource::default(), crate::ml::MlDevice::Cpu)
                .is_err_and(|e| matches!(e, PlatformError::Invalid(_))),
            "ml is native"
        );
        // System audio is ScreenCaptureKit (D5): without Screen Recording it is `Permission`, with it a stream; neither
        // is `Unsupported` on a macOS that has the audio side.
        assert!(
            match p.system_audio.start() {
                Ok(mut stream) => stream.stop().is_ok(),
                Err(e) => !is_unsupported(&e),
            },
            "system audio is native"
        );
    }
}
