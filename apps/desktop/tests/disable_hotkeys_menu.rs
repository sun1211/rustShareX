//! The tray item "Disable hotkeys" turns the global hotkeys off and back on (BUG-04), driven from the real menu row
//! through the real catalog to the OS registration fake.
//!
//! Spec (source of truth), original `ShareX.Presentation/MainWindow/MainMenuBuilder.cs` `BuildTrayMenu`:
//! `Item(ApplicationState.Settings.DisableHotkeys ? Strings.MainMenuBuilder_EnableHotkeys :
//! Strings.MainMenuBuilder_DisableHotkeys, ..., () => TaskHelpers.ToggleHotkeys())`; the labels are
//! "Disable hotkeys" / "Enable hotkeys" (`Strings.resx`). `TaskHelpers.ToggleHotkeys(bool)` sets
//! `ApplicationState.Settings.DisableHotkeys`, calls `HotkeyManager.ToggleHotkeys` and refreshes the menus.
//! `$TS apps/desktop/e2e/settings-hotkeys.test.ts` "the tray's Disable hotkeys shows the banner; the banner's Enable
//! button switches them back on": clicking the tray item leaves zero accelerators registered, enabling registers the
//! five macOS defaults again.
//!
//! Why here: the main-window crate cannot see the hotkeys feature (no dependency, and this task adds none), while the
//! desktop crate composes both, so only a test here can follow the click all the way to the registration. It is not
//! an E2E test: no process, window or OS is involved, only the composed kernel on the platform fakes.
//!
//! Covers: [F-HK-05][FS-03-07][S-SHELL-04]

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use eframe::egui;
use serde_json::Value;
use sharex_desktop::app::{destination_catalog, tray_menu_for};
use sharex_desktop::capture_bridge::MenuTargets;
use sharex_desktop::compose::compose;
use sharex_desktop::config::parse;
use sharex_desktop::logging::Logger;
use sharex_desktop::startup;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::hotkey_status::HotkeyStatus;
use sx_feature_main_window::MAIN_WINDOW_EN;
use sx_feature_main_window::ui::menu_intents_with;
use sx_feature_tray::menu::TrayRows;
use sx_kernel::scheduler::SystemClock;
use sx_kernel::testing::fake_platform;
use sx_menu_model::{Capabilities, CatalogEntry};
use sx_platform::fake::FakeGlobalHotkeys;
use sx_platform::tray::TrayMenuItem;
use sx_shell::Shell;
use sx_shell::toasts::ToastKind;

/// The wording of the original (`Strings.resx`): what the item reads while the hotkeys are on.
const DISABLE_LABEL: &str = "Disable hotkeys";
/// The wording of the original (`Strings.resx`): what the item reads while the hotkeys are off.
const ENABLE_LABEL: &str = "Enable hotkeys";
/// The five default workflows of the macOS list (`$TS` `MAC_DEFAULTS`), each with its own accelerator.
const DEFAULT_HOTKEYS: usize = 5;

/// The composed app on the platform fakes: the real shell, the real catalog, the fake OS hotkey registration.
struct App {
    shell: Shell,
    ctx: egui::Context,
    os: FakeGlobalHotkeys,
    capabilities: Capabilities,
    targets: MenuTargets,
    catalog: Vec<CatalogEntry>,
    personal: PathBuf,
}

impl Drop for App {
    fn drop(&mut self) {
        // The scratch folder of this test only
        let _ = std::fs::remove_dir_all(&self.personal);
    }
}

/// Runs the kernel until no job runs and nothing waits in the inbox (the effect worker answers first), as the
/// shell's frames would; gives up after ten seconds.
fn settle(shell: &mut Shell) {
    let deadline = Instant::now() + Duration::from_secs(10);
    // Each pass handles what has arrived; handled commands may start more work
    loop {
        // Effects run on one worker; once it answers, its completions are in the inbox
        if let Some(runtime) = shell.dispatcher().runtime() {
            runtime.effects.flush();
        }
        // Something ran: go round again, it may have started more work
        if !shell.dispatcher().pump(256).is_empty() {
            continue;
        }
        let running = shell
            .dispatcher()
            .runtime()
            .map_or(0, |runtime| runtime.jobs.running_count());
        // Nothing arrived and nothing runs: settled
        if running == 0 {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{running} job(s) still running after 10 s"
        );
        std::thread::yield_now();
    }
}

