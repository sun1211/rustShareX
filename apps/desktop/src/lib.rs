//! `sharex-desktop`: the ShareX desktop app (architect §9, plan B-4).
//!
//! Original: `Program.Main`. Ported from: `$TS apps/desktop/src/main/index.ts`. [`run`] follows §9.1: logging, flags,
//! single instance, personal folder, platform, kernel and catalog, start-up commands, tray, main window, clean quit.

pub mod app;
pub mod capture_bridge;
pub mod compose;
pub mod config;
#[cfg(feature = "e2e")]
pub mod e2e;
#[cfg(feature = "e2e")]
pub mod e2e_fakes;
pub mod logging;
pub mod startup;

use app::{DesktopApp, ShowIntent, TrayPicks, install_main_window, prepare_tray, tray_icon_rgba};
use capture_bridge::MenuTargets;
use eframe::egui;
use logging::Logger;
use std::path::PathBuf;
use std::sync::Arc;
use sx_kernel::scheduler::SystemClock;
use sx_platform::fs::Paths;
use sx_platform::native::desktop::tray::TrayHost;
use sx_platform::native::shell::paths::NativePaths;
use sx_platform::single_instance::InstanceRole;
use sx_shell::Shell;

/// Exit code: normal quit.
pub const EXIT_OK: i32 = 0;
/// Exit code: start-up failed.
pub const EXIT_FAILED: i32 = 1;

/// Runs the app until it quits and returns the process exit code. `args` excludes the program name.
pub fn run(args: &[String]) -> i32 {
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
    let personal = config::personal_folder(
        &options,
        env("SHAREX_PERSONAL_FOLDER").as_deref(),
        &documents,
        &exe_dir,
        &scratch,
    );
    // Step 1: the log lives in the personal folder; the sandbox keeps it in memory
    let log = Arc::new(Logger::new(
        (!options.sandbox).then(|| personal.join("Logs")).as_deref(),
    ));
    log.info(&format!("ShareX {} starting", compose::VERSION));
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
        // A fixture that cannot load is logged and the real screens stay
        if let Some(folder) = e2e_fakes::E2eFakes::from_env(&env).fake_capture {
            // The fixture's displays replace both the display list and the capturer
            match sx_platform::fake::FixtureScreenCapturer::from_folder(&folder) {
                Ok(fixture) => {
                    platform.displays = Arc::new(fixture.clone());
                    platform.capturer = Arc::new(fixture);
                }
                Err(error) => log.info(&format!("fake capture: {error}")),
            }
        }
        // Recording fakes replace the clipboard, the launcher and the sound player so tests can read them
        let fakes = e2e::Fakes {
            clipboard: sx_platform::fake::RecordingClipboard::new(),
            launcher: sx_platform::fake::RecordingLauncher::new(),
            sound: sx_platform::fake::RecordingSoundPlayer::new(),
        };
        platform.clipboard = Arc::new(fakes.clipboard.clone());
        platform.launcher = Arc::new(fakes.launcher.clone());
        platform.sound = Arc::new(fakes.sound.clone());
        e2e::register_fakes(fakes);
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
    // Steps 6–7: kernel and catalog; a failure here is a bug in the composition
    let composed = match compose::compose(platform, &personal, &env) {
        Ok(composed) => composed,
        Err(error) => {
            log.info(&format!("compose failed: {error}"));
            // Nothing can run without the kernel
            return EXIT_FAILED;
        }
    };
    let code = show(composed, startup.options, &log);
    // Clean quit: release the guard, drop the sandbox
    if options.sandbox {
        let _ = std::fs::remove_dir_all(&scratch);
    }
    log.info("ShareX quit");
    code
}

/// Steps 8–15: start-up commands, tray, main window, event loop.
fn show(composed: compose::Composed, options: sx_cli_args::StartupOptions, log: &Arc<Logger>) -> i32 {
    let compose::Composed {
        dispatcher,
        platform,
        tray,
        capabilities,
        bridge,
        warmup,
    } = composed;
    let single = Arc::clone(&platform.single_instance);
    let (windows, displays) = (Arc::clone(&platform.windows), Arc::clone(&platform.displays));
    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ShareX")
            .with_inner_size([900.0, 720.0])
            .with_min_inner_size([760.0, 480.0])
            .with_visible(!options.silent),
        centered: true,
        ..Default::default()
    };
    let show = ShowIntent::default();
    let app_log = Arc::clone(log);
    let result = eframe::run_native(
        "ShareX",
        native,
        Box::new(move |cc| {
            let ctx = cc.egui_ctx.clone();
            let mut shell = Shell::new(&ctx, dispatcher, Arc::new(SystemClock::new()))?;
            // Steps 8–10 before the tray and window: they only need the dispatcher
            startup::run(shell.dispatcher(), &options, &app_log);
            // Step 11: the tray; a failure leaves the window reachable (S-NEW-05)
            let targets = MenuTargets::new(Arc::clone(&windows), Arc::clone(&displays));
            let (menu, rows) = install_main_window(&mut shell, &app_log, &capabilities, &targets);
            // The capture threads queue window changes and messages for this UI thread
            bridge.attach(&ctx);
            bridge.set_visible(!options.silent);
            // The native path is warmed once at start, off the UI thread, only with the permission granted
            std::thread::spawn(move || warmup.warm_started());
            let picks = TrayPicks::default();
            prepare_tray(&tray, &ctx, &show, &shell.quit_intent(), menu, &picks);
            // A missing icon leaves the window as the only way in
            let host = match TrayHost::new(&tray, tray_icon_rgba(), 32, 32) {
                Ok(host) => Some(host),
                Err(error) => {
                    app_log.info(&format!("tray unavailable: {error}"));
                    None
                }
            };
            // A second launch shows this window
            let wake = show.clone();
            let wake_ctx = ctx.clone();
            let _ = single.set_receiver(Box::new(move |_args| {
                wake.request();
                wake_ctx.request_repaint();
            }));
            // Step 12: the control channel, only in an e2e build and only when both variables are set
            #[cfg(feature = "e2e")]
            let hook = e2e::start(
                &ctx,
                shell.quit_intent(),
                &app_log,
                e2e::TrayProbe {
                    menu: e2e::tray_rows_json(&rows.items),
                    picks: picks.clone(),
                },
                &|key| std::env::var(key).ok(),
            );
            #[cfg_attr(not(feature = "e2e"), allow(unused_mut))]
            let mut app = DesktopApp::new(shell, show, tray, host, app_log, options.silent);
            app.set_tray_menu(rows, picks);
            app.set_capture(bridge, capabilities, targets);
            // The hook answers control calls on the UI thread
            #[cfg(feature = "e2e")]
            // Only an e2e build with both variables has a hook
            if let Some(hook) = hook {
                app.add_frame_hook(hook);
            }
            Ok(Box::new(app))
        }),
    );
    // Release the single-instance guard whatever way the loop ended
    let _ = platform.single_instance.release();
    // The loop ended normally or with a window-system error
    match result {
        Ok(()) => EXIT_OK,
        Err(error) => {
            log.info(&format!("window failed: {error}"));
            EXIT_FAILED
        }
    }
}
