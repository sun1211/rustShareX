//! Composition: the native platform, the catalog and the kernel into one dispatcher (architect §9.1 steps 5–7).
//!
//! Original: `Program.Main` wiring. Ported from: `$TS apps/desktop/src/main/compose.ts`.

use crate::capture_bridge::{CaptureBridge, DesktopWarmHost, pipeline_settings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::capabilities::{CapabilityTable, DesktopCapabilityInput, desktop_capabilities};
use sx_catalog::{CatalogConfig, all};
use sx_contracts::os::Os;
use sx_feature_auto_capture::{Shot, ShotError, ShotSink};
use sx_feature_capture::warmup::{CaptureWarmup, WarmPlatform};
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_settings::SettingsDeps;
use sx_feature_tasks::Tasks;
use sx_kernel::{Dispatcher, KernelBuilder};
use sx_menu_model::Capabilities;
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
    /// What this machine supports; the menus enable their entries from it.
    pub capabilities: Capabilities,
    /// The queue between the capture threads and the UI thread.
    pub bridge: CaptureBridge,
    /// The warm-up policy of the native capture path.
    pub warmup: Arc<CaptureWarmup>,
    /// The capture pipeline, whose save folder follows the application settings.
    pub pipeline: Arc<sx_feature_tasks::pipeline::Pipeline>,
    /// The pinned pictures the pin windows draw.
    pub pin: sx_feature_pin::PinHub,
    /// The viewer sessions the viewer window draws.
    pub viewer: sx_feature_viewer::ViewerHub,
    /// The editor sessions the editor window draws.
    pub editor: sx_feature_editor::EditorHub,
    /// The effect presets of the settings the pipeline's effects step applies.
    pub presets: crate::effects_host::EffectPresets,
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

/// The capability table of the machine this binary runs on.
///
/// macOS has every native backend (`MacPlatform`), so its window, cursor and clipboard-file rows are on; the other
/// systems only have the file and path services until lane D.
pub fn machine_capabilities(os: Os, arch: Arch, env: &dyn Fn(&str) -> Option<String>) -> CapabilityTable {
    let native = os == Os::Macos;
    desktop_capabilities(DesktopCapabilityInput {
        os,
        helper_available: native,
        // A Wayland session has no global hotkeys and no region overlay
        wayland: os == Os::Linux && env("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()),
        clipboard_files: native,
        cursor_image: native,
        // The version is not probed yet: `None` assumes a new macOS
        macos_major: None,
        arch: Some(arch),
    })
}

/// The table in the menus' terms.
pub fn menu_capabilities(table: &CapabilityTable) -> Capabilities {
    let pairs: Vec<_> = table.iter().map(|(f, l)| (*f, *l)).collect();
    Capabilities::from_pairs(&pairs)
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
    // The CPU architecture selects the FFmpeg download
    let arch = if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else {
        Arch::X64
    };
    let capabilities = menu_capabilities(&machine_capabilities(os, arch, env));
    let mut config = CatalogConfig {
        os,
        arch,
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
            // Another ShareX install is looked for in the documents folder
            install_candidates: vec![
                platform
                    .paths
                    .documents()
                    .join("ShareX")
                    .to_string_lossy()
                    .into_owned(),
            ],
            // The pointer file sits next to the settings it points to
            personal_config: Some(personal.join("PersonalPath.cfg").to_string_lossy().into_owned()),
        },
        clock,
        shot_sink: Arc::new(NoCapture),
        capture: sx_feature_capture::CaptureAdapters::headless(),
        video: None,
        tasks: None,
        pin: None,
        viewer: None,
        editor: None,
    };
    let pin = sx_feature_pin::PinHub::new();
    let viewer = sx_feature_viewer::ViewerHub::new();
    config.pin = Some(pin.clone());
    config.viewer = Some(viewer.clone());
    let editor = sx_feature_editor::EditorHub::default();
    config.editor = Some(editor.clone());
    // The capture pipeline: pixels in, files, clipboard and history rows out
    let tasks = Tasks::new(&platform, Arc::clone(&config.clock));
    let presets = crate::effects_host::EffectPresets::default();
    tasks
        .register_pipeline(Arc::new(crate::image_host::PinHooks::new(
            pin.clone(),
            presets.clone(),
        )))
        .map_err(|e| format!("{e:?}"))?;
    let pipeline = tasks.pipeline();
    pipeline.configure(pipeline_settings(personal));
    config.tasks = Some(tasks);
    // The window starts hidden under `-silent`; `show` corrects this when the tray is missing
    let bridge = CaptureBridge::new(true);
    config.capture = sx_feature_capture::CaptureAdapters {
        shell: Arc::new(bridge.clone()),
        ..sx_feature_capture::CaptureAdapters::headless()
    };
    // The warm-up policy follows the OS family
    let warm_platform = match os {
        Os::Macos => WarmPlatform::Macos,
        Os::Windows => WarmPlatform::Windows,
        Os::Linux => WarmPlatform::Linux,
    };
    let started = std::time::Instant::now();
    let warmup = Arc::new(CaptureWarmup::new(
        warm_platform,
        Arc::new(DesktopWarmHost {
            permissions: Arc::clone(&platform.permissions),
            capturer: Arc::clone(&platform.capturer),
            clock: Arc::new(move || started.elapsed().as_millis() as u64),
        }),
    ));
    let (builder, table) = all(KernelBuilder::new(), &platform, config);
    let kernel = builder.build().map_err(|e| e.to_string())?;
    let dispatcher = Dispatcher::new(kernel.registry, kernel.store);
    // Fill the job handler table from the registry
    table.fill_from(dispatcher.registry());
    Ok(Composed {
        dispatcher,
        platform,
        tray,
        capabilities,
        bridge,
        warmup,
        pipeline,
        pin,
        viewer,
        editor,
        presets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sx_contracts::capabilities::PlatformFeature;

    /// Covers: [FS-19-02] the menus get the machine's real capabilities, not an empty table.
    #[test]
    fn the_macos_table_supports_what_the_native_backends_offer() {
        let table = machine_capabilities(Os::Macos, Arch::Arm64, &|_| None);
        let caps = menu_capabilities(&table);
        // Capture, windows and the tray are on; an empty table would say no to all of them
        for feature in [
            PlatformFeature::CaptureDisplays,
            PlatformFeature::CaptureWindow,
            PlatformFeature::Tray,
            PlatformFeature::RecordVideo,
        ] {
            assert!(caps.is_supported(feature), "{feature:?}");
        }
        assert!(!Capabilities::default().is_supported(PlatformFeature::CaptureDisplays));
    }

    /// Covers: [FS-19-02] a Wayland session loses the hotkeys and the region overlay.
    #[test]
    fn wayland_turns_off_hotkeys_and_the_region_overlay() {
        let wayland = |key: &str| (key == "WAYLAND_DISPLAY").then(|| "wayland-0".to_owned());
        let caps = menu_capabilities(&machine_capabilities(Os::Linux, Arch::X64, &wayland));
        assert!(!caps.is_supported(PlatformFeature::HotkeysGlobal));
        assert!(!caps.is_supported(PlatformFeature::CaptureRegionOverlay));
        // The same table without the session variable keeps them
        let x11 = menu_capabilities(&machine_capabilities(Os::Linux, Arch::X64, &|_| None));
        assert!(x11.is_supported(PlatformFeature::HotkeysGlobal));
    }
}
