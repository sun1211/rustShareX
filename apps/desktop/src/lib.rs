//! `sharex-desktop`: the ShareX desktop app (architect §9, plan B-4).
//!
//! Original: `Program.Main`. Ported from: `$TS apps/desktop/src/main/index.ts`. [`run`] follows §9.1: logging, flags,
//! single instance, personal folder, platform, kernel and catalog, start-up commands, tray, main window, clean quit.

/// The frame loop the app runs on: the loop of this repository (`crates/ui-host`, ADR 0024).
pub use sx_ui_host::native as ui_host;

pub mod app;
pub mod app_host;
pub mod auto_capture_host;
pub mod capture_bridge;
pub mod capture_options;
pub mod compose;
pub mod config;
pub mod counters;
#[cfg(feature = "e2e")]
pub mod e2e;
pub mod e2e_fakes;
pub mod editor_host;
pub mod effect_import;
pub mod effects_host;
pub mod error_reporter;
pub mod highlighter_hooks;
pub mod image_host;
pub mod image_tools_host;
pub mod launch_router;
pub mod logging;
pub mod main_bounds;
pub mod perf;
pub mod perf_marks;
pub mod recent_settings;
pub mod recorder_host;
pub mod region_source;
pub mod remote_host;
pub mod runtime_settings;
pub mod save_as_host;
pub mod scrolling_host;
pub mod secrets_cipher;
pub mod settings_host;
pub mod shell_jobs;
pub mod startup;
pub mod studio_host;
pub mod studio_questions;
pub mod task_lists;
pub mod telling_launcher;
pub mod tip_sink;
pub mod tool_options;
pub mod toolbar_host;
pub mod toolbar_settings;
pub mod upload_host;
pub mod video_host;
pub mod window_state;
pub mod window_tool_host;
pub mod window_tool_settings;

use app::{
    DesktopApp, LaunchQueue, ShowIntent, TrayPicks, dock_icon, install_main_window_with, prepare_tray,
    tray_icon_rgba,
};
use capture_bridge::MenuTargets;
use logging::Logger;
use std::path::PathBuf;
use std::sync::Arc;
use sx_kernel::scheduler::SystemClock;
use sx_platform::fs::Paths;
use sx_platform::native::desktop::tray::TrayHost;
use sx_platform::native::memory::map::NativeFileMapper;
use sx_platform::native::shell::guard;
use sx_platform::native::shell::paths::NativePaths;
use sx_platform::single_instance::InstanceRole;
use sx_shell::Shell;

/// Exit code: normal quit.
pub const EXIT_OK: i32 = 0;
/// Exit code: start-up failed.
pub const EXIT_FAILED: i32 = 1;

/// The policies the personal folder rules see. The e2e build can name them as JSON (`SHAREX_E2E_POLICIES`), so a test never
/// reads the machine's own.
#[cfg(feature = "e2e")]
fn folder_policies(env: &dyn Fn(&str) -> Option<String>) -> sx_config::paths::PolicyLayer {
    match e2e_fakes::E2eFakes::from_env(env).policies {
        Some(json) => sx_config::paths::parse_policy_json(&json),
        None => config::system_policies(&env("USER").unwrap_or_default()),
    }
}

/// The policies the personal folder rules see: the machine's own (managed preferences on macOS).
#[cfg(not(feature = "e2e"))]
fn folder_policies(env: &dyn Fn(&str) -> Option<String>) -> sx_config::paths::PolicyLayer {
    config::system_policies(&env("USER").unwrap_or_default())
}

/// The GPU options of eframe (plan v6 card G1): the surface keeps one frame queued instead of two (one drawable less per window;
/// egui-wgpu raises it to two itself while a window is resized), and the device keeps the texture side of eframe's own setup, 8192,
/// which limits the glyph atlas (a 16,384 atlas is never allocated).
pub fn gpu_options() -> ui_host::egui_wgpu::WgpuConfiguration {
    ui_host::egui_wgpu::WgpuConfiguration {
        surface: ui_host::egui_wgpu::SurfaceConfig {
            desired_maximum_frame_latency: Some(1),
            ..ui_host::egui_wgpu::SurfaceConfig::HIGH_THROUGHPUT
        },
        ..ui_host::egui_wgpu::WgpuConfiguration::default()
    }
}

/// How long the UI stack outlives the last window (plan v7 decision D-16).
const UI_LINGER: std::time::Duration = std::time::Duration::from_secs(60);

/// How long after the UI stack is gone its memory is returned: the threads of the graphics driver end, and free what they hold, a moment
/// after the stack was dropped.
const RELEASE_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// Returns the memory of the UI stack to the OS once the stack is gone (`state` is the name the loop publishes): what the windows used is
/// free then, and an app in the tray needs little of it.
fn release_after_down(state: &str) {
    // Every other state still uses its memory, and only the C library of Linux keeps what was freed
    if state != "down" || !cfg!(target_os = "linux") {
        return;
    }
    // Not on the event loop, which must not wait. A thread that cannot start leaves the memory where it is, which harms nothing
    let _ = std::thread::Builder::new()
        .name("sx-memory-release".to_owned())
        .spawn(|| {
            std::thread::sleep(RELEASE_AFTER);
            sx_platform::native::memory::relief::give_back_free_memory();
        });
}

