//! Composition: the native platform, the catalog and the kernel into one dispatcher (architect §9.1 steps 5–7).
//!
//! Original: `Program.Main` wiring. Ported from: `$TS apps/desktop/src/main/compose.ts`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::{CatalogConfig, all};
use sx_contracts::os::Os;
use sx_feature_auto_capture::{Shot, ShotError, ShotSink};
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_settings::SettingsDeps;
use sx_kernel::{Dispatcher, KernelBuilder};
use sx_platform::bundle::Platform;
use sx_platform::native::desktop::tray::NativeTray;
use sx_platform::time::SystemClock;

/// The version this build reports.
pub const VERSION: &str = "17.0.0";

/// Everything `main` needs after composition.
pub struct Composed {
    /// The ready dispatcher (no start-up command has run yet).
    pub dispatcher: Dispatcher,
    /// The platform bundle, for the single-instance guard and the tray.
    pub platform: Platform,
    /// The tray state shared with [`Platform::tray`].
    pub tray: NativeTray,
}

/// Delivers nothing: capture arrives with the screens that own it.
struct NoCapture;

impl ShotSink for NoCapture {
    fn deliver(&self, _shot: Shot) -> Result<(), ShotError> {
        Err(ShotError::Deliver)
    }
}

/// The OS this binary was built for, in the contract's terms.
pub fn current_os() -> Os {
    // Exactly one branch is compiled in
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(target_os = "windows") {
        Os::Windows
    } else {
        Os::Linux
    }
}

/// The native platform; other systems get native files and paths with `Unsupported` services until lane D.
pub fn native_platform(user: &str, history_db: Option<PathBuf>) -> Result<Platform, String> {
    // The macOS bundle carries every native backend that exists
    #[cfg(target_os = "macos")]
    {
        // The secure store service and the single-instance id are fixed names
        let config = sx_platform::native::platform::NativeConfig {
            user_name: user.to_owned(),
            secure_service: "ShareX".to_owned(),
            instance_id: "sharex-desktop".to_owned(),
            history_db,
        };
        sx_platform::native::platform::platform(&config).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (user, history_db);
        Ok(Platform::unsupported(
            Arc::new(sx_platform::native::shell::files::NativeFileSystem),
            Arc::new(sx_platform::native::shell::paths::NativePaths::detect()),
        ))
    }
}

/// Builds the kernel with the whole catalog on `platform`; `personal` is the personal folder.
pub fn compose(
    mut platform: Platform,
    personal: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Composed, String> {
    let os = current_os();
    let clock = Arc::new(SystemClock);
    // One tray state, shared by the platform bundle and the host that draws the icon
    let tray = NativeTray::new();
    platform.tray = Arc::new(tray.clone());
    let config = CatalogConfig {
        os,
        // The CPU architecture selects the FFmpeg download
        arch: if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::X64
        },
        version: VERSION.to_owned(),
        path_env: env("PATH").unwrap_or_default(),
        search_path: Vec::new(),
        recovery_folder: personal.join("Recovery"),
        languages: vec!["en".to_owned()],
        settings: SettingsDeps {
            fs: Arc::clone(&platform.fs),
            secrets: Arc::clone(&platform.secure_store),
            policy: Arc::clone(&platform.policy),
            clock: clock.clone(),
            personal: Some(personal.to_string_lossy().into_owned()),
            // The config crate names its own platform enum
            os: match os {
                Os::Windows => sx_config::platform::Platform::Windows,
                Os::Macos => sx_config::platform::Platform::Macos,
                Os::Linux => sx_config::platform::Platform::Linux,
            },
            application_version: VERSION.to_owned(),
            machine_name: env("HOSTNAME")
                .or_else(|| env("COMPUTERNAME"))
                .unwrap_or_default(),
            is_64_bit: cfg!(target_pointer_width = "64"),
            cipher: None,
            legacy_decryptor: None,
            install_candidates: Vec::new(),
        },
        clock,
        shot_sink: Arc::new(NoCapture),
        video: None,
        tasks: None,
    };
    let (builder, table) = all(KernelBuilder::new(), &platform, config);
    let kernel = builder.build().map_err(|e| e.to_string())?;
    let dispatcher = Dispatcher::new(kernel.registry, kernel.store);
    // Fill the job handler table from the registry
    table.fill_from(dispatcher.registry());
    Ok(Composed {
        dispatcher,
        platform,
        tray,
    })
}
