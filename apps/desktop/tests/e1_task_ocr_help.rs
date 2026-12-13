//! Task settings, OCR page: "OCR help…" opens the OCR documentation page in the browser (plan E1, gap G10).
//!
//! Spec: original `TaskSettingsPageBuilder` `Button(Strings.TaskSettingsWindow_OCRHelp, () =>
//! URLHelpers.OpenURL(Links.DocsOCR))` with `Links.DocsOCR = Docs + "/ocr"` and `Docs = Website + "/docs"`
//! (`ShareX.HelpersLib/Links.cs:37-40`, `Website` = `https://getsharex.com`); `$TS apps/desktop/src/main/index.ts` `openOcrHelp:
//! () => void openExternalSafe("https://getsharex.com/docs/ocr")`.
//!
//! This follows the original, not `$TS`: `$TS` ships the task settings "OCR help…" button disabled, `action("ocrHelp", …,
//! { pending: "P7-09" })` (`$TS packages/core/src/features/settings-ui/task-pages.ts:297`, disabled by `model.ts:143`). The
//! plan owner chose the original's one-link behaviour as a labelled addition over `$TS`.
//!
//! The window is the real `TaskSettingsWindow` over the real app catalog (`compose`) on native files in a temporary personal
//! folder; every intent it pushes runs on the real dispatcher the way the shell runs it. Only the OS side, the launcher, is
//! the recording fake, so the test does not care which command the window chose.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use sharex_desktop::compose::{Composed, compose};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_feature_workflows::WORKFLOWS_EN;
use sx_feature_workflows::ui::TaskSettingsWindow;
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{ReadView, Request};
use sx_platform::bundle::Platform;
use sx_platform::fake::{LaunchCall, MemorySecureStore, RecordingLauncher};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::paths::NativePaths;
use sx_settings_model::Support;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A fresh empty personal folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sharex-e1-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch");
    dir
}

/// The window, what it reads and the requests it pushed.
struct Win {
    window: TaskSettingsWindow,
    view: ReadView,
    intents: Intents,
    pushed: Vec<Intent>,
    i18n: I18n,
    theme: Theme,
}

/// Runs what the window pushed on the real dispatcher, as the shell does, and lets the effects finish.
fn run_intents(composed: &mut Composed, pushed: Vec<Intent>) {
    // A command runs as is; a window request is the shell's, not the dispatcher's
    for intent in pushed {
        // Only commands reach the dispatcher
        if let Intent::Run(request) = intent {
            composed
                .dispatcher
                .dispatch(request)
                .expect("an intent's command");
        }
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    // Pump until nothing is waiting and nothing runs
    loop {
        composed.dispatcher.runtime().expect("runtime").effects.flush();
        // A batch ran: its effects may need another pass
        if !composed.dispatcher.pump(256).is_empty() {
            continue;
        }
        let running = composed
            .dispatcher
            .runtime()
            .expect("runtime")
            .jobs
            .running_count();
        // Nothing arrived and nothing runs: settled
        if running == 0 {
            return;
        }
        assert!(Instant::now() < deadline, "{running} job(s) still running");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Covers: [S-SET-02][F-UI-19] OCR page, "OCR help…".
/// Spec: pressing it opens `https://getsharex.com/docs/ocr` once, and nothing else is opened.
#[test]
fn ocr_help_opens_the_ocr_documentation() {
    let personal = scratch("ocr-help");
    let launcher = RecordingLauncher::new();
    let mut platform = Platform::unsupported(Arc::new(NativeFileSystem), Arc::new(NativePaths::detect()));
    // The settings save splits secrets off first, so a secret store must exist; the launcher is the fake
    platform.secure_store = Arc::new(MemorySecureStore::new());
    platform.launcher = Arc::new(launcher.clone());
    let mut composed = compose(platform, &personal, &|_| None).expect("compose");
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    let mut i18n = I18n::new();
    // The kernel and the workflows catalogs
    for (feature, ftl) in [("kernel", KERNEL_EN), ("workflows", WORKFLOWS_EN)] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let win = Win {
        window: TaskSettingsWindow::new("macos", Box::new(|_| Support::Yes), Box::new(|_| Vec::new())),
        view: composed.dispatcher.view(),
        intents: Intents::default(),
        pushed: Vec::new(),
        i18n,
        theme: Theme::new(Mode::Dark, Accent::default_accent()),
    };
    // Draw the window as the shell does, keeping the intents it pushes
    let mut h = Harness::builder()
        // Tall: a button far down a long page is clipped by the scroll area, and a click outside the clip is not delivered
        .with_size(egui::vec2(1100.0, 3000.0))
        .build_ui_state(
            |ui, win: &mut Win| {
                sx_ui_kit::icons::install(ui.ctx());
                sx_ui_kit::fonts::install(ui.ctx());
                let mut cx = WindowCx {
                    theme: &win.theme,
                    view: &win.view,
                    i18n: &win.i18n,
                    intents: &mut win.intents,
                };
                win.window.show(ui, &mut cx);
                win.pushed.extend(win.intents.drain());
            },
            win,
        );
    h.run();
    // Go to the OCR page and press the button
    for id in ["t-capture-ocr", make_id(&["control", "t-ocrHelp"]).as_str()] {
        h.get_by(|n| n.author_id() == Some(id)).click();
        h.run_steps(3);
    }
    let pushed = std::mem::take(&mut h.state_mut().pushed);
    run_intents(&mut composed, pushed);
    assert_eq!(
        launcher.calls(),
        [LaunchCall::Url("https://getsharex.com/docs/ocr".to_owned())]
    );
    let _ = std::fs::remove_dir_all(&personal);
}