/// Turns the lifecycle of the UI stack on for the own host. The e2e build keeps the stack Up with `SHAREX_E2E_UI=always`, so
/// every suite that is not about the lifecycle keeps its windows, and shortens the linger with `SHAREX_UI_LINGER_MS`. Returns
/// the options and, in the e2e build, the cell `ui.state` reads (the release build has no control channel).
fn with_ui_lifecycle(
    mut native: ui_host::NativeOptions,
    env: &dyn Fn(&str) -> Option<String>,
) -> (ui_host::NativeOptions, UiStateHandle) {
    // The cell starts as the lifecycle starts: the stack is being built
    #[cfg(feature = "e2e")]
    let cell = Arc::new(sx_control::ui_state::UiStateCell::new(
        sx_control::ui_state::UiState::Warming,
    ));
    #[cfg(not(feature = "e2e"))]
    let cell = ();
    #[cfg(feature = "e2e")]
    // `always` keeps the stack for the life of the process, the suites that do not test the lifecycle ask for it
    if env("SHAREX_E2E_UI").as_deref() == Some("always") {
        cell.set(sx_control::ui_state::UiState::Up);
        // The options go back as they are
        return (native, cell);
    }
    // The e2e build may shorten the linger; the release build never reads the variable
    #[cfg(feature = "e2e")]
    let linger = env("SHAREX_UI_LINGER_MS")
        .and_then(|value| value.parse::<u64>().ok())
        .map_or(UI_LINGER, std::time::Duration::from_millis);
    #[cfg(not(feature = "e2e"))]
    let linger = {
        // Only the e2e build reads the environment
        let _ = env;
        UI_LINGER
    };
    // The state goes to the control channel's cell by its name
    #[cfg(feature = "e2e")]
    let observer: Option<Arc<dyn Fn(&'static str) + Send + Sync>> = {
        let observer_cell = Arc::clone(&cell);
        Some(Arc::new(move |name| {
            release_after_down(name);
            // One arm per name the loop publishes
            observer_cell.set(match name {
                "down" => sx_control::ui_state::UiState::Down,
                "warming" => sx_control::ui_state::UiState::Warming,
                "linger" => sx_control::ui_state::UiState::Linger,
                _ => sx_control::ui_state::UiState::Up,
            });
        }))
    };
    // The release build has no control channel to tell
    #[cfg(not(feature = "e2e"))]
    let observer: Option<Arc<dyn Fn(&'static str) + Send + Sync>> = Some(Arc::new(release_after_down));
    // The e2e counter `gpu_surface_created` counts the devices the loop creates
    #[cfg(feature = "e2e")]
    let gpu_created: Option<Arc<dyn Fn() + Send + Sync>> =
        Some(Arc::new(|| counters::bump("gpu_surface_created")));
    #[cfg(not(feature = "e2e"))]
    let gpu_created = None;
    native.ui_lifecycle = Some(ui_host::UiLifecycle {
        linger,
        observer,
        gpu_created,
    });
    (native, cell)
}

/// What the control channel reads the state of the UI stack from: the cell of the e2e build, nothing in a release build.
#[cfg(feature = "e2e")]
type UiStateHandle = Arc<sx_control::ui_state::UiStateCell>;
/// What the control channel reads the state of the UI stack from: the cell of the e2e build, nothing in a release build.
#[cfg(not(feature = "e2e"))]
type UiStateHandle = ();

/// Runs the app until it quits and returns the process exit code. `args` excludes the program name.
pub fn run(args: &[String]) -> i32 {
    // Started by the app itself, to end FFmpeg when the app is gone: nothing else of the app runs
    if args.first().is_some_and(|arg| arg == guard::GUARD_ARG) {
        return guard::run(&args[1..], std::io::stdin());
    }
    // The perf trace starts here, so every mark is the time since the app began
    perf::init();
    perf::mark(perf::MAIN_ENTERED);
    // The e2e build lists its counters at 0 from the start
    #[cfg(feature = "e2e")]
    counters::register();
    let env = |key: &str| std::env::var(key).ok();
    // Step 2: the flags
    let startup = config::parse(args);
    let options = startup.options;
    // Step 4: the personal folder
    let paths = NativePaths::detect();
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_default();
    let documents = paths.documents();
    // The e2e build may relocate both folders so a test never touches the real ones
    #[cfg(feature = "e2e")]
    let (documents, exe_dir) = {
        let fakes = e2e_fakes::E2eFakes::from_env(&env);
        (
            fakes.documents.unwrap_or(documents),
            fakes.exe_dir.unwrap_or(exe_dir),
        )
    };
    let scratch = std::env::temp_dir().join(format!("sharex-sandbox-{}", std::process::id()));
    // A folder named by `SHAREX_PERSONAL_FOLDER` skips the rules, except when the e2e build asks for them (`$TS` `resolveFolder`)
    let named_folder = env("SHAREX_PERSONAL_FOLDER").filter(|folder| !folder.is_empty());
    #[cfg(feature = "e2e")]
    let force_resolver = e2e_fakes::E2eFakes::from_env(&env)
        .resolve_folder
        .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"));
    #[cfg(not(feature = "e2e"))]
    let force_resolver = false;
    // The policies are read only when the `PersonalPath` row can be reached: not in the sandbox, not for a named folder
    // (reading them runs `plutil` twice on macOS)
    let rules_run = !options.sandbox && (named_folder.is_none() || force_resolver);
    // The rules that can reach the policy row read them; the others never look
    let policies = if rules_run {
        folder_policies(&env)
    } else {
        sx_config::paths::PolicyLayer::default()
    };
    let variables = config::folder_variables(
        &documents,
        &paths.config(),
        config::home_variable(&env).as_deref().map(std::path::Path::new),
        std::env::vars().collect(),
    );
    // Step 4: sandbox, a named folder, then the six rules: `-portable`, a `Portable` file, the policy, `PersonalPath.cfg`, Documents
    let chosen = config::choose_personal_folder(
        &config::FolderInputs {
            options: &options,
            env_override: named_folder.as_deref(),
            force_resolver,
            documents: &documents,
            exe_dir: &exe_dir,
            scratch: &scratch,
            policies,
            variables: variables.clone(),
        },
        &config::StdFolderFs,
    );
    let personal = chosen.folder.clone();
    // Step 1: the log lives in the personal folder; the sandbox keeps it in memory
    let log = Arc::new(Logger::new(
        (!options.sandbox).then(|| personal.join("Logs")).as_deref(),
    ));
    // D9: a panic nobody caught is logged and opens the error window (Continue / Quit), as `uncaughtException` does in `$TS`
    error_reporter::install_panic_hook(Arc::clone(&log));
    log.info(&format!("ShareX {} starting", compose::VERSION));
    // Which row decided is logged, never the paths (they hold the user's name)
    log.info(&format!("personal folder: {:?}", chosen.mode));
    // Step 5: the native platform (the history database persists unless sandboxed)
    let _ = std::fs::create_dir_all(&personal);
    let history = (!options.sandbox).then(|| personal.join("History.db"));
    // A platform that cannot start ends the run
    let platform = match compose::native_platform(&env("USER").unwrap_or_default(), history) {
        Ok(platform) => platform,
        Err(error) => {
            log.info(&format!("platform failed: {error}"));
            // Nothing can run without a platform
            return EXIT_FAILED;
        }
    };
    // The e2e build may swap the screens for a display-layout fixture so captures return known pixels
    #[cfg(feature = "e2e")]
    let platform = {
        let mut platform = platform;
        e2e::register_screen(Arc::clone(&platform.capturer));
        // The fake window list is read first: the fixture capturer needs it to capture a window, the inspector to list one
        let scripted = e2e_fakes::E2eFakes::from_env(&env)
            .fake_windows
            // A readable list becomes the scripted inspector
            .and_then(|json| match e2e_fakes::scripted_windows(&json) {
                Ok(inspector) => Some(inspector),
                // A bad list is logged and the real windows stay
                Err(error) => {
                    log.info(&format!("fake windows: {error}"));
                    None
                }
            });
        // A fixture that cannot load is logged and the real screens stay
        if let Some(folder) = e2e_fakes::E2eFakes::from_env(&env).fake_capture {
            // The fixture's displays replace both the display list and the capturer
            match sx_platform::fake::FixtureScreenCapturer::from_folder(&folder) {
                Ok(fixture) => {
                    // The listed windows can be captured too, cut out of the display they sit on
                    let fixture = match &scripted {
                        Some(inspector) => {
                            use sx_platform::windows::WindowInspector;
                            fixture.with_windows(inspector.list_windows(true).unwrap_or_default())
                        }
                        None => fixture,
                    };
                    platform.displays = Arc::new(fixture.clone());
                    // A grab that takes time, when asked for: the fixture answers at once, a real screen does not
                    platform.capturer = match e2e_fakes::E2eFakes::from_env(&env).grab_delay_ms {
                        Some(ms) => Arc::new(e2e_fakes::SlowCapturer::new(
                            Arc::new(fixture),
                            std::time::Duration::from_millis(ms),
                        )),
                        None => Arc::new(fixture),
                    };
                }
                Err(error) => log.info(&format!("fake capture: {error}")),
            }
        }
        // The fake window list replaces the real one so the overlay snaps to known rectangles
        if let Some(inspector) = scripted {
            // One shared instance: the controller must know the same windows the list shows ("window 101"), not the real OS ones
            let inspector = Arc::new(inspector);
            platform.windows = inspector.clone();
            platform.window_controller = inspector;
        }
        // Recording fakes replace the clipboard, the launcher and the sound player so tests can read them
        let fakes = e2e::Fakes {
            clipboard: sx_platform::fake::RecordingClipboard::new(),
            launcher: sx_platform::fake::RecordingLauncher::new(),
            sound: sx_platform::fake::RecordingSoundPlayer::new(),
            hotkeys: sx_platform::fake::FakeGlobalHotkeys::new(),
            dialogs: sx_platform::fake::ScriptedDialogs::new(),
            printer: sx_platform::fake::RecordingPrinter::new(),
            // `SHAREX_E2E_FAKE_CLOCK=1` replaces the shell's clock by one a test moves
            clock: e2e_fakes::E2eFakes::from_env(&env)
                .fake_clock
                .then(sx_kernel::scheduler::FakeClock::new),
        };
        platform.clipboard = Arc::new(fakes.clipboard.clone());
        platform.launcher = Arc::new(fakes.launcher.clone());
        // `SHAREX_E2E_REAL_SOUND=1` keeps the real speakers, for a run by hand that must be heard
        if env("SHAREX_E2E_REAL_SOUND").as_deref() != Some("1") {
            platform.sound = Arc::new(fakes.sound.clone());
        }
        // The Studio records through the scripted FFmpeg of a test; `SHAREX_E2E_REAL_SCREEN=1` keeps the screen of the OS for a run by hand
        if env("SHAREX_E2E_REAL_SCREEN").as_deref() != Some("1") {
            platform.screen_streamer = Arc::new(sx_platform::native::unsupported::Unsupported);
        }
        // The sound of the computer is refused, as without the permission: a test must never record what the developer listens to
        platform.system_audio = Arc::new(sx_platform::fake::FakeMediaDevices::default());
        // Global hotkeys are faked too: the real ones would grab keys of the developer's machine
        platform.hotkeys = Arc::new(fakes.hotkeys.clone());
        // Native pickers and the printer are scripted: a real dialog would block the test for ever
        platform.dialogs = Arc::new(fakes.dialogs.clone());
        platform.printer = Arc::new(fakes.printer.clone());
        // `SHAREX_E2E_FAKE_INTEGRATION=1`: the run-at-login, shell-extension and browser-host switches live in memory, so a test can
        // flip them without writing the developer's LaunchAgents or browser manifests
        if e2e_fakes::E2eFakes::from_env(&env).fake_integration {
            platform.integration = Arc::new(sx_platform::fake::FakeIntegration::new());
        }
        // Secrets stay in memory: the real Keychain blocks startup on an unlock prompt and holds the developer's data
        platform.secure_store = Arc::new(sx_platform::fake::MemorySecureStore::new());
        e2e::register_fakes(fakes);
        // Fixed permission answers let a test show a denied row
        if let Some(json) = e2e_fakes::E2eFakes::from_env(&env).permissions {
            let permissions = e2e::fake_permissions(&json);
            // Whoever may not listen to the mouse gets no hook, as on macOS
            if permissions.hides_clicks() {
                platform.hooks = Arc::new(sx_platform::fake::FakeInputHooks::refused());
            }
            platform.permissions = Arc::new(permissions);
        }
        platform
    };
    // Step 3: a second instance forwards its arguments and exits
    if !options.multi {
        // A guard that cannot be taken is treated as primary: better two windows than none
        if let Ok(InstanceRole::Secondary) = platform.single_instance.acquire() {
            log.info("second instance: forwarding arguments");
            let forwarded = platform.single_instance.forward(startup.args.clone());
            // Exit 0 when the first instance got the arguments
            return if forwarded.is_ok() { EXIT_OK } else { EXIT_FAILED };
        }
    }
    // Every feature takes `platform.http` when it is built, so the client they share is the one that follows the proxy settings
    let proxy_http = Arc::new(upload_host::ProxiedHttp::new(Arc::clone(&platform.http)));
    let platform = {
        let mut platform = platform;
        platform.http = proxy_http.clone();
        platform
    };
    // R-07: the window opens where and how big it was left, when the settings remember it. The settings feature has not loaded
    // the document yet (it loads inside the creator of `show`), so the saved values are read from the file now, while this
    // function still owns the platform.
    let main_start = {
        let saved = main_bounds::saved_bounds_of_file(platform.fs.as_ref(), &personal);
        // Displays that cannot be listed hold no point, so a saved position is then dropped and the system places the window;
        // they are listed only when a saved position has to be checked (it asks the window server)
        main_bounds::start_bounds_on(&saved, platform.displays.as_ref())
    };
    // The SilentRun and ShowTray settings decide with `-silent` whether the main window opens; the file is read now for the
    // same reason as the bounds
    let silent_run = main_bounds::silent_run_of_file(platform.fs.as_ref(), &personal);
    let show_tray = main_bounds::show_tray_of_file(platform.fs.as_ref(), &personal);
    // Steps 6–7: kernel and catalog; a failure here is a bug in the composition
    let composed = match compose::compose_in(
        platform,
        &personal,
        &env,
        options.sandbox,
        chosen.config_file.as_deref(),
    ) {
        Ok(composed) => composed,
        Err(error) => {
            log.info(&format!("compose failed: {error}"));
            // Nothing can run without the kernel
            return EXIT_FAILED;
        }
    };
    perf::mark(perf::KERNEL_READY);
    // The screenshots folder expands `%MyDocuments%`-style variables and anchors a relative path at the application's folder
    composed.pipeline.set_folder_resolver(config::folder_resolver(
        variables,
        exe_dir.to_string_lossy().into_owned(),
    ));
    let code = show(
        composed,
        startup.options,
        startup.args,
        &log,
        &personal,
        proxy_http,
        WindowStart {
            folder_notice: chosen.notice,
            bounds: main_start,
            silent_run,
            show_tray,
        },
    );
    // Clean quit: release the guard, drop the sandbox
    if options.sandbox {
        let _ = std::fs::remove_dir_all(&scratch);
    }
    log.info("ShareX quit");
    code
}

/// The OS integrations of the Integration page: the integration service of the kernel when this OS has one (the rows of `$TS`
/// `integration/model.ts` for the OS), else the platform's own five switches.
fn settings_integrations(
    dispatcher: &sx_kernel::Dispatcher,
    integration: &Arc<dyn sx_platform::integration::Integration>,
) -> Arc<dyn sx_feature_settings::ui::editors::IntegrationList> {
    // The service sits in the kernel only where a backend was composed
    match dispatcher.view().get::<sx_feature_integration::IntegrationEnv>() {
        Some(env) => Arc::new(settings_host::ServiceIntegrations::new(Arc::clone(&env.0))),
        None => Arc::new(settings_host::PlatformIntegrations::new(Arc::clone(integration))),
    }
}

/// Routes the presses of the OS hotkeys into the kernel's inbox; without it no registered hotkey does anything.
fn install_hotkey_sink(shell: &mut Shell, hotkeys: &Arc<dyn sx_platform::input::GlobalHotkeys>) {
    // The runtime exists once the shell is built; without one there is nobody to post to
    let Some(runtime) = shell.dispatcher().runtime() else {
        return;
    };
    let post = sx_feature_hotkeys::press_sink(runtime.sender(), Arc::new(SystemClock::new()));
    // The press is marked before it is posted, so the mark is the moment the OS told the app
    let sink: sx_platform::input::HotkeySink = Box::new(move |id| {
        perf::mark(perf::HOTKEY_PRESSED);
        post(id);
    });
    // A platform without global hotkeys refuses the sink; the registrations fail on their own then
    let _ = hotkeys.set_sink(sink);
}

/// The file system the thumbnail grid reads its pictures from and checks the task menu's files on.
fn tile_files(fs: &Arc<dyn sx_platform::fs::FileSystem>) -> sx_feature_main_window::ui::Files {
    let (reader, checker) = (Arc::clone(fs), Arc::clone(fs));
    sx_feature_main_window::ui::Files {
        // An unreadable file leaves the glyph on its tile
        read: Arc::new(move |path| reader.read(std::path::Path::new(path)).ok()),
        // `stat` answers `NotFound` for a file that is gone
        exists: Arc::new(move |path| checker.stat(std::path::Path::new(path)).is_ok()),
    }
}

/// What start-up worked out before the window exists, for `show`.
struct WindowStart {
    /// The message to show when the personal folder could not be created and the default one is used (R-06).
    folder_notice: Option<String>,
    /// Where and how big the main window opens (R-07).
    bounds: sx_menu_model::MainBounds,
    /// The `SilentRun` setting: the main window stays closed at start, like `-silent`.
    silent_run: bool,
    /// The `ShowTray` setting: without the icon a silent start still opens the window.
    show_tray: bool,
}

/// Steps 8–15: start-up commands, tray, main window, event loop. `launch_args` is this launch's command line
/// (without the program name); the first frame runs it like the lines later launches forward.
fn show(
    composed: compose::Composed,
    options: sx_cli_args::StartupOptions,
    launch_args: Vec<String>,
    log: &Arc<Logger>,
    personal: &std::path::Path,
    proxy_http: Arc<upload_host::ProxiedHttp>,
    window_start: WindowStart,
) -> i32 {
    let compose::Composed {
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
        shot_sink,
        watch_inbox,
        shell_jobs,
        upload_settings,
    } = composed;
    let personal = personal.to_path_buf();
    let pipeline_for_editor = Arc::clone(&pipeline);
    let platform_for_editor = platform.clone();
    let single = Arc::clone(&platform.single_instance);
    let dialogs = Arc::clone(&platform.dialogs);
    let save_as_dialogs = Arc::clone(&platform.dialogs);
    let tile_fs = Arc::clone(&platform.fs);
    let integration = Arc::clone(&platform.integration);
    let launcher = Arc::clone(&platform.launcher);
    let hotkeys = Arc::clone(&platform.hotkeys);
    let image_platform = image_host::ImagePlatform {
        fs: Arc::clone(&platform.fs),
        dialogs: Arc::clone(&platform.dialogs),
    };
    let effects_platform = effects_host::EffectsPlatform {
        fs: Arc::clone(&platform.fs),
        dialogs: Arc::clone(&platform.dialogs),
        clipboard: Arc::clone(&platform.clipboard),
        launcher: Arc::clone(&platform.launcher),
        temp: platform.paths.temp(),
    };
    #[cfg(feature = "e2e")]
    let copy_clipboard = Arc::clone(&platform.clipboard);
    let video_host_slot = video_host::native_host(
        &platform,
        std::env::var("PATH").unwrap_or_default(),
        Arc::clone(&pipeline),
        tool_options.thumbnail.clone(),
    );
    let (windows, displays) = (Arc::clone(&platform.windows), Arc::clone(&platform.displays));
    let WindowStart {
        folder_notice,
        bounds: start,
        silent_run,
        show_tray,
    } = window_start;
    // `-silent` or the SilentRun setting hide the window while the tray icon is shown (`DesktopApp::new` also keeps it when the
    // icon could not be made)
    let silent = !startup::should_show_main_window(options.silent, silent_run, show_tray);
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ShareX")
        .with_inner_size([start.width as f32, start.height as f32])
        .with_min_inner_size(main_bounds::MIN_SIZE)
        // The ShareX logo in the Dock (eframe shows its own egui logo without one)
        .with_icon(dock_icon())
        .with_visible(!silent);
    // A remembered position replaces the centred start
    if let (Some(x), Some(y)) = (start.x, start.y) {
        viewport = viewport.with_position([x as f32, y as f32]);
    }
    let native = ui_host::NativeOptions {
        viewport,
        // eframe's centring would override a position given above, so it applies only without one
        centered: start.x.is_none() || start.y.is_none(),
        wgpu_options: gpu_options(),
        ..Default::default()
    };
    // The e2e app on macOS must not take the keyboard from the developer's app when a test launches it
    #[cfg(all(feature = "e2e", target_os = "macos"))]
    let native = e2e::launch_without_activation(native);
    let show = ShowIntent::default();
    let app_log = Arc::clone(log);
    // The shell is built inside the window loop; its quit handle comes back here to tell a restart from a quit
    let quit_handle: Arc<std::sync::Mutex<Option<sx_shell::QuitIntent>>> = Arc::default();
    let quit_slot = Arc::clone(&quit_handle);
    // The lifecycle of the UI stack (plan v7 card K7-09)
    #[cfg_attr(not(feature = "e2e"), allow(unused_variables))]
    let (native, ui_state_for_control) = with_ui_lifecycle(native, &|key: &str| std::env::var(key).ok());
    let result = ui_host::run_native(
        "ShareX",
        native,
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            #[cfg(feature = "e2e")]
            let clock = e2e::shell_clock();
            #[cfg(not(feature = "e2e"))]
            let clock: Arc<dyn sx_kernel::scheduler::Clock> = Arc::new(SystemClock::new());
            // The system font is mapped, not read onto the heap (plan v6 card L6)
            let mut shell = Shell::with_file_mapper(ctx, dispatcher, clock, &NativeFileMapper)?;
            // Everything off the UI thread that must nudge the UI holds a clone of this waker, never the context
            let waker = shell.waker();
            // A Wayland compositor shows every window that exists
            shell.set_hides_windows(!compose::is_wayland(compose::current_os(), &|key| {
                std::env::var(key).ok()
            }));
            // A toast window's first drawn content is the toast's first frame
            shell.on_first_frame(Box::new(|kind| {
                // Only the toast kinds are marked; the other windows have no mark
                if kind.class() == sx_shell::ViewportClass::Toast {
                    perf::mark(perf::TOAST_FIRST_FRAME);
                }
            }));
            // Presses of the OS hotkeys reach the kernel as `hotkeys.press`, stamped with the clock
            install_hotkey_sink(&mut shell, &hotkeys);
            // File events of the watched folders reach the kernel the same way
            if let Some(runtime) = shell.dispatcher().runtime() {
                watch_inbox.connect(runtime.sender());
            }
            // Steps 8–10 before the tray and window: they only need the dispatcher
            startup::run(shell.dispatcher(), &options, &capability_rows, &app_log);
            startup::read_permissions(shell.dispatcher(), &personal, &app_log);
            // Keep the quit handle for the relaunch decision after the loop; a poisoned slot only loses the restart
            if let Ok(mut slot) = quit_slot.lock() {
                *slot = Some(shell.quit_intent());
            }
            // Step 11: the tray; a failure leaves the window reachable (S-NEW-05)
            let targets = MenuTargets::new(Arc::clone(&windows), Arc::clone(&displays));
            // The host posts the debug log upload to the kernel's inbox; taken before the shell is lent to the install
            let host_inbox = shell.sender();
            // The task settings window's device and OCR language lists: the OCR host's languages, the recording feature's catalog
            let task_lists = task_lists::TaskLists::new({
                let ocr_io = Arc::clone(ocr.io());
                Box::new(move || {
                    // The languages the OCR host lists, as combo entries
                    ocr_io
                        .languages()
                        .into_iter()
                        .map(|l| sx_feature_workflows::task::values::ListEntry {
                            id: l.code.to_owned(),
                            name: l.name.to_owned(),
                        })
                        .collect()
                })
            });
            // The list is chosen before the shell is lent to the install
            let integrations = settings_integrations(shell.dispatcher(), &integration);
            let (menu, rows) = install_main_window_with(
                &mut shell,
                &app_log,
                &capabilities,
                &targets,
                app::SettingsExtras {
                    integrations,
                    launcher: Arc::clone(&launcher),
                    personal_folder: personal.to_string_lossy().into_owned(),
                    host: Arc::new(app_host::DesktopHost::new(
                        Arc::clone(&launcher),
                        Arc::clone(&integration),
                        personal.clone(),
                        host_inbox,
                    )),
                    task_lists: task_lists.clone(),
                },
                tile_files(&tile_fs),
                // The Browse… buttons of the settings windows pick through the native dialogs
                Some(Arc::clone(&dialogs)),
            );
            effects_host::install_effects_window(&mut shell, &app_log, effects_platform, &personal);
            image_host::install_image_windows(
                &mut shell,
                &app_log,
                image_platform,
                image_host::ImageHubs {
                    pin: pin.clone(),
                    viewer: viewer.clone(),
                    ocr: ocr.clone(),
                    data_tools: data_tools.clone(),
                    tools_image: image_tools.clone(),
                    screen_tools: screen_tools.clone(),
                    // The window holds the same page the Task settings list under Tools
                    highlighter_form: app::task_page_form(
                        &capabilities,
                        task_lists.source(),
                        "t-tools-mouse-highlighter",
                    ),
                },
            );
            toolbar_host::install_toolbar_windows(&mut shell, &app_log, &toolbar);
            let services = Arc::new(editor_host::DesktopEditorServices::new(
                Arc::clone(&pipeline_for_editor),
                pin.clone(),
                platform_for_editor.paths.documents(),
                Arc::clone(&app_log),
                editor_uploads.clone(),
                Arc::clone(&toolbar.print),
            ));
            editor_host::install_editor_window(
                &mut shell,
                &app_log,
                &platform_for_editor,
                editor.clone(),
                services,
            );
            recorder_host::install_recorder_windows(
                &mut shell,
                &app_log,
                recorder.clone(),
                Arc::clone(&dialogs),
            );
            let scrolling_hub = scrolling_host::install_scrolling_window(
                &mut shell,
                &app_log,
                &platform_for_editor,
                Arc::clone(recorder.services()),
                Arc::clone(&scrolling),
                editor_uploads.clone(),
                // The e2e build scrolls a scripted page when `SHAREX_E2E_FAKE_SCROLL` is `1` or `true`
                #[cfg(feature = "e2e")]
                e2e_fakes::E2eFakes::from_env(&|key| std::env::var(key).ok())
                    .fake_scroll
                    .filter(|value| matches!(value.as_str(), "1" | "true"))
                    .map(|_| Arc::new(e2e_fakes::ScrollPage::new())),
            );
            auto_capture_host::install_auto_capture(
                &mut shell,
                &app_log,
                Arc::clone(recorder.services()),
                &shot_sink,
                editor_uploads.clone(),
            );
            video_host::install_video_windows(&mut shell, &app_log, video_host_slot.clone());
            studio_host::install_studio_windows(
                &mut shell,
                &app_log,
                (Arc::clone(&studio), waker.as_fn()),
                recorder.clone(),
                &platform_for_editor,
            );
            // A recorder note off the UI thread wakes it
            recorder.set_waker(waker.as_fn());
            // What a Studio recording goes on without reaches the user as a toast
            if let (Some(recorder), Some(runtime)) = (recorder.recorder(), shell.dispatcher().runtime()) {
                recorder.subscribe(sx_feature_recording::commands::left_out_sink(runtime.sender()));
            }
            // A picture queued off the UI thread (auto capture, scrolling capture) wakes it the same way
            editor_uploads.set_waker(waker.as_fn());
            app::install_settings_dialogs(
                &mut shell,
                &app_log,
                Arc::new(settings_host::NativeSettingsHost::new(
                    Arc::clone(&dialogs),
                    Arc::clone(&launcher),
                )),
            );
            // The start screen opens while the setting is on (an e2e run opens it only when a test asks)
            #[cfg(feature = "e2e")]
            let start_allowed = e2e_fakes::E2eFakes::from_env(&|key| std::env::var(key).ok())
                .start_screen
                .is_some();
            #[cfg(not(feature = "e2e"))]
            let start_allowed = true;
            // Open it through the shell's own intent so it follows the normal window rules
            if startup::start_screen_wanted(shell.dispatcher(), start_allowed) {
                shell.push_intent(sx_shell::intents::Intent::OpenViewport(
                    sx_shell::ViewportKind::StartScreen,
                ));
            }
            // The capture threads queue window changes and messages for this UI thread
            bridge.attach(waker.clone());
            // A pin or viewer opened off the UI thread wakes it
            pin.set_waker(waker.as_fn());
            viewer.set_waker(waker.as_fn());
            editor.set_waker(waker.as_fn());
            ocr.hub().set_waker(waker.as_fn());
            data_tools.hub().set_waker(waker.as_fn());
            image_tools.hub().set_waker(waker.as_fn());
            screen_tools.hub().set_waker(waker.as_fn());
            // The scrolling capture loop reports on its own thread; the hub wakes the UI, so its windows do not poll
            scrolling_hub.set_waker(waker.as_fn());
            bridge.set_visible(!silent);
            // The native path is warmed once at start, off the UI thread, only with the permission granted
            std::thread::spawn(move || warmup.warm_started());
            let picks = TrayPicks::default();
            // What the tray shows, kept current by the app and read by the e2e control channel
            let tray_observer = app::TrayObserver::default();
            prepare_tray(&tray, &waker, menu, &picks);
            // A missing icon leaves the window as the only way in
            let host = match TrayHost::new(&tray, tray_icon_rgba(), 32, 32) {
                Ok(host) => {
                    perf::mark(perf::TRAY_READY);
                    Some(host)
                }
                Err(error) => {
                    app_log.info(&format!("tray unavailable: {error}"));
                    None
                }
            };
            // R-19: the menu bar and the Dock menu send their clicks through the same menu-event handler as the tray (the OS has
            // one per process), so it is set here even when the icon could not be made
            sx_platform::native::desktop::tray::route_menu_events(&tray);
            // This launch's command line goes first; a second launch's follows through the same queue
            let launches = LaunchQueue::default();
            launches.push(launch_args);
            // A second launch queues its command line; whether it also shows this window is `$TS` `planSecondLaunch`
            let wake = show.clone();
            let wake_waker = waker.clone();
            let forwarded = launches.clone();
            let _ = single.set_receiver(Box::new(move |args| {
                perf::mark(perf::LAUNCH_RECEIVED);
                // Decided before the arguments move into the queue
                let activate = app::should_activate_for_second_launch(!args.is_empty(), wake.is_visible());
                // A launch without arguments also puts the tray icon back (`planSecondLaunch`: `refreshTray`)
                if args.is_empty() {
                    wake.request_tray_refresh();
                }
                forwarded.push(args);
                // A launch with arguments never shows a window that is hidden in the tray
                if activate {
                    wake.request();
                }
                // The queue is read by a frame either way: the arguments run without the window
                wake_waker.wake();
            }));
            // An uploader that needs an answer (email, YouTube, server trust, a custom uploader's select) asks through the dialog
            // window: the engine, read from the upload feature's slice, gets the host, and the pump below shows the questions
            let upload_engine = shell
                .dispatcher()
                .view()
                .get::<sx_feature_upload::state::UploadEnv>()
                .and_then(|env| env.0.services.clone());
            let upload_dialogs = Arc::new(upload_host::UploadDialogs::new(waker.as_fn()));
            // A build without the upload engine has no uploader to ask
            if let Some(engine) = &upload_engine {
                engine.set_dialogs(upload_dialogs.clone());
            }
            // A test can ask the same questions through the control channel (the mock host has no FTPS or SFTP server)
            #[cfg(feature = "e2e")]
            e2e::register_upload_dialogs(Arc::clone(&upload_dialogs));
            // The same for the dialogs no product flow asks yet (select box, error window)
            #[cfg(feature = "e2e")]
            let prompt_hook = Arc::new(e2e::PromptHook::new(waker.as_fn()));
            #[cfg(feature = "e2e")]
            e2e::register_prompt_hook(Arc::clone(&prompt_hook));
            // Step 12: the control channel, only in an e2e build and only when both variables are set
            #[cfg(feature = "e2e")]
            e2e::register_editor(editor.clone());
            #[cfg(feature = "e2e")]
            e2e::register_pin(pin.clone());
            #[cfg(feature = "e2e")]
            e2e::register_toolbar(Arc::clone(&toolbar.hub));
            #[cfg(feature = "e2e")]
            e2e::register_viewer(viewer.clone());
            #[cfg(feature = "e2e")]
            e2e::register_scrolling(Arc::clone(&scrolling));
            #[cfg(feature = "e2e")]
            let hook = e2e::start(
                ctx,
                waker.clone(),
                ui_state_for_control,
                shell.quit_intent(),
                &app_log,
                e2e::TrayProbe {
                    observer: tray_observer.clone(),
                    picks: picks.clone(),
                    tray: tray.clone(),
                },
                &|key| std::env::var(key).ok(),
            );
            #[cfg_attr(not(feature = "e2e"), allow(unused_mut))]
            let settings_log = Arc::clone(&app_log);
            let marker_folder = personal.clone();
            let marker_log = Arc::clone(&app_log);
            let feed_log = Arc::clone(&app_log);
            let mut app = DesktopApp::new(shell, show, tray, host, app_log, silent, launches);
            // A personal folder that could not be created was replaced by the default one: say so (flow 01 section 2)
            if let Some(message) = folder_notice {
                app.show_error_box(message);
            }
            app.set_upload_dialogs(upload_host::DialogPump::new(upload_dialogs));
            // The window the panic hook raises
            app.set_error_reporter(error_reporter::ErrorReporter::new(
                error_reporter::panic_reports(),
                Arc::clone(log),
            ));
            #[cfg(feature = "e2e")]
            app.set_e2e_prompts(e2e::PromptPump::new(prompt_hook));
            // `-ImageEffect <file.sxie>` imports through the same package reader as the image effects window
            app.set_effect_imports(effect_import::EffectImports::new(
                sx_feature_effects::service::EffectsFiles::new(
                    Arc::clone(&tile_fs),
                    personal.join("ImageEffects"),
                ),
            ));
            app.set_tray_menu(rows, picks);
            // R-19: the macOS menu bar and Dock menu
            app.enable_app_menus();
            // The Help menu opens pages in the browser
            app.set_launcher(Arc::clone(&launcher));
            // The jobs that open the main window, pop the tray menu or exit, and the recorder an exit asks about
            app.set_shell_jobs(shell_jobs, recorder.clone());
            // `-AutoClose` ends the run when the task queue drains
            app.set_auto_close(options.auto_close);
            app.set_observer(tray_observer);
            // The e2e build records copied text on the platform clipboard too
            #[cfg(feature = "e2e")]
            {
                let clipboard = Arc::clone(&copy_clipboard);
                app.set_copy_sink(Box::new(move |text| {
                    let _ = clipboard.write_text(text);
                }));
            }
            // The minimize hook asks the bridge for the window change; the bridge moves into the app next
            let minimize_bridge = bridge.clone();
            app.set_capture(bridge, capabilities, targets);
            // The region overlay windows answer the capture flow waiting on the hub
            app.set_overlay(overlay.clone(), &waker);
            // A minimized auto capture run hides the main window
            app.add_frame_hook(auto_capture_host::minimize_hook(minimize_bridge));
            // The options of the auto capture and scrolling capture windows come back after a restart (F-AUTO-01, F-SCR-06)
            app.add_frame_hook(capture_options::auto_capture_hook());
            // The FFmpeg path of the settings reaches the recording feature (the device lists and the checks)
            app.add_frame_hook(capture_options::ffmpeg_path_hook());
            app.add_frame_hook(capture_options::scrolling_hook(Arc::clone(&scrolling_hub)));
            // The runtime settings host keeps the pipeline save folder and the upload step in step with the settings
            app.add_frame_hook(runtime_settings::frame_hook(
                pipeline,
                personal,
                proxy_http,
                Box::new(move |message| settings_log.info(message)),
            ));
            // An upload to a destination that is not set up opens that destination's settings page (R-18)
            app.add_frame_hook(upload_host::settings_hook(upload_settings));
            // The recent tasks follow the RecentTasks settings, and the list is stored in the document when saving is on
            app.add_frame_hook(recent_settings::frame_hook());
            // The tools' options follow the settings document and every edit of a tool is saved with the settings
            for hook in tool_options.frame_hooks() {
                app.add_frame_hook(hook);
            }
            // The highlighter starts with the app when its options say so (after the options were read), and a recording
            // that asked for it holds it on
            app.add_frame_hook(highlighter_hooks::frame_hook());
            // The task settings window's device lists follow the shared catalog and ask for it when a combo is drawn
            app.add_frame_hook(task_lists.frame_hook());
            // The effect presets of the settings reach the after-capture effects step
            app.add_frame_hook(presets.frame_hook());
            // The toolbar, quick task and print settings follow the settings document, and their edits are saved
            app.add_frame_hook(toolbar.settings.frame_hook());
            // The borderless tool's options follow the settings document
            app.add_frame_hook(window_options.frame_hook());
            // The editor options of the settings reach the window
            app.add_frame_hook(editor_host::settings_hook(editor.clone()));
            // Tasks waiting for the editor get a session; finished sessions answer their task
            app.add_frame_hook(editor_host::frame_hook(
                sx_catalog::editor_tasks::EditorTasks::new(editor.clone(), Arc::clone(&pipeline_for_editor)),
                editor_uploads,
            ));
            // A task that waits for a path ("Save image to file as...") gets the system's save dialog
            app.add_frame_hook(save_as_host::frame_hook(save_as_dialogs));
            // The debug log window shows what the app logs
            app.add_frame_hook(startup::log_feed_hook(Arc::clone(&feed_log)));
            // The onboarding marker is written once the user finishes
            app.add_frame_hook(startup::onboarding_marker_hook(
                marker_folder,
                Arc::clone(&marker_log),
            ));
            // The hook answers control calls on the UI thread
            #[cfg(feature = "e2e")]
            // Only an e2e build with both variables has a hook
            if let Some(hook) = hook {
                app.add_frame_hook(hook);
            }
            perf::mark(perf::UI_READY);
            Ok(Box::new(app))
        }),
    );
    // Release the single-instance guard whatever way the loop ended
    let _ = platform.single_instance.release();
    // A restart starts the app again once the guard is free
    let restart = quit_handle
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(sx_shell::QuitIntent::restart_requested))
        .unwrap_or(false);
    // Only an asked-for restart relaunches
    if restart {
        // The e2e build must not start a second app
        #[cfg(feature = "e2e")]
        let runner: Arc<dyn sx_platform::process::ProcessRunner> =
            Arc::new(sx_platform::fake::FakeProcessRunner::new());
        #[cfg(not(feature = "e2e"))]
        let runner = Arc::clone(&platform.process);
        relaunch(&*runner, log);
    }
    // The loop ended normally or with a window-system error
    match result {
        Ok(()) => EXIT_OK,
        Err(error) => {
            log.info(&format!("window failed: {error}"));
            EXIT_FAILED
        }
    }
}

/// Starts this executable again with `-silent` (argv only, no shell); the e2e build records the call instead.
fn relaunch(runner: &dyn sx_platform::process::ProcessRunner, log: &Logger) {
    // A path that cannot be found leaves the user to start the app by hand
    let Ok(exe) = std::env::current_exe() else {
        log.info("restart: the executable path is unknown");
        return;
    };
    let request = sx_platform::process::SpawnRequest {
        program: exe.to_string_lossy().into_owned(),
        args: vec!["-silent".to_owned()],
        env: Vec::new(),
        cwd: None,
    };
    log.info(&format!(
        "restart: relaunch {} {}",
        request.program,
        request.args.join(" ")
    ));
    // A failed start is logged
    if let Err(error) = runner.spawn(request) {
        log.info(&format!("restart: {error}"));
    }
}
