//! Composition: the native platform, the catalog and the kernel into one dispatcher (architect §9.1 steps 5–7).
//!
//! Original: `Program.Main` wiring. Ported from: `$TS apps/desktop/src/main/compose.ts`.

use crate::capture_bridge::{CaptureBridge, DesktopWarmHost, pipeline_settings};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_catalog::capabilities::{CapabilityTable, DesktopCapabilityInput, desktop_capabilities, rows};
use sx_catalog::{CatalogConfig, all_with};
use sx_contracts::capabilities::Capability;
use sx_contracts::os::Os;
use sx_feature_capture::warmup::{CaptureWarmup, WarmPlatform};
use sx_feature_integration::macos::macos_env;
use sx_feature_integration::{IntegrationService, create_os_adapters};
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
    /// The options the tools keep in the settings document; their frame hooks are the app's to install.
    pub tool_options: crate::tool_options::ToolOptions,
    /// The ready dispatcher (no start-up command has run yet).
    pub dispatcher: Dispatcher,
    /// The platform bundle, for the single-instance guard and the tray.
    pub platform: Platform,
    /// The tray state shared with [`Platform::tray`].
    pub tray: NativeTray,
    /// What this machine supports; the menus enable their entries from it.
    pub capabilities: Capabilities,
    /// The same table as the rows `jobs.configure` takes: start-up sends them so jobs the OS cannot run are refused.
    pub capability_rows: Vec<Capability>,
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
    /// The OCR sessions the OCR windows draw.
    pub ocr: sx_feature_tools_data::OcrHost,
    /// The QR, hash, metadata and indexer sessions their windows draw.
    pub data_tools: sx_feature_tools_data::DataTools,
    /// The image tools sessions the background remover and Analyze image windows draw.
    pub image_tools: sx_feature_tools_image::host::ImageToolsHost,
    /// The actions toolbar hub and the print service its windows draw.
    pub toolbar: crate::toolbar_host::ToolbarParts,
    /// The colour pickers, ruler and mouse highlighter.
    pub screen_tools: sx_feature_tools_screen::host::ScreenToolsHost,
    /// The borderless tool's options in the settings document.
    pub window_options: crate::window_tool_settings::WindowToolSettings,
    /// The editor sessions the editor window draws.
    pub editor: sx_feature_editor::EditorHub,
    /// The pictures the editor's Upload button handed over, started as tasks by the editor frame hook.
    pub editor_uploads: crate::editor_host::EditorUploads,
    /// The effect presets of the settings the pipeline's effects step applies.
    pub presets: crate::effects_host::EffectPresets,
    /// The region overlay's meeting point: the capture flow waits on it, the overlay windows answer it.
    pub overlay: Arc<sx_feature_capture::overlay::hub::OverlayHub>,
    /// What the recorder windows draw and answer.
    pub recorder: Arc<sx_feature_recording::hub::RecorderHub>,
    /// What the Studio window draws.
    pub studio: Arc<sx_feature_studio::hub::StudioHub>,
    /// What the `ScrollingCapture` job tells the scrolling window.
    pub scrolling: Arc<sx_feature_scrolling::ScrollingSignal>,
    /// The sink of the auto capture, set once the shell exists.
    pub shot_sink: Arc<crate::auto_capture_host::LateShotSink>,
    /// The inbox the watch folders post their file events into; the shell connects it.
    pub watch_inbox: Arc<sx_feature_watch_folders::WatchInbox>,
    /// The app-shell jobs (open the main window, the tray menu, exit) the app's frame runs.
    pub shell_jobs: crate::shell_jobs::ShellJobs,
    /// The destinations whose settings an upload asked to open, until the app's frame opens the window.
    pub upload_settings: crate::upload_host::SettingsRequests,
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