/// Boots the app as `main` does (compose, shell, start-up commands), on fakes, and lets the registration settle.
fn boot(name: &str) -> App {
    // A scratch personal folder for the files the composition may create
    let personal = std::env::temp_dir().join(format!("sharex-menu-hotkeys-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&personal);
    std::fs::create_dir_all(&personal).expect("create the scratch folder");
    // The OS registration is the one boundary faked; the test keeps a handle on it
    let os = FakeGlobalHotkeys::new();
    let mut platform = fake_platform();
    platform.hotkeys = Arc::new(os.clone());
    let composed = compose(platform, &personal, &|_| None).expect("compose");
    let targets = MenuTargets::new(
        Arc::clone(&composed.platform.windows),
        Arc::clone(&composed.platform.displays),
    );
    let (capabilities, rows) = (composed.capabilities.clone(), composed.capability_rows.clone());
    let ctx = egui::Context::default();
    let mut shell = Shell::new(&ctx, composed.dispatcher, Arc::new(SystemClock::new())).expect("shell");
    // The menu labels come from the main window's catalog, as `install_main_window` adds it
    shell
        .i18n_mut()
        .add_resource("en", "main-window", MAIN_WINDOW_EN)
        .expect("the main window catalog parses");
    // The start-up commands load the settings, which hand the default workflows to the hotkeys feature
    let results = startup::run(shell.dispatcher(), &parse(&[]).options, &rows, &Logger::new(None));
    assert!(results.iter().all(|r| r.ok), "start-up steps failed: {results:?}");
    settle(&mut shell);
    App {
        shell,
        ctx,
        os,
        capabilities,
        targets,
        catalog: destination_catalog(),
        personal,
    }
}

/// The menu members of the application document as the settings feature last published them (what the tray reads).
fn menu_settings(app: &mut App) -> Value {
    app.shell
        .dispatcher()
        .view()
        .get::<AppConfigView>()
        .map(|c| c.menu_settings.clone())
        .unwrap_or(Value::Null)
}

/// The tray menu as the app builds it now, and the settings it was built from.
fn tray(app: &mut App) -> (TrayRows, Value) {
    let settings = menu_settings(app);
    let (_, rows) = tray_menu_for(
        &app.shell,
        &app.capabilities,
        &app.targets,
        false,
        &settings,
        &app.catalog,
        &[],
    );
    (rows, settings)
}

/// The rows of `items` (and of their submenus) whose text is one of the two wordings of the toggle item.
fn toggle_labels(items: &[TrayMenuItem]) -> Vec<String> {
    let mut found = Vec::new();
    // Visit each row, then its submenu
    for item in items {
        // Only the two wordings of the original belong to the item under test
        if item.label == DISABLE_LABEL || item.label == ENABLE_LABEL {
            found.push(item.label.clone());
        }
        found.extend(toggle_labels(&item.children));
    }
    found
}

/// The id of the row that reads `label`.
fn row_id(items: &[TrayMenuItem], label: &str) -> Option<String> {
    // Visit each row, then its submenu
    for item in items {
        // The row that reads exactly this text is the one to click
        if item.label == label {
            return Some(item.id.clone());
        }
        // A match deeper in the menu counts too
        if let Some(id) = row_id(&item.children, label) {
            return Some(id);
        }
    }
    None
}

/// Clicks the tray row `id` as `run_tray_picks` does: its action becomes intents, the shell runs them in its next
/// frame, and the kernel settles.
fn click(app: &mut App, id: &str) {
    let (rows, settings) = tray(app);
    let action = rows
        .action_of(id)
        .cloned()
        .unwrap_or_else(|| panic!("the tray has no clickable row {id:?}"));
    // Each intent of the action waits for the next logic phase
    for intent in menu_intents_with(&action, &settings, &app.catalog) {
        app.shell.push_intent(intent);
    }
    app.shell.logic(&app.ctx);
    settle(&mut app.shell);
}

/// The accelerators the OS holds, sorted.
fn registered(app: &App) -> Vec<String> {
    let mut accelerators = app.os.accelerators();
    accelerators.sort();
    accelerators
}

/// Whether the hotkeys feature says the hotkeys are on (the flag the hotkey window's banner reads).
fn hotkeys_enabled(app: &mut App) -> bool {
    app.shell
        .dispatcher()
        .view()
        .get::<HotkeyStatus>()
        .expect("the hotkeys feature publishes its status")
        .enabled
}

/// Whether the shell shows an error toast (a command that failed or does not exist ends as one).
fn error_toasts(app: &App) -> Vec<String> {
    app.shell
        .toasts()
        .items()
        .iter()
        .filter(|toast| toast.kind == ToastKind::Error)
        .map(|toast| toast.message.key.clone())
        .collect()
}

/// Clicks the toggle item, whichever of the two wordings it reads now.
fn click_toggle(app: &mut App) {
    let (rows, _) = tray(app);
    // The item reads "Disable hotkeys" while the hotkeys are on and "Enable hotkeys" while they are off
    let id = row_id(&rows.items, DISABLE_LABEL)
        .or_else(|| row_id(&rows.items, ENABLE_LABEL))
        .expect("the tray lists the hotkeys toggle");
    click(app, &id);
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] before any click the hotkeys are on and the item offers to disable them
#[test]
fn at_start_the_five_defaults_are_registered_and_the_item_reads_disable_hotkeys() {
    let mut app = boot("start");
    let (rows, _) = tray(&mut app);
    // 1. The OS holds the five default workflows and the feature says so
    assert_eq!(registered(&app).len(), DEFAULT_HOTKEYS, "{:?}", registered(&app));
    assert!(hotkeys_enabled(&mut app));
    // 2. Exactly one toggle item, reading "Disable hotkeys"
    assert_eq!(toggle_labels(&rows.items), [DISABLE_LABEL]);
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] the click runs a command the app knows ("error.unknown" is the toast a
/// missing command ends as)
#[test]
fn clicking_disable_hotkeys_raises_no_error() {
    let mut app = boot("no-error");
    click_toggle(&mut app);
    assert_eq!(error_toasts(&app), Vec::<String>::new());
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] clicking "Disable hotkeys" leaves nothing registered at the OS (the default
/// list has no DisableHotkeys workflow that would stay)
#[test]
fn clicking_disable_hotkeys_unregisters_every_hotkey() {
    let mut app = boot("unregister");
    click_toggle(&mut app);
    assert_eq!(registered(&app), Vec::<String>::new());
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] clicking "Disable hotkeys" sets the flag the hotkey window's banner reads
#[test]
fn clicking_disable_hotkeys_flags_the_hotkeys_disabled() {
    let mut app = boot("flag");
    click_toggle(&mut app);
    assert!(!hotkeys_enabled(&mut app));
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] after the click the item reads "Enable hotkeys" and nothing reads "Disable
/// hotkeys"
#[test]
fn after_the_click_the_item_reads_enable_hotkeys() {
    let mut app = boot("label-off");
    click_toggle(&mut app);
    // The menu the app builds next (it rebuilds when the settings view changes) has the one item, reworded
    let (after, _) = tray(&mut app);
    assert_eq!(toggle_labels(&after.items), [ENABLE_LABEL]);
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] the first click turns the hotkeys off, clicking the item again registers
/// the very same five hotkeys again and the feature says enabled
#[test]
fn a_second_click_registers_the_same_defaults_again() {
    let mut app = boot("again");
    let before = registered(&app);
    // 1. Off: without this the test would also pass while the click does nothing at all
    click_toggle(&mut app);
    assert_eq!(registered(&app), Vec::<String>::new());
    assert!(!hotkeys_enabled(&mut app));
    // 2. On again: the five defaults, the very same accelerators as before the first click
    click_toggle(&mut app);
    assert_eq!(registered(&app).len(), DEFAULT_HOTKEYS, "{:?}", registered(&app));
    assert_eq!(registered(&app), before);
    assert!(hotkeys_enabled(&mut app));
}

/// Covers: [F-HK-05][FS-03-07][S-SHELL-04] the item reads "Enable hotkeys" after the first click and "Disable hotkeys"
/// again after the second
#[test]
fn the_item_reads_enable_then_disable_hotkeys_over_two_clicks() {
    let mut app = boot("label-twice");
    // 1. After the first click: "Enable hotkeys" (without this the test would pass while the label never moves)
    click_toggle(&mut app);
    let (off, _) = tray(&mut app);
    assert_eq!(toggle_labels(&off.items), [ENABLE_LABEL]);
    // 2. After the second click: "Disable hotkeys" again
    click_toggle(&mut app);
    let (on, _) = tray(&mut app);
    assert_eq!(toggle_labels(&on.items), [DISABLE_LABEL]);
}