/// A Wayland session: no global hotkeys, no region overlay, and no window that exists can be hidden.
pub fn is_wayland(os: Os, env: &dyn Fn(&str) -> Option<String>) -> bool {
    os == Os::Linux && env("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

/// The capability table of the machine this binary runs on.
///
/// Every OS has a native bundle (`MacPlatform`, `WindowsPlatform`, `LinuxPlatform`), so its window, cursor and clipboard-file
/// rows are on. The exception is a Wayland session, which shows a program neither the windows of others nor the pointer.
pub fn machine_capabilities(os: Os, arch: Arch, env: &dyn Fn(&str) -> Option<String>) -> CapabilityTable {
    let wayland = is_wayland(os, env);
    desktop_capabilities(DesktopCapabilityInput {
        os,
        helper_available: !wayland,
        wayland,
        clipboard_files: true,
        cursor_image: !wayland,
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

/// The native platform of this OS; a service the OS has no backend for answers `Unsupported`.
pub fn native_platform(user: &str, history_db: Option<PathBuf>) -> Result<Platform, String> {
    // The secure store service and the single-instance id are fixed names
    let config = sx_platform::native::platform::NativeConfig {
        user_name: user.to_owned(),
        secure_service: "ShareX".to_owned(),
        instance_id: "sharex-desktop".to_owned(),
        history_db,
        guard: std::env::current_exe()
            .ok()
            .map(|path| path.to_string_lossy().into_owned()),
    };
    sx_platform::native::platform::platform(&config).map_err(|e| e.to_string())
}

/// The OS integrations of this machine (plan E5); only macOS has a backend so far, so other systems leave
/// `integration.*` out. The login item and the browser manifests are files below the home folder, written through
/// the platform file system.
fn integration_service(
    os: Os,
    platform: &Platform,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<IntegrationService> {
    // No backend on the other systems yet
    if os != Os::Macos {
        return None;
    }
    // Home comes from the environment lookup (the E2E sets `HOME`); without it no file can be placed
    let home = env("HOME").filter(|home| !home.is_empty())?;
    // The app executable is what the login item starts; the native host sits in the same folder
    let exe = std::env::current_exe().ok()?;
    let host = exe.with_file_name("sharex-native-host");
    let os_env = macos_env(
        &home,
        &exe.to_string_lossy(),
        &host.to_string_lossy(),
        Arc::clone(&platform.fs),
    );
    Some(IntegrationService::new(
        sx_feature_integration::Os::Macos,
        create_os_adapters(&os_env),
    ))
}

/// The update feature: the release feed of `SHAREX_UPDATE_REPOSITORY`, or in the e2e build the scripted feed of `SHAREX_E2E_FAKE_UPDATE`.
fn get_update(platform: &Platform, env: &dyn Fn(&str) -> Option<String>) -> sx_feature_update::Update {
    // The e2e build may script the feed; every other build reads the repository
    #[cfg(feature = "e2e")]
    // A scripted feed replaces the network one
    if let Some(json) = crate::e2e_fakes::E2eFakes::from_env(env).fake_update {
        // The manager over the scripted feed ends the function
        return sx_feature_update::Update::with_source(
            platform,
            Arc::new(crate::e2e_fakes::scripted_update(&json, VERSION)),
        );
    }
    sx_feature_update::Update::with_repository(
        platform,
        VERSION,
        env(sx_feature_update::feed::REPOSITORY_VAR).as_deref(),
    )
}

/// Builds the kernel with the whole catalog on `platform`; `personal` is the personal folder.
pub fn compose(
    platform: Platform,
    personal: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<Composed, String> {
    // A bare composition keeps the pointer file inside the folder it was given, so a test never writes beside the real one
    compose_in(
        platform,
        personal,
        env,
        false,
        Some(&personal.join(crate::config::PERSONAL_PATH_FILE)),
    )
}

/// [`compose`], with `sandbox` on for `-sandbox` runs: the history feature is off there (no database, nothing recorded).
///
/// `personal_config` is the `PersonalPath.cfg` the settings window writes a changed personal folder to. It must be the file the
/// next start reads (`config::personal_config_file`), which is not always inside the folder in use; `None` where the folder
/// cannot be changed (sandbox, portable, a folder forced by a policy).
pub fn compose_in(
    mut platform: Platform,
    personal: &Path,
    env: &dyn Fn(&str) -> Option<String>,
    sandbox: bool,
    personal_config: Option<&Path>,
) -> Result<Composed, String> {
    let os = current_os();
    let clock = Arc::new(SystemClock);
    // One tray state, shared by the platform bundle and the host that draws the icon
    let tray = NativeTray::new();
    // One late-bound inbox sender for the app: the toolbar's jobs and the tools' messages post through it once the shell exists
    let late = Arc::new(crate::toolbar_host::LateSender::default());
    // Whatever cannot be opened is told, whoever asked for it
    platform.launcher = Arc::new(crate::telling_launcher::TellingLauncher::new(
        Arc::clone(&platform.launcher),
        Arc::clone(&late),
    ));
    platform.tray = Arc::new(tray.clone());
    // Every capture reaches the screen through this capturer, so it writes `grab_started` and `grab_done` (card P-05)
    platform.capturer =
        crate::perf_marks::marked(Arc::clone(&platform.capturer), crate::perf_marks::app_mark());
    // The CPU architecture selects the FFmpeg download
    let arch = if cfg!(target_arch = "aarch64") {
        Arch::Arm64
    } else {
        Arch::X64
    };
    // One table feeds the menus and the jobs feature, so a greyed-out entry and a refused job always agree
    let table = machine_capabilities(os, arch, env);
    let capabilities = menu_capabilities(&table);
    let capability_rows = rows(&table);
    // The auto capture sink is wired once the shell exists
    let late_sink = Arc::new(crate::auto_capture_host::LateShotSink::default());
    let mut config = CatalogConfig {
        os,
        arch,
        version: VERSION.to_owned(),
        path_env: env("PATH").unwrap_or_default(),
        app_folder: std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf)),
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
            // Settings backups with a password (R-17): AES-256-GCM, key from the password by scrypt
            cipher: Some(Arc::new(crate::secrets_cipher::PasswordCipher)),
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
            // The pointer file the next start reads (R-06); the caller worked out where that is
            personal_config: personal_config.map(|file| file.to_string_lossy().into_owned()),
        },
        clock,
        shot_sink: late_sink.clone(),
        capture: sx_feature_capture::CaptureAdapters::headless(),
        // The FFmpeg-driven tools run on the real adapters
        video: Some(crate::video_host::video_adapters(
            &platform,
            os,
            arch,
            env("PATH").unwrap_or_default(),
        )),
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
    // The region overlay snaps to the windows the platform lists
    let overlay = Arc::new(sx_feature_capture::overlay::hub::OverlayHub::new(Some(
        Arc::clone(&platform.windows),
    )));
    // The arrow keys of the overlay warp the OS cursor through the window controller
    let controller = Arc::clone(&platform.window_controller);
    overlay.set_warp(Arc::new(move |p| {
        // A refused warp (no permission) leaves the cursor; the crosshair follows the next pointer event
        let _ = controller.set_cursor_position(sx_geometry::Point::new(p.x.round(), p.y.round()));
    }));
    // OCR, the QR tool and Analyze image pick their region over this overlay (R-03); the pick runs on a worker thread
    let region: Arc<dyn sx_feature_tools_data::ocr::real::RegionPng> = Arc::new(
        crate::region_source::DesktopRegion::new(&platform, Arc::clone(&overlay)),
    );
    // What the OCR, data and screen tools say to the user becomes a toast
    let tips = Arc::new(crate::tip_sink::TipSink::new(Arc::clone(&late)));
    let say = |tips: &Arc<crate::tip_sink::TipSink>| {
        let tips = Arc::clone(tips);
        Box::new(move |message: &str| tips.say(message)) as Box<dyn Fn(&str) + Send + Sync>
    };
    // The OCR, QR and image tool hosts exist before the pipeline: its after-capture steps open their windows too (R-12)
    // The OCR edge: packs live in the personal Tessdata folder; regions come from the overlay
    let ocr = sx_feature_tools_data::OcrHub::new();
    let tool_options = crate::tool_options::ToolOptions::new();
    let ocr_io = sx_feature_tools_data::ocr::real::PlatformOcrIo::new(
        &platform,
        &personal.join("Tessdata").to_string_lossy(),
        Arc::clone(&region),
        say(&tips),
    )
    // The OCR window's choices are kept in the settings document, so they survive a restart
    .with_options(Arc::new(tool_options.ocr.clone()));
    let ocr = sx_feature_tools_data::OcrHost::new(ocr, Arc::new(ocr_io));
    // The QR, hash, metadata and indexer tools: generated files for upload go to the personal Tools folder
    let data_tools = sx_feature_tools_data::data_tools::real::platform_tools(
        &platform,
        personal.join("Tools"),
        Arc::clone(&region),
        say(&tips),
    )
    // The indexer's options are kept in the settings document: the window, the IndexFolder job and folder uploads share them
    .with_indexer_store(Arc::new(tool_options.indexer.clone()));
    // The image tools host: Models folder and provider access over the platform
    let image_tools = crate::image_tools_host::build(&platform, personal, sandbox, (region, &tool_options));
    // The "Perform actions" step runs the user's programs over the platform's files and processes
    tasks
        .register_pipeline(Arc::new(
            crate::image_host::PinHooks::new(pin.clone(), presets.clone(), Arc::clone(&platform.printer))
                .with_actions(
                    Arc::clone(&platform.fs),
                    Arc::clone(&platform.process),
                    &tasks.pipeline(),
                    say(&tips),
                )
                // Recognize text, Analyze image and Scan QR code run through the same hosts as the Tools menu
                .with_tools(crate::image_host::AfterCaptureTools {
                    ocr: ocr.clone(),
                    data_tools: data_tools.clone(),
                    image_tools: image_tools.clone(),
                }),
        ))
        .map_err(|e| format!("{e:?}"))?;
    // The upload feature and its engine; the pipeline's upload step sends through the same engine and document
    let upload = sx_feature_upload::Upload::new(Arc::clone(&config.clock), VERSION).with_platform(&platform);
    // A feature without a platform cannot happen here: `with_platform` always builds the engine
    let engine = upload
        .services()
        .ok_or_else(|| "the upload engine needs the platform".to_owned())?;
    let engine_for_remote = Arc::clone(&engine);
    // A destination that is not set up asks for its settings page here; the app's frame opens the window (R-18)
    let upload_settings = crate::upload_host::SettingsRequests::default();
    let uploads = tasks
        .register_upload(Arc::new(crate::upload_host::DesktopUploads::new(
            engine,
            Arc::clone(&platform.http),
            upload_settings.clone(),
        )))
        .map_err(|e| format!("{e:?}"))?;
    // The original's default destinations until the settings name others
    uploads.configure(crate::upload_host::default_upload_settings());
    let pipeline = tasks.pipeline();
    pipeline.configure(pipeline_settings(personal));
    // The tips follow the toast settings the pipeline holds
    tips.attach(Arc::clone(&pipeline));
    // The editor's Upload button queues its picture here; the editor frame hook starts the task
    let editor_uploads = crate::editor_host::EditorUploads::new(Arc::clone(&pipeline));
    config.tasks = Some(tasks);
    // The window starts hidden under `-silent`; `show` corrects this when the tray is missing
    let bridge = CaptureBridge::new(true);
    config.capture = sx_feature_capture::CaptureAdapters {
        shell: Arc::new(bridge.clone()),
        selector: overlay.clone(),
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
    // The screen tools: pickers and ruler over the platform capture, the highlighter over the global mouse hook
    let window_options = crate::window_tool_settings::WindowToolSettings::default();
    let picker: Arc<dyn sx_feature_tools_screen::system::WindowPicker> = Arc::new(
        crate::window_tool_host::OverlayWindowPicker::new(&platform, Arc::clone(&overlay)),
    );
    // The window, clipboard and network tools; the inspect pick goes through the overlay
    let screen_tools = sx_feature_tools_screen::real::platform_host_with(
        &platform,
        say(&tips),
        // The picker and the highlighter read the options of the settings document each time they start
        sx_feature_tools_screen::real::ScreenOptions {
            picker: Some({
                let options = tool_options.picker.clone();
                Arc::new(move || options.get())
            }),
            highlighter: Some({
                let options = tool_options.highlighter.clone();
                Arc::new(move || options.get())
            }),
        },
    )
    .with_system(sx_feature_tools_screen::system::real::platform_system(
        &platform,
        Arc::new(window_options.clone()),
        Some(picker),
        personal.join("Logs"),
    ));
    // The recorder's windows and questions meet in one hub; its region pick goes through the overlay
    let recorder = sx_feature_recording::hub::RecorderHub::new(Arc::new(
        crate::recorder_host::DesktopScreens::new(&platform, Arc::clone(&overlay)),
    ));
    // The Studio's window and commands share one hub
    let studio = sx_catalog::studio_hub(&platform, os, arch, &env("PATH").unwrap_or_default());
    let scrolling = sx_feature_scrolling::ScrollingSignal::new();
    // The actions toolbar and print windows over the platform's displays
    let toolbar = crate::toolbar_host::build(
        Arc::clone(&platform.displays),
        Arc::clone(&platform.printer),
        late,
    );
    // The watch folders post into the kernel once the shell connects the inbox
    let watch_folders = sx_feature_watch_folders::WatchFolders::new(
        &platform,
        Arc::new(sx_kernel::scheduler::SystemClock::new()),
    );
    let watch_inbox = watch_folders.inbox();
    // The remote storage browser lists and changes files through the engine's FTP, SFTP and S3 connections
    let remote_storage = sx_feature_remote_storage::RemoteStorage::new(
        Arc::new(crate::remote_host::DesktopRemoteBackend::new(Arc::clone(
            &engine_for_remote,
        ))),
        Arc::clone(&platform.fs),
        Arc::clone(&platform.launcher),
    );
    let optional = sx_catalog::OptionalFeatures {
        integration: integration_service(os, &platform, env),
        scrolling: Some(Arc::clone(&scrolling)),
        ocr: Some(ocr.clone()),
        data_tools: Some(data_tools.clone()),
        image_host: Some(image_tools.clone()),
        toolbar: Some(Arc::clone(&toolbar.hub)),
        print: Some(Arc::clone(&toolbar.print)),
        screen_host: Some(screen_tools.clone()),
        recording_host: Some(recorder.clone()),
        studio: Some(Arc::clone(&studio)),
        upload: Some(upload),
        watch_folders: Some(watch_folders),
        remote_storage: Some(remote_storage),
        // A sandbox run has no history; any other run keeps it on the platform's database
        history: sandbox.then(|| sx_feature_history::History::sandboxed(&platform)),
        // The feed repository is read through the environment lookup this app composes with, never the process environment
        update: Some(get_update(&platform, env)),
        ..sx_catalog::OptionalFeatures::default()
    };
    let (builder, table) = all_with(KernelBuilder::new(), &platform, config, optional);
    // The three shell jobs no feature owns (open the main window, the tray menu, exit) reach the app through this queue
    let shell_jobs = crate::shell_jobs::ShellJobs::default();
    let builder = builder.add(crate::shell_jobs::ShellJobsFeature::new(shell_jobs.clone()));
    // An accepted hotkey press writes `hotkey_received` (card P-05)
    let builder = builder.add(crate::perf_marks::HotkeyMarks::new(crate::perf_marks::app_mark()));
    let kernel = builder.build().map_err(|e| e.to_string())?;
    let dispatcher = Dispatcher::new(kernel.registry, kernel.store);
    // Fill the job handler table from the registry
    table.fill_from(dispatcher.registry());
    Ok(Composed {
        dispatcher,
        platform,
        tray,
        capabilities,
        capability_rows,
        bridge,
        warmup,
        pipeline,
        pin,
        viewer,
        ocr,
        data_tools,
        image_tools,
        tool_options,
        toolbar,
        screen_tools,
        window_options,
        editor,
        editor_uploads,
        presets,
        overlay,
        recorder,
        studio,
        scrolling,
        shot_sink: late_sink,
        watch_inbox,
        shell_jobs,
        upload_settings,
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

    /// Covers: [FS-19-02] the table follows the native backends: every OS has the window, cursor, scrolling and file clipboard
    /// features, and a Wayland session, which shows no program the windows of others, has none that need them.
    #[test]
    fn every_os_with_native_backends_offers_the_window_features() {
        let features = [
            PlatformFeature::WindowsDetect,
            PlatformFeature::CaptureWindow,
            PlatformFeature::CaptureCursor,
            PlatformFeature::CaptureScrolling,
        ];
        let table = |os, env: &dyn Fn(&str) -> Option<String>| {
            menu_capabilities(&machine_capabilities(os, Arch::X64, env))
        };
        // The three systems with a native bundle
        for os in [Os::Macos, Os::Windows, Os::Linux] {
            let caps = table(os, &|_| None);
            assert!(caps.is_supported(PlatformFeature::ClipboardFiles), "{os:?}");
            // Each of the window features
            for feature in features {
                assert!(caps.is_supported(feature), "{os:?} {feature:?}");
            }
        }
        let wayland = table(Os::Linux, &|key| {
            (key == "WAYLAND_DISPLAY").then(|| "wayland-0".to_owned())
        });
        // None of them on Wayland
        for feature in features {
            assert!(!wayland.is_supported(feature), "Wayland {feature:?}");
        }
        assert!(wayland.is_supported(PlatformFeature::CaptureDisplays));
    }
}
