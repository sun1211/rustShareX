//! The eframe app: the shell plus the tray host and the main-window rules of S-SHELL-01/04.
//!
//! Original: `MainWindow` + `TrayIconService`. Ported from: `$TS apps/desktop/src/main/{index,tray}.ts`.

use crate::capture_bridge::{CaptureBridge, MenuTargets, toast_message};
use crate::launch_router::{LaunchRouter, Taken};
use crate::logging::Logger;
use crate::shell_jobs::{AppJob, ExitStep};
use egui::{self, Context, ViewportCommand};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use sx_contracts::capabilities::PlatformFeature;
use sx_contracts::origin::Origin;
use sx_feature_capture::ui::overlay::OverlayWindows;
use sx_feature_editor::EDITOR_EN;
use sx_feature_history::HISTORY_EN;
use sx_feature_logs::LOGS_EN;
use sx_feature_logs::ui::window::DebugLogWindow;
use sx_feature_main_window::MAIN_WINDOW_EN;
use sx_feature_main_window::theme::{accent_rgb_of, is_dark_theme};
use sx_feature_main_window::ui::popup::label_text;
use sx_feature_main_window::ui::window::platform;
use sx_feature_main_window::ui::{Files, HostParts, MainWindow, menu_intents_with};
use sx_feature_notifications::NOTIFICATIONS_EN;
use sx_feature_notifications::ui::ToastWindow;
use sx_feature_permissions::PERMISSIONS_EN;
use sx_feature_permissions::ui::panel::ChecklistPanel;
use sx_feature_permissions::ui::window::OnboardingWindow;
use sx_feature_settings::SETTINGS_EN;
use sx_feature_settings::ui::SettingsWindow;
use sx_feature_settings::ui::model::Support;
use sx_feature_tasks::TASKS_EN;
use sx_feature_tasks::ui::PipelineWindow;
use sx_feature_tray::TRAY_EN;
use sx_feature_tray::menu::{TrayRows, to_tray_rows};
use sx_feature_tray::native_menus::{NativeMenus, native_menus};
use sx_feature_update::UPDATE_EN;
use sx_feature_update::ui::window::UpdateWindow;
use sx_feature_workflows::WORKFLOWS_EN;
use sx_feature_workflows::ui::{HotkeySettingsWindow, TaskSettingsWindow};
use sx_kernel::{Dispatcher, Request};
use sx_menu_model::{
    Capabilities, CatalogEntry, CloseSettings, DestinationKind, MenuAction, MenuContext, TrayIconOptions,
    TraySettings, apply_settings, average_progress, build_tray_menu, render_tray_icon,
};
use sx_platform::app_menus::AppMenus;
use sx_platform::launcher::Launcher;
use sx_platform::native::desktop::app_menus::{AppMenusHost, NativeAppMenus};
use sx_platform::native::desktop::tray::{NativeTray, TrayHost};
use sx_platform::native::memory::map::NativeFileMapper;
use sx_platform::tray::{Tray, TrayEvent, TrayMenuItem};
use sx_shell::prompts::{
    MessageBoxButtons, MessageBoxIcon, MessageBoxRequest, MessageBoxResult, PromptAnswer, PromptId,
    PromptKind,
};
use sx_shell::{QuitIntent, Shell, ViewportKind};
use sx_shell_core::UiRequest;
use sx_shell_core::app_core::{AppCore, ClickStep, CloseStep, HintStep, SilentStep, TrayClick};
use sx_ui_kit::waker::UiWaker;

/// Tray menu id: show the main window.
pub const MENU_SHOW: &str = "show";
/// Tray menu id: quit.
pub const MENU_QUIT: &str = "quit";

/// What other threads ask of the UI thread besides quitting, and what the app tells them back: whether the main window is on
/// screen. It lives in the app core (plan v7 card K7-07); the desktop keeps the name.
pub use sx_shell_core::app_core::ShowIntent;

/// Whether a second launch shows and focuses the main window.
// Ported: $TS packages/core/src/services/app-service.ts `planSecondLaunch` (`activateWindow`; `refreshTray` is `ShowIntent::request_tray_refresh`)
pub fn should_activate_for_second_launch(has_arguments: bool, main_window_visible: bool) -> bool {
    // Without arguments always activate; with arguments only an already visible window is brought forward
    !has_arguments || main_window_visible
}

/// The tray menu of this step: Show and Quit (the full menu comes with S-SHELL-04).
pub fn tray_menu() -> Vec<TrayMenuItem> {
    // Two flat rows, both enabled
    vec![
        TrayMenuItem {
            id: MENU_SHOW.to_owned(),
            label: "Show ShareX".to_owned(),
            enabled: true,
            children: Vec::new(),
        },
        TrayMenuItem {
            id: MENU_QUIT.to_owned(),
            label: "Quit".to_owned(),
            enabled: true,
            children: Vec::new(),
        },
    ]
}

/// Menu rows the user chose in the tray, waiting for the UI thread (the tray callback runs elsewhere).
#[derive(Clone, Default)]
pub struct TrayPicks(Arc<Mutex<Vec<String>>>);

impl TrayPicks {
    /// Queues a chosen row id.
    pub fn push(&self, id: String) {
        // A poisoned queue only means another thread panicked; the ids inside are still plain text
        if let Ok(mut ids) = self.0.lock() {
            ids.push(id);
        }
    }

    /// Takes every chosen id, oldest first.
    pub fn take(&self) -> Vec<String> {
        self.0
            .lock()
            .map(|mut ids| std::mem::take(&mut *ids))
            .unwrap_or_default()
    }
}

/// Command lines waiting for the UI thread: this launch's own and each later launch's, which the single-instance
/// receiver (another thread) forwards.
#[derive(Clone, Default)]
pub struct LaunchQueue(Arc<Mutex<LaunchRouter>>);

impl LaunchQueue {
    /// Queues one command line (without the program name).
    pub fn push(&self, args: Vec<String>) {
        // A poisoned queue only means another thread panicked; the lines inside are still plain text
        if let Ok(mut router) = self.0.lock() {
            router.receive(args, Instant::now());
        }
    }

    /// The app finished starting: the lines that waited may run.
    fn mark_ready(&self) {
        // A poisoned queue keeps what it had
        if let Ok(mut router) = self.0.lock() {
            router.mark_ready();
        }
    }

    /// Takes the command lines that may run now, oldest first, with the number dropped for waiting too long.
    fn take(&self) -> Taken {
        self.0
            .lock()
            .map(|mut router| router.take(Instant::now()))
            .unwrap_or_default()
    }
}

/// The id the tray sink queues for a left click (the double-click timer and the action come from the settings).
pub const PICK_CLICK: &str = "@click";
/// The id the tray sink queues for a double click.
pub const PICK_DOUBLE_CLICK: &str = "@double-click";
/// The id the tray sink queues for a middle click.
pub const PICK_MIDDLE_CLICK: &str = "@middle-click";

/// What the tray shows now: the icon switches and the menu rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TraySnapshot {
    /// The icon is on screen (`ShowTray`).
    pub shown: bool,
    /// The hover text.
    pub tooltip: String,
    /// The white icon variant (`UseWhiteShareXIcon`).
    pub white: bool,
    /// The progress ring, 0..=100, while uploads run.
    pub progress: Option<u32>,
    /// The menu rows as the OS shows them.
    pub menu: Vec<TrayMenuItem>,
    /// How many times a second launch without arguments put the icon back.
    pub refreshes: u32,
}

/// A shared copy of [`TraySnapshot`] the app keeps current; the e2e build reads it (`tray.menu`, `tray.state`).
#[derive(Clone, Default)]
pub struct TrayObserver(Arc<Mutex<TraySnapshot>>);

impl TrayObserver {
    /// The tray as last applied.
    pub fn snapshot(&self) -> TraySnapshot {
        self.0.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Replaces the snapshot.
    fn set(&self, snapshot: TraySnapshot) {
        // A poisoned copy only means a reader panicked; the new snapshot replaces it
        if let Ok(mut current) = self.0.lock() {
            *current = snapshot;
        }
    }
}

/// The destinations the Destinations lists offer: every live or unprobed uploader of the registry, by kind.
pub fn destination_catalog() -> Vec<CatalogEntry> {
    use sx_uploaders::registry::{UploaderStatus, uploaders_of_kind};
    use sx_uploaders::types::UploaderKind;
    let mut catalog = Vec::new();
    // One list per kind, in the order of the menu
    for (kind, menu_kind) in [
        (UploaderKind::Image, DestinationKind::Image),
        (UploaderKind::Text, DestinationKind::Text),
        (UploaderKind::File, DestinationKind::File),
        (UploaderKind::Shortener, DestinationKind::Shortener),
        (UploaderKind::Sharing, DestinationKind::Sharing),
    ] {
        // A dead service stays out of the menu: it is kept only for imported settings
        for meta in uploaders_of_kind(kind).filter(|m| m.status != UploaderStatus::Dead) {
            catalog.push(CatalogEntry {
                kind: menu_kind,
                name: meta.name.to_owned(),
                label: meta.label.to_owned(),
            });
        }
    }
    catalog
}

/// The menu members of the application document, as the settings feature last published them.
fn menu_settings_of(view: &sx_kernel::ReadView) -> serde_json::Value {
    view.get::<sx_contracts::shared::app_config_view::AppConfigView>()
        .map(|c| c.menu_settings.clone())
        .unwrap_or(serde_json::Value::Null)
}

/// What the tray's Recent items shows, in the order the menu lists it (`RecentTasksTrayMenuMostRecentFirst`).
fn recent_labels_of(view: &sx_kernel::ReadView) -> Vec<String> {
    view.get::<sx_feature_recent::RecentState>()
        .map(|state| {
            state
                .tray_items()
                .iter()
                .map(sx_feature_recent::RecentTask::label)
                .collect()
        })
        .unwrap_or_default()
}

/// What the settings window needs from the host beyond the capabilities.
pub struct SettingsExtras {
    /// The OS integrations the Integration page lists.
    pub integrations: Arc<dyn sx_feature_settings::ui::editors::IntegrationList>,
    /// Opens the store pages of the browser rows of the Integration page.
    pub launcher: Arc<dyn sx_platform::launcher::Launcher>,
    /// The personal folder in use.
    pub personal_folder: String,
    /// The facts the About, start screen and debug log windows show.
    pub host: Arc<dyn sx_shell::host::AppHost>,
    /// The device and OCR language lists of the task settings window.
    pub task_lists: crate::task_lists::TaskLists,
}

/// Registers the main-window content and the catalogs of the window and the tray, and builds the full tray menu. The
/// Browse… buttons of the settings windows have no file dialog here; [`install_main_window_with`] gives them one.
pub fn install_main_window(
    shell: &mut Shell,
    log: &Logger,
    capabilities: &Capabilities,
    targets: &MenuTargets,
    settings: SettingsExtras,
    files: Files,
) -> (Vec<TrayMenuItem>, TrayRows) {
    install_main_window_with(shell, log, capabilities, targets, settings, files, None)
}

/// [`install_main_window`] with the native pickers the Browse… buttons of the settings and task windows use.
pub fn install_main_window_with(
    shell: &mut Shell,
    log: &Logger,
    capabilities: &Capabilities,
    targets: &MenuTargets,
    settings: SettingsExtras,
    files: Files,
    dialogs: Option<Arc<dyn sx_platform::dialogs::Dialogs>>,
) -> (Vec<TrayMenuItem>, TrayRows) {
    // The native menus and the tray are built at start from these two catalogs (a silent start asks for 119 keys of the first and
    // 17 of the second), so they are parsed at once; a rejected catalog leaves the keys showing as themselves; say so
    for (feature, ftl) in [("main-window", MAIN_WINDOW_EN), ("tray", TRAY_EN)] {
        // One catalog per feature
        if let Err(error) = shell.i18n_mut().add_resource("en", feature, ftl) {
            log.info(&format!("i18n {feature}: {error}"));
        }
    }
    // Every other catalog is kept as text until a key it defines is asked for (row K7-03): a tray start parses none of them
    for (feature, ftl) in [
        ("tasks", TASKS_EN),
        ("notifications", NOTIFICATIONS_EN),
        ("settings", SETTINGS_EN),
        ("workflows", WORKFLOWS_EN),
        ("permissions", PERMISSIONS_EN),
        ("logs", LOGS_EN),
        ("recovery", sx_feature_recovery::RECOVERY_EN),
        ("editor", EDITOR_EN),
        ("history", HISTORY_EN),
        ("remote_storage", sx_feature_remote_storage::REMOTE_STORAGE_EN),
        ("upload", sx_feature_upload::UPLOAD_EN),
        ("update", UPDATE_EN),
    ] {
        // One catalog per feature
        shell.i18n_mut().add_lazy_resource("en", feature, ftl);
    }
    // The e2e counters of the contents the shell builds and drops (row U7-01)
    #[cfg(feature = "e2e")]
    shell.windows_mut().observe_contents(|_kind, built| {
        // One counter per direction
        crate::counters::bump(if built {
            "window_contents_built"
        } else {
            "window_contents_dropped"
        });
    });
    // The window content draws the Main viewport; it is built when the window first needs it and dropped at its release
    let main_capabilities = capabilities.clone();
    // A duplicate registration is a wiring bug; say so
    if let Err(error) = shell.windows_mut().register_lazy(ViewportKind::Main, move || {
        Box::new(MainWindow::with_parts(HostParts {
            capabilities: main_capabilities.clone(),
            hotkeys: Some(Box::new(hotkey_tips_source)),
            catalog: destination_catalog(),
            files: Some(files.clone()),
        }))
    }) {
        log.info(&format!("main window content: {error}"));
    }
    install_state_windows(shell, log, targets);
    install_hotkey_window(shell, log, capabilities);
    install_task_window(
        shell,
        log,
        capabilities,
        (dialogs.as_ref(), settings.task_lists.source()),
    );
    install_app_windows(shell, log, &settings.host);
    install_settings_window(shell, log, capabilities, (settings, dialogs.as_ref()));
    let current = menu_settings_of(&shell.dispatcher().view());
    let recent = recent_labels_of(&shell.dispatcher().view());
    tray_menu_for(
        shell,
        capabilities,
        targets,
        false,
        &current,
        &destination_catalog(),
        &recent,
    )
}

/// The name the main window's tips use for a registration status.
fn status_name(status: sx_feature_hotkeys::Status) -> &'static str {
    use sx_feature_hotkeys::Status;
    // Registered and unconfigured have their own icons; every failure shares one
    match status {
        Status::Registered => "registered",
        Status::NotConfigured => "not-configured",
        Status::InUse | Status::Invalid | Status::Unsupported | Status::Refused => "failed",
    }
}

/// The workflows and the registration status of each, for the main window's hotkey tips.
fn hotkey_tips_source(view: &sx_kernel::ReadView) -> (Vec<serde_json::Value>, Vec<String>) {
    use sx_feature_hotkeys::HotkeysState;
    // Only the three fields the tips read, in the camelCase shape the main window expects
    let text = |workflow: &sx_sharex_json::Value, part: &str, key: &str| {
        workflow
            .as_object()
            .and_then(|o| o.get(part))
            .and_then(|v| v.as_object())
            .and_then(|o| o.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let workflows = view
        .get::<sx_feature_workflows::WorkflowsState>()
        .map(|state| {
            state
                .workflows
                .iter()
                .map(|w| {
                    serde_json::json!({
                        "hotkeyInfo": {"hotkey": text(w, "HotkeyInfo", "Hotkey")},
                        "taskSettings": {
                            "job": text(w, "TaskSettings", "Job"),
                            "description": text(w, "TaskSettings", "Description"),
                        },
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    // One status name per workflow: registered, unconfigured, or anything else is a failure
    let statuses = view
        .get::<HotkeysState>()
        .map(|state| {
            state
                .statuses
                .iter()
                .map(|status| status_name(*status).to_owned())
                .collect()
        })
        .unwrap_or_default();
    (workflows, statuses)
}

/// The average progress of the running tasks as a whole percent, when the tray draws it (`TrayIconProgressEnabled`).
fn tray_progress(view: &sx_kernel::ReadView, settings: &serde_json::Value) -> Option<u32> {
    // The ring is a setting, on by default
    let enabled = settings
        .get("TrayIconProgressEnabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    // The ring is switched off: no progress is drawn
    if !enabled {
        return None;
    }
    // A task contributes its percent while it runs, and nothing while it waits or has ended
    let list = view.get::<sx_contracts::shared::task_list::TaskList>()?;
    let progress: Vec<Option<f64>> = list
        .rows
        .iter()
        .map(|row| {
            (row.phase == sx_contracts::shared::task_list::TaskPhase::Running).then(|| f64::from(row.percent))
        })
        .collect();
    average_progress(&progress)
}

/// The calendar year now (UTC), for the About copyright line.
fn current_year() -> i32 {
    // Seconds since 1970 over the mean Gregorian year
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    1970 + (seconds / 31_556_952) as i32
}

/// Registers the onboarding, About, start screen, debug log and update-question windows.
fn install_app_windows(shell: &mut Shell, log: &Logger, host: &Arc<dyn sx_shell::host::AppHost>) {
    use sx_shell::app_windows::{about::AboutWindow, start_screen::StartScreenWindow};
    // One content per window kind; a duplicate is a wiring bug
    let contents: [(ViewportKind, Box<dyn sx_shell::windows::WindowContent>); 5] = [
        (ViewportKind::Onboarding, Box::new(OnboardingWindow::default())),
        (
            ViewportKind::About,
            Box::new(AboutWindow::new(Arc::clone(host), current_year())),
        ),
        (
            ViewportKind::StartScreen,
            Box::new(StartScreenWindow::new(Arc::clone(host))),
        ),
        (
            ViewportKind::DebugLog,
            Box::new(DebugLogWindow::new(Arc::clone(host))),
        ),
        // The question the update manager asks when the feed finds a newer release
        (ViewportKind::UpdateMessage, Box::new(UpdateWindow::new())),
    ];
    // Register each window
    for (kind, content) in contents {
        // A rejected registration is logged
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("{} content: {error}", kind.id()));
        }
    }
}

/// Registers the hotkey settings window; a job whose platform feature is missing here cannot be chosen.
fn install_hotkey_window(shell: &mut Shell, log: &Logger, capabilities: &Capabilities) {
    let capabilities = capabilities.clone();
    // A job name maps to its kind; an unknown name stays selectable (the model validates it)
    let job_enabled = move |name: &str| {
        // Only a known job can lack a platform feature
        match serde_json::from_value::<sx_contracts::jobs::JobKind>(serde_json::Value::from(name)) {
            Ok(job) => sx_menu_model::missing_feature(job, &capabilities).is_none(),
            Err(_) => true,
        }
    };
    // The label text follows the OS family
    let platform = match std::env::consts::OS {
        "windows" => sx_hotkeys_model::HotkeyPlatform::Windows,
        "macos" => sx_hotkeys_model::HotkeyPlatform::Macos,
        _ => sx_hotkeys_model::HotkeyPlatform::Linux,
    };
    // A duplicate registration is a wiring bug; say so
    if let Err(error) = shell.windows_mut().register(
        ViewportKind::HotkeySettings,
        Box::new(HotkeySettingsWindow::new(platform, Box::new(job_enabled))),
    ) {
        log.info(&format!("hotkey settings content: {error}"));
    }
}

/// The support of a feature on this machine: a control's feature name is a platform feature id; a name nobody knows is
/// treated as unsupported.
fn support_of(capabilities: &Capabilities) -> impl Fn(&str) -> Support + 'static {
    let capabilities = capabilities.clone();
    move |name: &str| {
        // Only a known and supported feature is shown as available
        match serde_json::from_value::<PlatformFeature>(serde_json::Value::from(name)) {
            Ok(feature) if capabilities.is_supported(feature) => Support::Yes,
            _ => Support::No,
        }
    }
}

/// The cards of the Task settings page `page` as a form another window draws (the mouse highlighter window holds the
/// page `t-tools-mouse-highlighter`, as `$TS` `TaskPageControls` does).
pub fn task_page_form(
    capabilities: &Capabilities,
    lists: sx_feature_workflows::ui::ListSource,
    page: &'static str,
) -> sx_feature_tools_screen::ui::window::FormFn {
    let mut window = TaskSettingsWindow::new(std::env::consts::OS, Box::new(support_of(capabilities)), lists);
    // Each frame draws the page's cards and applies the edits as the Task settings window does
    Box::new(move |ui, cx| window.show_page(ui, cx, page))
}

/// Registers the task settings window; its controls follow what this machine supports, and its device and OCR language
/// combos list what `lists` reports.
fn install_task_window(
    shell: &mut Shell,
    log: &Logger,
    capabilities: &Capabilities,
    (dialogs, lists): (
        Option<&Arc<dyn sx_platform::dialogs::Dialogs>>,
        sx_feature_workflows::ui::ListSource,
    ),
) {
    let window = TaskSettingsWindow::new(std::env::consts::OS, Box::new(support_of(capabilities)), lists);
    // The Browse… buttons of the sound rows pick files through the native dialog, when the host has one
    let window = match dialogs {
        Some(dialogs) => window.with_dialogs(Arc::clone(dialogs)),
        None => window,
    };
    // A duplicate registration is a wiring bug; say so
    if let Err(error) = shell
        .windows_mut()
        .register(ViewportKind::TaskSettings, Box::new(window))
    {
        log.info(&format!("task settings content: {error}"));
    }
}

/// Registers the application settings window; its controls follow what this machine supports.
fn install_settings_window(
    shell: &mut Shell,
    log: &Logger,
    capabilities: &Capabilities,
    (settings, dialogs): (SettingsExtras, Option<&Arc<dyn sx_platform::dialogs::Dialogs>>),
) {
    let capabilities = capabilities.clone();
    // A control's feature name is a platform feature id; a name nobody knows is treated as unsupported
    let support = move |name: &str| {
        // Only a known and supported feature is shown as available
        match serde_json::from_value::<PlatformFeature>(serde_json::Value::from(name)) {
            Ok(feature) if capabilities.is_supported(feature) => Support::Yes,
            _ => Support::No,
        }
    };
    let window = SettingsWindow::new(std::env::consts::OS, Box::new(support))
        .with_integrations(settings.integrations)
        .with_personal_folder(&settings.personal_folder)
        .with_checklist(Box::new(ChecklistPanel::default()));
    // The Browse… button of the custom screenshots folder picks through the native dialog, when the host has one
    let window = match dialogs {
        Some(dialogs) => window.with_host(Arc::new(crate::settings_host::NativeSettingsHost::new(
            Arc::clone(dialogs),
            Arc::clone(&settings.launcher),
        ))),
        None => window,
    };
    // A duplicate registration is a wiring bug; say so
    if let Err(error) = shell
        .windows_mut()
        .register(ViewportKind::Settings, Box::new(window))
    {
        log.info(&format!("settings content: {error}"));
    }
}

/// Registers the backup dialog, the import wizard and the import report of the settings.
pub fn install_settings_dialogs(
    shell: &mut Shell,
    log: &Logger,
    host: Arc<dyn sx_feature_settings::ui::windows::SettingsHost>,
) {
    use sx_feature_settings::ui::windows::{BackupWindow, ImportReportWindow, ImportWizardWindow};
    // One content per dialog kind; a duplicate is a wiring bug
    let contents: [(ViewportKind, Box<dyn sx_shell::windows::WindowContent>); 3] = [
        (
            ViewportKind::BackupDialog,
            Box::new(BackupWindow::new(Arc::clone(&host))),
        ),
        (
            ViewportKind::ImportWizard,
            Box::new(ImportWizardWindow::new(host)),
        ),
        (ViewportKind::ImportReport, Box::new(ImportReportWindow)),
    ];
    // Register one dialog window per settings dialog kind
    for (kind, content) in contents {
        // A rejected registration is logged
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("settings dialog: {error}"));
        }
    }
}

/// The pipeline dialogs and the toast: windows the store opens and closes (a task waiting for an answer, a toast).
fn install_state_windows(shell: &mut Shell, log: &Logger, targets: &MenuTargets) {
    // The six dialogs a queue question opens
    for kind in [
        ViewportKind::QuickTaskMenu,
        ViewportKind::AfterCapture,
        ViewportKind::BeforeUpload,
        ViewportKind::ImageEffectsChoice,
        ViewportKind::FileExists,
        ViewportKind::UploadConfirm,
    ] {
        // A duplicate registration is a wiring bug; say so
        if let Err(error) = shell
            .windows_mut()
            .register(kind, Box::new(PipelineWindow::new(kind)))
        {
            log.info(&format!("{} content: {error}", kind.id()));
        }
    }
    // The after-upload window opens for a finished upload that asks for it
    if let Err(error) = shell.windows_mut().register(
        ViewportKind::AfterUpload,
        Box::new(sx_feature_tasks::ui::after_upload::AfterUploadWindow::default()),
    ) {
        log.info(&format!("after-upload content: {error}"));
    }
    // The manual upload prompts, the response window and the drop window of the upload jobs
    {
        use sx_feature_tasks::ui::upload_shell as u;
        let windows: [(ViewportKind, Box<dyn sx_shell::windows::WindowContent>); 5] = [
            (
                ViewportKind::ClipboardUpload,
                Box::<u::ClipboardUploadWindow>::default(),
            ),
            (ViewportKind::UrlUpload, Box::<u::UrlUploadWindow>::default()),
            (ViewportKind::TextUpload, Box::<u::TextUploadWindow>::default()),
            (ViewportKind::Response, Box::<u::ResponseWindow>::default()),
            (
                ViewportKind::Drop,
                // The drop window is placed in the primary display's work area by the `Drop*` settings
                Box::new(u::DropWindow::with_work_area(targets.work_area_source())),
            ),
        ];
        // One registration per window kind
        for (kind, content) in windows {
            // A duplicate registration is a wiring bug; say so
            if let Err(error) = shell.windows_mut().register(kind, content) {
                log.info(&format!("{} content: {error}", kind.id()));
            }
        }
    }
    // The history windows list what the history feature stores
    {
        use crate::window_state::RememberedWindow;
        use sx_feature_history::ui::{HistoryWindow, ImageHistoryWindow};
        // Each window opens at the size and place `RememberWindowState` saved and stores them again
        let windows: [(ViewportKind, Box<dyn sx_shell::windows::WindowContent>); 2] = [
            (
                ViewportKind::History,
                Box::new(RememberedWindow::new(
                    Box::<HistoryWindow>::default(),
                    "HistorySettings",
                    targets.display_check(),
                )),
            ),
            (
                ViewportKind::ImageHistory,
                Box::new(RememberedWindow::new(
                    Box::<ImageHistoryWindow>::default(),
                    "ImageHistorySettings",
                    targets.display_check(),
                )),
            ),
        ];
        // The history windows keep the request they followed in their own content, so they are built at start and not lazily:
        // a content built anew would follow an old request again (row U7-01)
        // One registration per history window
        for (kind, content) in windows {
            // A duplicate registration is a wiring bug; say so
            if let Err(error) = shell.windows_mut().register(kind, content) {
                log.info(&format!("{} content: {error}", kind.id()));
            }
        }
    }
    // The remote storage browser lists and changes files on the accounts
    if let Err(error) = shell.windows_mut().register(
        ViewportKind::RemoteStorage,
        Box::<sx_feature_remote_storage::ui::RemoteStorageWindow>::default(),
    ) {
        log.info(&format!("remote storage content: {error}"));
    }
    // The destination settings window: every built-in uploader's account and options
    if let Err(error) = shell.windows_mut().register(
        ViewportKind::DestinationSettings,
        Box::<sx_feature_upload::ui::DestinationSettingsWindow>::default(),
    ) {
        log.info(&format!("destination settings content: {error}"));
    }
    // The custom uploader settings window: the library, its editor and the tests (S-CU-01)
    if let Err(error) = shell.windows_mut().register(
        ViewportKind::CustomUploaderSettings,
        Box::<sx_feature_upload::ui::CustomUploaderSettingsWindow>::default(),
    ) {
        log.info(&format!("custom uploader settings content: {error}"));
    }
    // The authorization window opens while a browser sign-in waits (S-DEST-02)
    if let Err(error) = shell.windows_mut().register(
        ViewportKind::OauthListener,
        Box::<sx_feature_upload::ui::OAuthListenerWindow>::default(),
    ) {
        log.info(&format!("authorization window content: {error}"));
    }
    // The toast shows the notification the feature keeps as current
    if let Err(error) = shell
        .windows_mut()
        .register(ViewportKind::Toast, Box::new(ToastWindow::default()))
    {
        log.info(&format!("toast content: {error}"));
    }
}

/// The tray menu from the shell's translations and the current windows and monitors.
pub fn tray_menu_for(
    shell: &Shell,
    capabilities: &Capabilities,
    targets: &MenuTargets,
    fresh: bool,
    settings: &serde_json::Value,
    catalog: &[CatalogEntry],
    recent: &[String],
) -> (Vec<TrayMenuItem>, TrayRows) {
    // The menu bar and the Dock menu are for the callers that install them
    let (items, rows, _) = menus_for(shell, capabilities, targets, fresh, settings, catalog, recent);
    (items, rows)
}

/// The tray menu as [`tray_menu_for`] builds it, and with it the macOS menu bar and the Dock menu made from the same tree
/// (R-19), so the three always show the same Capture, Tools and Recent items.
pub fn menus_for(
    shell: &Shell,
    capabilities: &Capabilities,
    targets: &MenuTargets,
    fresh: bool,
    settings: &serde_json::Value,
    catalog: &[CatalogEntry],
    recent: &[String],
) -> (Vec<TrayMenuItem>, TrayRows, NativeMenus) {
    // The Capture ▸ Window and Monitor submenus list what is on screen now
    let (windows, monitors) = targets.get(fresh);
    let mut context = MenuContext::new(platform(), capabilities.clone());
    context.capture_windows = windows;
    context.monitors = monitors;
    // The upload policy, the checked flags, the destinations and the capture options follow the settings
    apply_settings(&mut context, settings, catalog);
    // Recent items lists the finished tasks the recent feature keeps
    context.recent = recent.to_vec();
    // The tray menu is the menu model's tray tree with the shell's translations
    let tree = build_tray_menu(&context);
    let i18n = shell.i18n();
    let rows = to_tray_rows(&tree, &|label, args| label_text(i18n, label, false, args));
    let native = native_menus(&tree, &|label, args| label_text(i18n, label, false, args));
    (rows.items.clone(), rows, native)
}

/// Routes tray events: a click or "Show" shows the window, "Quit" quits.
pub fn route_tray_event(event: &TrayEvent, show: &ShowIntent, quit: &QuitIntent) {
    // One arm per event kind
    match event {
        TrayEvent::Click | TrayEvent::DoubleClick | TrayEvent::MiddleClick => show.request(),
        TrayEvent::MenuItem(id) => route_menu(id, show, quit),
    }
}

/// Routes one menu row.
fn route_menu(id: &str, show: &ShowIntent, quit: &QuitIntent) {
    // Unknown ids are ignored
    match id {
        MENU_SHOW => show.request(),
        MENU_QUIT => quit.request(),
        _ => {}
    }
}

/// The tray icon the OS gets when the tray is made: the ShareX logo at 32×32 (straight RGBA). The settings redraw it with
/// their variant (white, progress ring) on the first frame.
pub fn tray_icon_rgba() -> Vec<u8> {
    // The plain variant: coloured logo, no ring, not a template
    render_tray_icon(&TrayIconOptions {
        size: 32,
        progress: None,
        white: false,
        template: false,
    })
    .data
    .to_vec()
}

/// The side of the Dock (application) icon in pixels; macOS scales it to the Dock's size.
const DOCK_ICON_SIZE: u32 = 512;
/// The free margin of the Dock icon on every side: 81 of 512 px, about a sixth. The logo is 350 px across, 15% smaller than the
/// 412 px it filled with the first margin (50 px), which looked too big next to the other icons of the Dock.
const DOCK_ICON_MARGIN: u32 = 81;

/// The application icon (the Dock on macOS, the taskbar and title bar elsewhere): the logo of `docs/design/icon/icon.svg`
/// inside a free margin. Replaces the egui logo that eframe shows when a window sets no icon.
pub fn dock_icon() -> egui::IconData {
    let logo = sx_menu_model::render_logo(DOCK_ICON_SIZE, DOCK_ICON_MARGIN);
    egui::IconData {
        rgba: logo.data.to_vec(),
        width: logo.width,
        height: logo.height,
    }
}

/// A function run every frame with the dispatcher.
pub type FrameHook = Box<dyn FnMut(&mut Dispatcher)>;

/// Receives the text a window copied.
type CopySink = Box<dyn Fn(&str)>;

/// A question about a `.sxcu` file opened from the OS, shown as a message box and waiting for its answer.
struct OpenedQuestion {
    // The message box that shows the question
    prompt: PromptId,
    // The file the question is about
    file: String,
}

/// What `eframe` runs.
pub struct DesktopApp {
    shell: Shell,
    // The window and tray policy with no UI toolkit (plan v7 card K7-07): this struct executes what it asks for
    core: AppCore,
    tray: NativeTray,
    // Kept alive: dropping it removes the icon
    host: Option<TrayHost>,
    log: Arc<Logger>,
    // The next pass that draws the main window is its first frame since it was shown (the perf mark)
    first_frame_pending: bool,
    // Run on the UI thread after the shell's pump, every frame (the control channel answers its calls here)
    frame_hooks: Vec<FrameHook>,
    // The tray menu actions and the rows the user chose
    tray_rows: TrayRows,
    picks: TrayPicks,
    // The macOS menu bar and Dock menu (R-19): the state, the real menus once the app asks for them (main thread only), what
    // each of their own rows does, and whether they were built at least once
    app_menus: NativeAppMenus,
    app_menus_host: Option<AppMenusHost>,
    app_menu_actions: std::collections::HashMap<String, MenuAction>,
    app_menus_ready: bool,
    // Opens the links of the Help menu
    launcher: Option<Arc<dyn Launcher>>,
    // The error window the panic hook raises (D9)
    error_reporter: Option<crate::error_reporter::ErrorReporter>,
    // Capture's window and message requests, and the lists the tray menu is rebuilt from
    capture: Option<(CaptureBridge, Capabilities, MenuTargets)>,
    // Where text the windows copied goes besides the OS clipboard, and the last text already sent there
    copy_sink: Option<CopySink>,
    forwarded: Option<String>,
    // The region overlay windows, drawn while the core has asked for them (`ShowOverlay`) and once more after `HideOverlay`
    overlay: Option<OverlayWindows>,
    overlay_shown: bool,
    overlay_closing: bool,
    // The uploaders of the Destinations lists, and the menu settings the tray menu was last built from
    catalog: Vec<CatalogEntry>,
    menu_settings: serde_json::Value,
    // The Recent items labels the tray menu was built with
    tray_recent: Vec<String>,
    // What the tray last showed, and what an observer (the e2e build) reads
    tray_shown: Option<TraySnapshot>,
    // How many second launches without arguments put the icon back (the snapshot carries it)
    tray_refreshes: u32,
    // The newest message that was looked at for the desktop toast
    last_message: Option<u64>,
    observer: TrayObserver,
    // The command lines (this launch's and forwarded ones) that the next frame runs
    launches: LaunchQueue,
    // The questions about opened `.sxcu` files that wait for an answer
    opened: Vec<OpenedQuestion>,
    /// The questions of the Studio.
    studio_questions: crate::studio_questions::StudioQuestions,
    // The "tasks are still running" question of Exit while it is on screen
    exit_question: Option<PromptId>,
    // The `-ImageEffect` imports and their two questions; absent until the app wires it
    effect_imports: Option<crate::effect_import::EffectImports>,
    // The questions uploaders ask (email, YouTube, server trust, a custom uploader's select); absent until the app wires it
    upload_dialogs: Option<crate::upload_host::DialogPump>,
    // The prompts a test asked for through the control channel (the e2e build only)
    #[cfg(feature = "e2e")]
    e2e_prompts: Option<crate::e2e::PromptPump>,
    // The shell jobs the kernel queued for this thread, and the recorder an exit has to ask about
    shell_jobs: Option<crate::shell_jobs::ShellJobs>,
    recorder: Option<Arc<sx_feature_recording::hub::RecorderHub>>,
    // `-AutoClose`: the app quits when the task queue drains (flow 01 section 6)
    auto_close: bool,
    // Decides when the main window has settled somewhere new, so its rectangle is stored once per move (R-07)
    bounds_watcher: crate::main_bounds::BoundsWatcher,
}

impl DesktopApp {
    /// The app over a started shell. `host` is the live tray icon, or `None` when the OS gave none.
    pub fn new(
        shell: Shell,
        show: ShowIntent,
        tray: NativeTray,
        host: Option<TrayHost>,
        log: Arc<Logger>,
        silent: bool,
        launches: LaunchQueue,
    ) -> Self {
        let has_host = host.is_some();
        Self {
            shell,
            // Without a tray the window is the only way in, so a silent start keeps it: it is on screen unless it hides itself
            core: AppCore::new(
                show,
                Arc::new(sx_kernel::scheduler::SystemClock::new()),
                silent && has_host,
            ),
            tray,
            host,
            log,
            // A silent start hides its window after the first pass, which is not a frame the user sees
            first_frame_pending: !(silent && has_host),
            frame_hooks: Vec::new(),
            #[cfg(feature = "e2e")]
            e2e_prompts: None,
            tray_rows: TrayRows::default(),
            picks: TrayPicks::default(),
            app_menus: NativeAppMenus::new(),
            app_menus_host: None,
            app_menu_actions: std::collections::HashMap::new(),
            app_menus_ready: false,
            launcher: None,
            error_reporter: None,
            capture: None,
            copy_sink: None,
            forwarded: None,
            overlay: None,
            overlay_shown: false,
            overlay_closing: false,
            catalog: destination_catalog(),
            menu_settings: serde_json::Value::Null,
            tray_recent: Vec::new(),
            tray_shown: None,
            tray_refreshes: 0,
            last_message: None,
            observer: TrayObserver::default(),
            launches,
            opened: Vec::new(),
            studio_questions: crate::studio_questions::StudioQuestions::default(),
            exit_question: None,
            effect_imports: None,
            upload_dialogs: None,
            shell_jobs: None,
            recorder: None,
            auto_close: false,
            bounds_watcher: crate::main_bounds::BoundsWatcher::default(),
        }
    }

    /// Connects the jobs that open the main window, pop the tray menu up or exit, and the recorder an exit asks about.
    pub fn set_shell_jobs(
        &mut self,
        jobs: crate::shell_jobs::ShellJobs,
        recorder: Arc<sx_feature_recording::hub::RecorderHub>,
    ) {
        self.shell_jobs = Some(jobs);
        self.recorder = Some(recorder);
    }

    /// R-07: stores the main window's position and size once it has been moved or resized and has settled, as far as
    /// `RememberMainFormPosition` and `RememberMainFormSize` ask for. Nothing is stored while the window is minimised,
    /// maximised, full screen or hidden in the tray, and a drag stores once at its end, not once per frame. `current` is the
    /// rectangle the UI read this frame (see [`main_window_bounds`]); the answer is how soon a frame is wanted, so the quiet
    /// period can end without input. It needs no window, so a test can drive it on a headless app.
    pub fn remember_main_bounds(
        &mut self,
        current: Option<sx_menu_model::Bounds>,
    ) -> Option<std::time::Duration> {
        // The two switches live in the application settings; before the first load there is nothing to follow
        let saved = {
            let view = self.shell.dispatcher().view();
            view.get::<sx_feature_settings::SettingsDocs>()
                .map(|docs| crate::main_bounds::saved_bounds(&docs.application))
        };
        // The settings are not loaded yet: there is nothing to follow
        let saved = saved?;
        // With both switches off the watcher stays asleep and nothing is ever written
        if !saved.remember_position && !saved.remember_size {
            // Nothing to store
            return None;
        }
        // One arm per answer of the watcher
        match self.bounds_watcher.observe(std::time::Instant::now(), current) {
            crate::main_bounds::Watch::Idle => None,
            // A frame is wanted when the quiet period would be over
            crate::main_bounds::Watch::Wait(delay) => Some(delay),
            crate::main_bounds::Watch::Store(bounds) => {
                let remembered =
                    sx_menu_model::bounds_to_remember(&bounds, saved.remember_position, saved.remember_size);
                // Each part is its own edit; the settings feature debounces the save
                for (path, value) in crate::main_bounds::bounds_writes(&remembered) {
                    let request = Request::new("settings.set", Origin::Ui).params(
                        serde_json::json!({ "section": "application", "path": path, "value": value }),
                    );
                    // A refused edit leaves the document as it was; the window simply stays where it is
                    let _ = self.shell.dispatcher().dispatch(request);
                }
                None
            }
        }
    }

    /// Shows `message` in an error box captioned "ShareX - Error": a start-up problem the user has to see (a personal folder
    /// that could not be created, R-06). The box is the shell's own prompt, so it is drawn by the first frame.
    pub fn show_error_box(&mut self, message: String) {
        // The answer of an `Ok` box carries nothing, so the prompt id is not kept
        self.shell.prompt(PromptKind::Message(MessageBoxRequest {
            caption: Some("ShareX - Error".to_owned()),
            message,
            buttons: MessageBoxButtons::Ok,
            icon: MessageBoxIcon::Error,
            default_button: 0,
        }));
    }

    /// `-AutoClose`: the app quits the first time the task queue drains (`StartupOptions::auto_close`).
    pub fn set_auto_close(&mut self, on: bool) {
        self.auto_close = on;
    }

    /// The tray's Exit and the `ExitShareX` job: quits, or asks first while a recording runs (flow 01 section 6), a Studio project has
    /// changes that are in no file (plan v8 U-39) or a task still runs or waits (architect section 9.12).
    fn request_exit(&mut self) {
        // The answer comes back through `take_quit`
        if crate::studio_questions::hold_quit(&mut self.shell) {
            return;
        }
        // Any task that has not ended counts: queued, running, stopping or waiting for the user
        let tasks_open = self
            .shell
            .dispatcher()
            .view()
            .get::<sx_feature_tasks::TasksState>()
            .is_some_and(|tasks| !tasks.queue.is_idle());
        let quit = self.shell.quit_intent();
        let step = crate::shell_jobs::request_exit(self.recorder.as_deref(), tasks_open, &quit);
        // One question at a time: a second Exit while it is on screen adds none
        if step == ExitStep::AskAboutTasks && self.exit_question.is_none() {
            self.exit_question = Some(self.shell.prompt(PromptKind::Message(MessageBoxRequest {
                caption: None,
                // The shell's translated text for "tasks are still running or changes are unsaved"
                message: self.shell.i18n().tr("dialog.needsForce.message"),
                buttons: MessageBoxButtons::YesNo,
                icon: MessageBoxIcon::Question,
                // No, so that Enter keeps the app and its tasks
                default_button: 1,
            })));
        }
    }

    /// Quits when the question about open tasks was answered Yes; any other answer keeps the app running.
    fn answer_exit_question(&mut self) {
        // No question is on screen
        let Some(id) = self.exit_question else {
            return;
        };
        // The user still thinks
        let Some(answer) = self.shell.take_answer(id) else {
            return;
        };
        self.exit_question = None;
        // Only Yes ends the app; the tasks are stopped by the shutdown as before
        if answer == PromptAnswer::Message(MessageBoxResult::Yes) {
            self.shell.quit_intent().request();
        }
    }

    /// Runs the shell jobs the kernel queued since the last frame: show the window, pop the tray menu up, exit. The frame
    /// calls it; it needs no window, so a test can drive it on a headless app.
    pub fn run_shell_jobs(&mut self) {
        let jobs = self
            .shell_jobs
            .as_ref()
            .map(crate::shell_jobs::ShellJobs::take)
            .unwrap_or_default();
        // Each queued job is one arm of the match below
        for job in jobs {
            // One arm per job the queue can hold
            match job {
                AppJob::OpenMainWindow => self.core.show_intent().request(),
                AppJob::Exit => self.request_exit(),
                // The icon's host pops the menu up below, on this thread
                AppJob::ToggleTrayMenu => {
                    // A tray the OS refused has no menu to show
                    if let Err(error) = sx_platform::tray::Tray::show_menu(&self.tray) {
                        self.log.info(&format!("tray menu: {error}"));
                    }
                }
            }
        }
        // The request waits in the tray model until this thread, which owns the OS icon, shows the menu
        if let Some(host) = &self.host {
            host.show_requested_menu();
        }
        self.answer_exit_question();
        self.run_auto_close();
    }

    /// `-AutoClose` (R-05): once the tasks feature has announced a drained queue the app leaves, straight away and without the
    /// recording question (`$TS` `lifecycle.exit()`, not `requestExit()`). The announcement is a latch the frame reads, so a
    /// task that started and ended between two frames still counts; a run that never had a task never sees one and keeps going.
    fn run_auto_close(&mut self) {
        // The latch is read only when the flag is on, so a run without the flag never clears or acts on it
        if !self.auto_close {
            return;
        }
        // No queue connection means no announcement to wait for
        let drained = self
            .shell_jobs
            .as_ref()
            .is_some_and(crate::shell_jobs::ShellJobs::take_queue_idle);
        // The queue drained since the last frame: the run ends
        if drained {
            self.log.info("auto close: the task queue is idle, quitting");
            self.shell.quit_intent().request();
        }
    }

    /// Gives the app the importer of `-ImageEffect` packages.
    pub fn set_effect_imports(&mut self, imports: crate::effect_import::EffectImports) {
        self.effect_imports = Some(imports);
    }

    /// Connects the questions the uploaders ask: each is shown in the dialog window and its answer goes back to the upload.
    pub fn set_upload_dialogs(&mut self, pump: crate::upload_host::DialogPump) {
        self.upload_dialogs = Some(pump);
    }

    /// Connects the error window the panic hook raises (D9).
    pub fn set_error_reporter(&mut self, reporter: crate::error_reporter::ErrorReporter) {
        self.error_reporter = Some(reporter);
    }

    /// Connects the prompts a test asks through the control channel (`prompts.select`, `prompts.error`).
    #[cfg(feature = "e2e")]
    pub fn set_e2e_prompts(&mut self, pump: crate::e2e::PromptPump) {
        self.e2e_prompts = Some(pump);
    }

    /// The observer the app keeps current with the tray rows and the icon state (the e2e build reads it).
    pub fn set_observer(&mut self, observer: TrayObserver) {
        self.observer = observer;
    }

    /// Sends every text a window copies to `sink` as well (the e2e build records it on the platform clipboard).
    pub fn set_copy_sink(&mut self, sink: Box<dyn Fn(&str)>) {
        self.copy_sink = Some(sink);
    }

    /// Hands the text copied since the last frame to the sink.
    fn forward_copies(&mut self) {
        // Without a sink nothing is forwarded
        let Some(sink) = &self.copy_sink else {
            return;
        };
        let copied = self.shell.last_copied().map(str::to_owned);
        // Only a new text is sent
        if copied.is_some() && copied != self.forwarded {
            sink(copied.as_deref().unwrap_or_default());
            self.forwarded = copied;
        }
    }

    /// Runs the command lines queued since the last frame, oldest first: this launch's own, then each later launch's
    /// (a second instance forwards its arguments, `$TS` `second-instance`).
    fn run_launch(&mut self) {
        // A frame is running: the app has started, so lines that waited for it may run
        self.launches.mark_ready();
        let taken = self.launches.take();
        // A line that waited more than five seconds for the app is dropped and the log says so (`$TS` router: no content)
        for _ in 0..taken.dropped {
            self.log
                .info("Forwarded command dropped: the application was not ready in time");
        }
        let ran = !taken.run.is_empty();
        // Both sources go through the same function below
        for args in taken.run {
            self.run_command_line(args);
        }
        // This pass has already looked at which windows the features want; with the UI down no other pass follows by itself, so
        // the window a command asked for would stay closed
        if ran {
            self.shell.waker().wake();
        }
    }

    /// Runs one command line: each `-CustomUploader <file>` asks its question (S-COM-01).
    // Ported: $TS apps/desktop/src/main/intent-handlers.ts `import-custom-uploader` (`-ImageEffect` asks here; bare files, URLs and the native-messaging input run in the jobs feature)
    fn run_command_line(&mut self, args: Vec<String>) {
        // Relative paths of the command line resolve against the folder the app was started in (a forwarded line
        // carries no folder of its own, like `$TS`, which ignores the second instance's working directory)
        let cwd = std::env::current_dir()
            .map(|folder| folder.to_string_lossy().into_owned())
            .unwrap_or_default();
        let request = Request::new("jobs.launch", Origin::Launch)
            .params(serde_json::json!({ "args": args, "cwd": cwd }));
        // A command line the jobs feature refuses runs nothing
        let Ok(done) = self.shell.dispatcher().dispatch(request) else {
            self.log.info("launch: the command line was refused");
            return;
        };
        // Each opened `.sxcu` file asks whether to add it
        let files = done.output["custom_uploaders"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        // One question per file, in the order of the command line
        for file in files.iter().filter_map(serde_json::Value::as_str) {
            self.ask_opened(file);
        }
        // Each `-ImageEffect` file asks whether to add it
        if let Some(imports) = &mut self.effect_imports {
            // One question per file, in the order of the command line
            for file in done.output["image_effects"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
            {
                imports.ask(&mut self.shell, file);
            }
        }
    }

    /// Shows the question about one opened `.sxcu` file, or the reason the file is refused.
    fn ask_opened(&mut self, file: &str) {
        let request =
            Request::new("upload.custom.open", Origin::Launch).params(serde_json::json!({ "file": file }));
        // A feature that cannot be asked leaves the file alone
        let Ok(done) = self.shell.dispatcher().dispatch(request) else {
            self.log.info("launch: the custom uploader question failed");
            return;
        };
        let out = &done.output;
        let message = out["message"].as_str().unwrap_or_default().to_owned();
        // A file that asks waits for its answer; a refused one shows why as an error
        if out["status"] == "ask" {
            let buttons = get_message_buttons(out["buttons"].as_str().unwrap_or_default());
            let caption = out["caption"].as_str().map(str::to_owned);
            let prompt = self.shell.prompt(PromptKind::Message(MessageBoxRequest {
                caption,
                message,
                buttons,
                icon: MessageBoxIcon::Question,
                default_button: 0,
            }));
            self.opened.push(OpenedQuestion {
                prompt,
                file: file.to_owned(),
            });
        } else {
            self.shell.prompt(PromptKind::Message(MessageBoxRequest {
                caption: None,
                message,
                buttons: MessageBoxButtons::Ok,
                icon: MessageBoxIcon::Error,
                default_button: 0,
            }));
        }
    }

    /// Imports the opened files whose question was answered; the others keep waiting.
    fn answer_opened(&mut self) {
        // Questions are taken out so each one is put back or finished
        let waiting = std::mem::take(&mut self.opened);
        // Each question is answered, or goes back to wait
        for question in waiting {
            // No answer yet: the box is still on screen
            let Some(answer) = self.shell.take_answer(question.prompt) else {
                self.opened.push(question);
                continue;
            };
            // The button's name tells the upload feature what to do; closing the box has none
            let button = get_button_name(&answer);
            let request = Request::new("upload.custom.open", Origin::Ui)
                .params(serde_json::json!({ "file": question.file, "answer": button }));
            // The result is only logged by its status: the import itself shows in the library
            if self.shell.dispatcher().dispatch(request).is_err() {
                self.log.info("launch: the custom uploader import failed");
            }
        }
    }

    /// Connects the capture queue; the tray menu is rebuilt from `targets` after each capture and each show.
    pub fn set_capture(&mut self, bridge: CaptureBridge, capabilities: Capabilities, targets: MenuTargets) {
        self.capture = Some((bridge, capabilities, targets));
    }

    /// Applies the capture's window changes and messages; true when a capture ended or the window came back.
    fn run_capture_requests(&mut self, ctx: &Context) -> bool {
        // Without a capture connection there is nothing to apply
        let Some((bridge, _, _)) = &self.capture else {
            // Nothing happened
            return false;
        };
        let (messages, restored) = bridge.apply(ctx);
        // A capture that starts closes the toast on screen, so the toast is not in the picture
        let close_toast = bridge.take_close_toast();
        // The close goes through the command, so the notifications feature ends the toast and its timer
        if close_toast {
            self.shell.push_intent(run_intent(
                "notifications.close_active",
                &serde_json::json!({ "autoHide": true }),
            ));
        }
        let any = restored || close_toast || !messages.is_empty();
        // A message becomes a toast with the permission or window text
        for message in &messages {
            self.shell
                .notify(toast_message(message), sx_shell::toasts::ToastKind::Warning);
        }
        any
    }

    /// Shows the newest message of the shell as a desktop toast when the main window is not in front: the shell draws its messages
    /// inside that window, where nobody sees them while it is in the tray or behind another one.
    fn raise_unseen_message(&mut self, ctx: &Context) {
        // Nothing new since the last frame
        let Some(newest) = self
            .shell
            .toasts()
            .items()
            .last()
            .filter(|toast| self.last_message.is_none_or(|seen| toast.id.0 > seen))
        else {
            // Every message was handled before
            return;
        };
        let text = self.shell.i18n().message(&newest.message);
        self.last_message = Some(newest.id.0);
        let in_front =
            self.core.show_intent().is_visible() && ctx.input(|i| i.viewport().focused) == Some(true);
        // The user looks at the main window and reads it there
        if !in_front {
            self.shell.push_intent(run_intent(
                "notifications.show_tip",
                &serde_json::json!({ "text": text }),
            ));
        }
    }

    /// Gives the app the region overlay: its windows draw while the hub holds a request, and the hub repaints `ctx` when one arrives.
    pub fn set_overlay(&mut self, hub: Arc<sx_feature_capture::overlay::hub::OverlayHub>, waker: &UiWaker) {
        hub.set_wake(waker.as_fn());
        // The control protocol names the windows up front, so nothing is told here
        // The windows tell their names when they are built (`overlay_window_created`) and the first pass that draws them
        // ends (`overlay_first_frame`): two marks, so the gap between them is the cost of the first draw
        self.overlay = Some(OverlayWindows::new(
            hub,
            Box::new(|_| crate::perf::mark(crate::perf::OVERLAY_WINDOW_CREATED)),
            Box::new(|| crate::perf::mark(crate::perf::OVERLAY_FIRST_FRAME)),
        ));
    }

    /// Rebuilds the tray menu with fresh window and monitor lists.
    fn refresh_tray_menu(&mut self) {
        // Without a capture connection the menu stays as it is
        let Some((_, capabilities, targets)) = &self.capture else {
            // Nothing to rebuild from
            return;
        };
        let settings = menu_settings_of(&self.shell.dispatcher().view());
        let recent = recent_labels_of(&self.shell.dispatcher().view());
        let (menu, rows, native) = menus_for(
            &self.shell,
            capabilities,
            targets,
            true,
            &settings,
            &self.catalog,
            &recent,
        );
        // The menu bar and the Dock menu follow the same tree
        self.install_native_menus(native);
        // A menu the tray rejects keeps the old one
        if self.tray.set_menu(menu).is_ok() {
            self.tray_rows = rows;
            self.menu_settings = settings;
            self.tray_recent = recent;
            self.sync_tray();
        }
    }

    /// Rebuilds the tray menu from the cached window lists after a settings edit or a change of the recent tasks (the
    /// lists are not read again).
    fn rebuild_tray_menu(&mut self, settings: serde_json::Value, recent: Vec<String>) {
        // Without a capture connection the menu stays as it is
        let Some((_, capabilities, targets)) = &self.capture else {
            // Nothing to rebuild from
            return;
        };
        let (menu, rows, native) = menus_for(
            &self.shell,
            capabilities,
            targets,
            false,
            &settings,
            &self.catalog,
            &recent,
        );
        // The menu bar and the Dock menu follow the same tree
        self.install_native_menus(native);
        // A menu the tray rejects keeps the old one and the old settings
        if self.tray.set_menu(menu).is_ok() {
            self.tray_rows = rows;
            self.menu_settings = settings;
            self.tray_recent = recent;
            self.sync_tray();
        }
    }

    /// Hands the menu bar and the Dock menu to the platform and remembers what their own rows do (R-19).
    fn install_native_menus(&mut self, native: NativeMenus) {
        // A menu the platform refuses keeps the old one; the next rebuild tries again
        if let Err(error) = self.app_menus.set_application_menu(native.application) {
            self.log.info(&format!("menu bar: {error}"));
        }
        // The Dock menu is refused or shown on its own, whatever the menu bar did
        if let Err(error) = self.app_menus.set_dock_menu(native.dock) {
            self.log.info(&format!("dock menu: {error}"));
        }
        self.app_menu_actions = native.actions;
        self.app_menus_ready = true;
        // The real menus are built here, on the UI thread, when the app has them
        if let Some(host) = &self.app_menus_host {
            // A refused menu leaves the one on screen
            if let Err(error) = host.sync() {
                self.log.info(&format!("app menus: {error}"));
            }
        }
    }

    /// Lets the app show its menu bar and Dock menu on the OS (R-19). Call it on the main thread, once the window exists:
    /// without it the menus are kept as data only, which is what a headless test wants.
    pub fn enable_app_menus(&mut self) {
        self.app_menus_host = Some(AppMenusHost::new(&self.app_menus));
        // What was built before the call is shown at once
        if let Some(host) = &self.app_menus_host {
            // A refused menu leaves the OS's own
            if let Err(error) = host.sync() {
                self.log.info(&format!("app menus: {error}"));
            }
        }
    }

    /// The launcher that opens the links of the Help menu.
    pub fn set_launcher(&mut self, launcher: Arc<dyn Launcher>) {
        self.launcher = Some(launcher);
    }

    /// Opens the page of a menu link in the browser.
    fn open_link(&self, link: sx_menu_model::ExternalLink) {
        // Without a launcher there is no browser to ask
        let Some(launcher) = &self.launcher else {
            return;
        };
        // A launcher failure has nowhere to be shown but the log
        if let Err(error) = launcher.open_url(crate::app_host::external_url(link)) {
            self.log.info(&format!("open link: {error}"));
        }
    }

    /// Pushes the tray state (icon, tooltip, menu, visibility) to the OS icon, when there is one.
    fn sync_tray(&self) {
        // Only the real icon needs the push; the state model is already current
        if let Some(host) = &self.host {
            // A refused update leaves the icon as it was
            if let Err(error) = host.sync() {
                self.log.info(&format!("tray sync: {error}"));
            }
        }
    }

    /// Follows the settings: the theme, the tray menu, the icon switches and the progress ring.
    fn follow_settings(&mut self, system_dark: bool) {
        let view = self.shell.dispatcher().view();
        let settings = menu_settings_of(&view);
        // 1. The theme toggle writes ThemeOptions; every window restyles from the shell's mode
        let dark = is_dark_theme(Some(&settings), system_dark);
        self.shell.set_dark(dark);
        // The accent colour of the same options (the default accent when none is chosen)
        self.shell.set_accent(accent_rgb_of(Some(&settings)));
        // 2. A changed switch (upload policy, flags, destinations, cursor, hotkeys) or recent list rebuilds the tray menu
        let recent = recent_labels_of(&view);
        // Either one changed since the last rebuild
        // The menu bar and the Dock menu are built at least once, whatever the settings are
        if settings != self.menu_settings || recent != self.tray_recent || !self.app_menus_ready {
            self.rebuild_tray_menu(settings.clone(), recent);
        }
        // 3. The icon follows ShowTray, the white variant and the average progress of the running tasks
        let progress = tray_progress(&view, &settings);
        self.apply_tray_state(&settings, progress);
    }

    /// Applies the icon state when it changed, and tells the observer.
    fn apply_tray_state(&mut self, settings: &serde_json::Value, progress: Option<u32>) {
        let flag = |key: &str, default: bool| {
            settings
                .get(key)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(default)
        };
        let next = TraySnapshot {
            shown: flag("ShowTray", true),
            tooltip: "ShareX".to_owned(),
            white: flag("UseWhiteShareXIcon", false),
            progress,
            menu: self.tray.menu(),
            refreshes: self.tray_refreshes,
        };
        // Nothing changed: the idle app does no work
        if self.tray_shown.as_ref() == Some(&next) {
            return;
        }
        // The pixels are redrawn only when the variant or the ring changed (the menu and visibility need no new icon)
        let icon_changed = self
            .tray_shown
            .as_ref()
            .is_none_or(|old| old.white != next.white || old.progress != next.progress);
        // The OS icon: visibility and hover text always, the pixels when the variant or the ring changed
        let _ = self.tray.set_visible(next.shown);
        let _ = self.tray.set_tooltip(&next.tooltip);
        // A new variant or ring needs fresh pixels
        if icon_changed {
            let image = render_tray_icon(&TrayIconOptions {
                size: 32,
                progress: next.progress.map(f64::from),
                white: next.white,
                template: false,
            });
            self.tray.set_icon(image.data.to_vec(), image.width, image.height);
        }
        self.sync_tray();
        self.observer.set(next.clone());
        self.tray_shown = Some(next);
    }
}

impl DesktopApp {
    /// Sets the full tray menu's actions and the queue its chosen rows arrive in.
    pub fn set_tray_menu(&mut self, rows: TrayRows, picks: TrayPicks) {
        self.tray_rows = rows;
        self.picks = picks;
    }

    /// Runs the tray rows chosen since the last frame. Answers how soon the UI has to look again (a click waits for a possible
    /// second one); it needs no window, so a test can drive it on a headless app.
    pub fn run_tray_picks(&mut self) -> Option<std::time::Duration> {
        let mut wake: Option<std::time::Duration> = None;
        // Visit each chosen row
        for id in self.picks.take() {
            // A click on the icon runs the action its setting names
            if id.starts_with('@') {
                // The nearest of the waits the clicks of this frame asked for
                wake = wake.into_iter().chain(self.run_tray_click(&id)).min();
                continue;
            }
            // A row of the tray, or of the menu bar and the Dock menu (their own rows have ids of their own); rows without an
            // action (submenus) do nothing
            let Some(action) = self
                .tray_rows
                .action_of(&id)
                .or_else(|| self.app_menu_actions.get(&id))
                .cloned()
            else {
                continue;
            };
            // Show, Exit and the Help links are the app's own; the rest become intents
            if action == MenuAction::ShowMainWindow {
                self.core.show_intent().request();
            } else if action == MenuAction::Exit {
                self.request_exit();
            } else if let MenuAction::OpenLink { link } = &action {
                self.open_link(*link);
            } else {
                // The shell runs them with the frame's other intents; the checkbox and radio rows edit the settings
                for intent in menu_intents_with(&action, &self.menu_settings, &self.catalog) {
                    self.shell.push_intent(intent);
                }
            }
        }
        wake
    }

    /// The jobs bound to the tray clicks by the settings (`TrayLeftClickAction`, `TrayLeftDoubleClickAction`,
    /// `TrayMiddleClickAction`); a name nobody knows falls back to the original's default.
    fn tray_settings(&self) -> TraySettings {
        use sx_contracts::jobs::JobKind;
        let job = |key: &str, default: JobKind| {
            self.menu_settings
                .get(key)
                .and_then(|v| serde_json::from_value::<JobKind>(v.clone()).ok())
                .unwrap_or(default)
        };
        TraySettings {
            left_click: job("TrayLeftClickAction", JobKind::RectangleRegion),
            left_double_click: job("TrayLeftDoubleClickAction", JobKind::OpenMainWindow),
            middle_click: job("TrayMiddleClickAction", JobKind::ClipboardUploadWithContentViewer),
        }
    }

    /// Runs a tray click: left clicks wait out the double-click interval when a double-click action is set. Answers how long the
    /// UI waits before it looks again.
    fn run_tray_click(&mut self, id: &str) -> Option<std::time::Duration> {
        let settings = self.tray_settings();
        // One arm per click the sink queues; the core decides what each one means
        let click = match id {
            PICK_CLICK => TrayClick::Left,
            PICK_DOUBLE_CLICK => TrayClick::Double,
            PICK_MIDDLE_CLICK => TrayClick::Middle,
            // Any other id is no click: nothing to do
            _ => return None,
        };
        let step = self.core.click(click, &settings);
        self.carry_out(step)
    }

    /// Does what a click step leaves for the app: runs the job, or answers how long to wait.
    fn carry_out(&mut self, step: ClickStep) -> Option<std::time::Duration> {
        // One arm per step
        match step {
            ClickStep::Job(job) => {
                self.run_tray_job(job);
                None
            }
            ClickStep::Wait(wait) => Some(wait),
            ClickStep::Nothing => None,
        }
    }

    /// The close button of the main window: the core decides (hide to the tray, the first time with a hint and the flag that
    /// remembers it was given; with no tray icon, or while the app quits, the close goes on; flow 19 section 2), this executes.
    fn close_main_window(&mut self, ctx: &Context) {
        let settings = menu_settings_of(&self.shell.dispatcher().view());
        let close = CloseSettings {
            show_tray: self.tray.visible(),
            // An absent flag is the original's default: the hint has not been shown
            first_time_minimize_to_tray: settings
                .get("FirstTimeMinimizeToTray")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
            exiting: self.shell.quit_intent().is_requested(),
            tray_available: self.host.is_some(),
        };
        // One arm per answer; a hide is a `CloseWindow(Main)` request that `run_requests` executes
        match self.core.close_requested(&close) {
            CloseStep::Pass | CloseStep::Hidden => {}
            // A first close is still waiting for its hint to open: the window stays until then
            CloseStep::Cancel => ctx.send_viewport_cmd(ViewportCommand::CancelClose),
            CloseStep::Hint {
                clear_first_time_flag,
            } => self.give_tray_hint(ctx, clear_first_time_flag),
        }
    }

    /// The one-time hint, 8 s, with no buttons. Its window is made while the main window is still shown: eframe cannot make a
    /// new window once the main one is hidden, so the main window hides when the toast is on screen.
    fn give_tray_hint(&mut self, ctx: &Context, clear_first_time_flag: bool) {
        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        self.shell.push_intent(run_intent(
            "notifications.show_tip",
            &serde_json::json!({
                "text": "ShareX is minimized to the system tray.",
                "settings": {
                    "toastWindowDuration": 8.0,
                    "toastWindowFadeDuration": 1.0,
                    "toastWindowButtons": [],
                    "toastWindowAutoHide": true,
                },
            }),
        ));
        // The hint is given once: the flag stays cleared from now on
        if clear_first_time_flag {
            self.shell.push_intent(run_intent(
                "settings.set",
                &serde_json::json!({ "section": "application", "path": "FirstTimeMinimizeToTray", "value": false }),
            ));
        }
    }

    /// Hides the main window to the tray and tells the capture it is not on screen (the core already noted it off screen).
    fn hide_main_window(&mut self, ctx: &Context) {
        self.log.info("main window: hidden to tray");
        // The capture must know the window is not on screen
        if let Some((bridge, _, _)) = &self.capture {
            bridge.set_visible(false);
        }
        hide_window(ctx);
    }

    /// Shows and focuses the main window, and tells the capture and the tray menu it is on screen again.
    fn show_main_window(&mut self, ctx: &Context) {
        self.log.info("main window: show");
        show_window(ctx);
        // The pass that draws it next is the frame the user sees first
        self.first_frame_pending = true;
        // The user sees the window again: the capture queue and the menu lists follow
        // (a `show` of a hidden window is when the visible flag flips)
        if let Some((bridge, _, _)) = &self.capture {
            bridge.set_visible(true);
        }
        self.refresh_tray_menu();
    }

    /// Every request the core has for the UI now, in the order it decided them. A headless app (a test) reads them here; the
    /// frame executes them in [`Self::run_requests`].
    pub fn take_window_requests(&mut self) -> Vec<UiRequest> {
        let overlay_wanted = self.overlay.as_ref().is_some_and(OverlayWindows::is_wanted);
        self.core.take_requests(overlay_wanted)
    }

    /// Executes the requests of the core: the main window shown or hidden, the overlay windows wanted or not.
    fn run_requests(&mut self, ctx: &Context) {
        // Visit each request in the order the core decided it
        for request in self.take_window_requests() {
            // One arm per request, each one call
            match request {
                UiRequest::WantWindow(ViewportKind::Main) => self.show_main_window(ctx),
                UiRequest::CloseWindow(ViewportKind::Main) => self.hide_main_window(ctx),
                UiRequest::ShowOverlay => self.overlay_shown = true,
                // The windows are drawn once more, so the last ones close
                UiRequest::HideOverlay => {
                    self.overlay_shown = false;
                    self.overlay_closing = true;
                }
                // The other windows and the quit are the shell's own
                UiRequest::WantWindow(_) | UiRequest::CloseWindow(_) | UiRequest::Quit => {}
            }
        }
    }

    /// Hides the main window once the first-close hint has its window, or after two seconds when it never gets one.
    fn finish_hint_wait(&mut self, ctx: &Context, hint_window_open: bool) {
        // One arm per step; the hide itself is a request
        match self.core.hint_wait(hint_window_open) {
            HintStep::None | HintStep::Hide => {}
            // Look again soon; the toast window opens within a frame or two
            HintStep::Again(wait) => ctx.request_repaint_after(wait),
        }
    }

    /// Runs the single-click job once the double-click wait has passed without a second click.
    fn finish_click_wait(&mut self, ctx: &Context) {
        let step = self.core.click_wait();
        // Still inside the interval: look again when it ends
        if let Some(wait) = self.carry_out(step) {
            ctx.request_repaint_after(wait);
        }
    }

    /// Runs a job named by a tray click (never `None` and never the main window's own: the core took those).
    fn run_tray_job(&mut self, job: sx_contracts::jobs::JobKind) {
        // A click on the tray icon runs the job itself (Index folder asks for a folder), not the menu entry that opens a window
        self.shell.push_intent(run_intent(
            "jobs.run",
            &serde_json::json!({ "job": job, "mainWindow": false }),
        ));
    }

    /// Adds a function that runs every frame with the dispatcher.
    pub fn add_frame_hook(&mut self, hook: FrameHook) {
        self.frame_hooks.push(hook);
    }

    /// The shell.
    pub fn shell(&mut self) -> &mut Shell {
        &mut self.shell
    }

    /// Hides the window on the second frame; asks for that frame first. The core counts the frames and answers when.
    fn hide_silent_start(&mut self, ctx: &Context) {
        // One arm per step
        match self.core.silent_start(self.shell.frames()) {
            SilentStep::Done => {}
            // The first frame has not run yet: eframe shows the window after it, so hide on the next one
            SilentStep::Again => sx_ui_kit::repaint::for_change(ctx),
            SilentStep::Hide => self.hide_window_silently(ctx),
        }
    }

    /// The silent start's hide: log, hide, tell the control channel.
    fn hide_window_silently(&mut self, ctx: &Context) {
        self.log.info("main window: silent start, hidden");
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        // The control channel is told here as well, for the same reason as in `show_window`
        #[cfg(feature = "e2e")]
        crate::e2e::note_main_window_visible(false);
    }
}

/// The rectangle of the main window as the user placed it: outer position, inner size (as `$TS` `getBounds` and
/// `getContentSize`); `None` while the window is minimised, maximised or full screen, or before the OS told it.
fn main_window_bounds(ctx: &Context) -> Option<sx_menu_model::Bounds> {
    ctx.input(|input| {
        let info = input.viewport();
        // Such a rectangle is not where the user put the window
        let parked =
            info.minimized == Some(true) || info.maximized == Some(true) || info.fullscreen == Some(true);
        // A parked window has no rectangle worth remembering
        if parked {
            // No rectangle this frame
            return None;
        }
        let (outer, inner) = (info.outer_rect?, info.inner_rect?);
        Some(sx_menu_model::Bounds {
            x: f64::from(outer.min.x),
            y: f64::from(outer.min.y),
            width: f64::from(inner.width()),
            height: f64::from(inner.height()),
        })
    })
}

/// Shows and focuses the main window.
fn show_window(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    // Windows: a minimized window ignores the focus request until it is restored
    #[cfg(windows)]
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    // A hidden window runs only the app's logic, so the control channel is told here and not by a pass
    #[cfg(feature = "e2e")]
    crate::e2e::note_main_window_visible(true);
}

/// The button set of a question the upload feature names (`YesNo`, `YesNoCancel`); anything else is a plain OK box.
fn get_message_buttons(name: &str) -> MessageBoxButtons {
    // The names are the original `MessageBoxButtons` members
    match name {
        "YesNo" => MessageBoxButtons::YesNo,
        "YesNoCancel" => MessageBoxButtons::YesNoCancel,
        _ => MessageBoxButtons::Ok,
    }
}

/// The name of the button an answer pressed (`yes`, `no`, `cancel`); an answer that is not a message box button has none.
fn get_button_name(answer: &PromptAnswer) -> &'static str {
    // Only a message box answers with a button
    match answer {
        PromptAnswer::Message(result) => result.slug(),
        PromptAnswer::Input(_)
        | PromptAnswer::Output
        | PromptAnswer::Error(_)
        | PromptAnswer::Select(_)
        | PromptAnswer::ParserSelect(_)
        | PromptAnswer::Email(_)
        | PromptAnswer::Youtube(_)
        | PromptAnswer::ServerTrust(_) => "",
    }
}

/// The intent that runs the command `id` as the UI would.
fn run_intent(id: &str, params: &serde_json::Value) -> sx_shell::intents::Intent {
    sx_shell::intents::Intent::Run(
        sx_kernel::Request::new(id, sx_contracts::origin::Origin::Ui).params(params.clone()),
    )
}

/// Hides the main window instead of closing it.
fn hide_window(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    // The control channel is told here as well, for the same reason as in `show_window`
    #[cfg(feature = "e2e")]
    crate::e2e::note_main_window_visible(false);
}

impl DesktopApp {
    /// Whether any window is wanted now: the main window is on screen, another window is open or asked for, or the capture's
    /// overlay windows are up. While none is, the UI stack may go Down (plan v7 card K7-09).
    pub fn windows_wanted(&self) -> bool {
        self.core.show_intent().is_visible()
            || self.shell.other_window_wanted()
            || self.overlay_shown
            || self.overlay_closing
            || self.overlay.as_ref().is_some_and(OverlayWindows::is_wanted)
    }

    /// The UI stack goes Down with `ctx`: the shell lets go of the pictures and aims the wakers at the loop, and the pieces
    /// that kept a clone of the context of the UI let it go.
    pub fn release_ui(&mut self, ctx: &Context, wake: &sx_ui_kit::waker::Target) {
        self.log.info("ui: down");
        self.shell.release_ui(ctx, wake);
        // The control channel keeps no clone of the context
        #[cfg(feature = "e2e")]
        crate::e2e::ui_released();
        // The window state of the old context is gone with it
        self.first_frame_pending = true;
    }

    /// The UI stack was built again with `ctx`: the shell installs fonts, theme and icons on it and aims the wakers at it.
    pub fn rebuild_ui(&mut self, ctx: &Context) {
        self.log.info("ui: warming");
        self.shell.rebuild_ui(ctx, &NativeFileMapper);
        // The control channel watches the new context
        #[cfg(feature = "e2e")]
        crate::e2e::ui_built(ctx);
    }
}

impl crate::ui_host::App for DesktopApp {
    fn ui_wanted(&self) -> bool {
        self.windows_wanted()
    }

    fn ui_shows_root(&self) -> bool {
        self.core.show_intent().is_visible()
    }

    fn ui_released(&mut self, ctx: &Context, wake: &crate::ui_host::LoopWaker) {
        self.release_ui(ctx, wake);
    }

    fn ui_built(&mut self, ctx: &Context) {
        self.rebuild_ui(ctx);
    }

    fn on_exit(&mut self) {
        // The settings edited in the last half second are still waiting for their debounced save: the close sequence writes every
        // document now (original `SettingManager.SaveAllSettings`), or the edit would be lost
        let request = Request::new("settings.save", Origin::Ui).params(serde_json::json!({ "kind": "all" }));
        // A save that fails is logged by id; the app ends either way
        if self.shell.dispatcher().dispatch(request).is_err() {
            self.log.info("exit: the settings could not be saved");
        }
        // Recordings that were removed can be taken back until now; after this only from the system's Trash
        let request = Request::new("studio.library_empty", Origin::Ui).params(serde_json::json!({}));
        // They stay aside and go with the next removal
        if self.shell.dispatcher().dispatch(request).is_err() {
            self.log.info("exit: the removed recordings stay aside");
        }
    }

    fn logic(&mut self, ctx: &Context, _frame: &mut crate::ui_host::Frame) {
        // A toast window open before this frame's logic was drawn by the last frame, so it exists
        let hint_window_open = self.shell.viewports().is_open(ViewportKind::Toast);
        self.shell.logic(ctx);
        // The command lines of this launch and of later launches run here; an answered question imports its file
        self.run_launch();
        self.answer_opened();
        self.studio_questions.update(&mut self.shell);
        // Exit was asked for before the project was saved or given up
        if self.studio_questions.take_quit(&self.shell.dispatcher().view()) {
            self.request_exit();
        }
        // An answered `-ImageEffect` question imports the package or offers to enable the effects
        if let Some(imports) = &mut self.effect_imports {
            imports.answer(&mut self.shell, &self.log);
        }
        // The uploaders' questions are shown and answered here, on the UI thread; the uploads wait on their own threads
        if let Some(pump) = &mut self.upload_dialogs {
            pump.pump(&mut self.shell);
        }
        // A panic nobody caught opens the error window here; its answer is read here too
        if let Some(reporter) = &mut self.error_reporter {
            reporter.pump(&mut self.shell, ctx, self.launcher.as_ref());
        }
        #[cfg(feature = "e2e")]
        // The prompts a test asked for are shown and answered here too
        if let Some(pump) = &mut self.e2e_prompts {
            pump.pump(&mut self.shell);
        }
        // Hooks see the state after this frame's pump
        for hook in &mut self.frame_hooks {
            hook(self.shell.dispatcher());
        }
        // A hook that wrote a setting started its debounced save after the shell looked at the timers: ask for the frame that
        // fires it, or the save waits for the next input
        self.shell.wake_for_timers(ctx);
        // eframe shows the window after its first painted frame, so a silent start hides it right after that
        self.hide_silent_start(ctx);
        self.forward_copies();
        // A second launch without arguments puts the tray icon back: the next look at the settings applies it again
        if self.core.show_intent().take_tray_refresh() {
            self.tray_refreshes += 1;
            self.tray_shown = None;
        }
        // The theme, the tray menu and the icon follow the settings; clicks and rows chosen in the tray run
        // The OS theme and the main window's rectangle are read from the UI here; what follows needs no `Context`
        self.follow_settings(ctx.system_theme() == Some(egui::Theme::Dark));
        // A drag that has not settled asks for the frame that ends its quiet period
        if let Some(wait) = self.remember_main_bounds(main_window_bounds(ctx)) {
            ctx.request_repaint_after(wait);
        }
        // A click that waits for a second one asks for the frame that ends the wait
        if let Some(wait) = self.run_tray_picks() {
            ctx.request_repaint_after(wait);
        }
        self.run_shell_jobs();
        self.finish_click_wait(ctx);
        // What a capture on another thread asked of the window and the user
        // A finished capture changed the windows on screen, so the tray lists are read again
        if self.run_capture_requests(ctx) {
            self.refresh_tray_menu();
        }
        // What failed is told where the user can see it
        self.raise_unseen_message(ctx);
        // A second launch, a tray click or "Show ShareX": the core asks for the window, this shows it
        self.run_requests(ctx);
        // The close button hides to the tray (S-SHELL-01) unless the app is quitting or has no tray
        if ctx.input(|i| i.viewport().close_requested()) {
            self.close_main_window(ctx);
        }
        self.finish_hint_wait(ctx, hint_window_open);
        // The hides the close button and the hint decided, and the overlay when a capture wants a selection
        self.run_requests(ctx);
        // The gauge of plan card R-02: the native windows that exist (each holds a GPU surface), the root window `Main` included;
        // the state Down of design B has none. Counted only in the e2e build, so a release frame does not walk the kinds.
        #[cfg(feature = "e2e")]
        {
            let viewports = self.shell.viewports();
            // One count per kind whose native window was created and not yet released
            let created = ViewportKind::ALL
                .iter()
                .filter(|kind| viewports.is_created(**kind))
                .count();
            crate::counters::set("live_ui_objects", created as u64);
            // The toast windows the registry opened: a toast requested while the UI was Down counts like any other
            crate::counters::set("toast_requested", viewports.toast_opens());
            // The catalogs that were kept as text and no key has asked for yet (row K7-03)
            crate::counters::set("i18n_catalogs_pending", self.shell.i18n().pending() as u64);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut crate::ui_host::Frame) {
        self.shell.ui(ui);
        // The first pass that drew the main window since it was shown
        if self.first_frame_pending {
            self.first_frame_pending = false;
            crate::perf::mark(crate::perf::MAIN_WINDOW_FIRST_FRAME);
        }
        // The region overlay windows, while the core wants them and once more after, so the last ones close
        // `overlay_closing` is the one extra frame that lets the last windows close
        if self.overlay_shown || self.overlay_closing {
            self.overlay_closing = false;
            // The windows exist once the app wired the capture; a bare app has none
            if let Some(overlay) = &mut self.overlay {
                let look = sx_feature_capture::ui::overlay::Look {
                    theme: self.shell.theme(),
                    i18n: self.shell.i18n(),
                };
                overlay.show(&ui.ctx().clone(), &look);
            }
        }
    }
}

/// Makes the tray state: visible, tooltip and menu; its events wait in `picks` for the UI thread.
pub fn prepare_tray(tray: &NativeTray, waker: &UiWaker, menu: Vec<TrayMenuItem>, picks: &TrayPicks) {
    // Setters on `NativeTray` only fail on an invalid menu; ours is fixed and valid
    let _ = tray.set_visible(true);
    let _ = tray.set_tooltip("ShareX");
    let _ = tray.set_menu(menu);
    let (waker, picks) = (waker.clone(), picks.clone());
    let _ = tray.set_sink(Box::new(move |event| {
        // A chosen row or a click waits for the UI thread
        match event {
            TrayEvent::MenuItem(id) => picks.push(id),
            // A click runs the action the settings bind to it, which the UI thread decides
            TrayEvent::Click => picks.push(PICK_CLICK.to_owned()),
            TrayEvent::DoubleClick => picks.push(PICK_DOUBLE_CLICK.to_owned()),
            TrayEvent::MiddleClick => picks.push(PICK_MIDDLE_CLICK.to_owned()),
        }
        // The window may be hidden: the repaint makes the next frame act on the intent
        waker.wake();
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_route_to_the_right_intent() {
        let (show, quit) = (ShowIntent::default(), QuitIntent::default());
        // Quit does not show
        route_tray_event(&TrayEvent::MenuItem(MENU_QUIT.to_owned()), &show, &quit);
        assert!(quit.is_requested());
        assert!(!show.take());
        // Show does not quit
        let quit = QuitIntent::default();
        route_tray_event(&TrayEvent::MenuItem(MENU_SHOW.to_owned()), &show, &quit);
        assert!(show.take());
        assert!(!quit.is_requested());
    }

    #[test]
    fn click_shows_and_unknown_rows_do_nothing() {
        let (show, quit) = (ShowIntent::default(), QuitIntent::default());
        route_tray_event(&TrayEvent::MenuItem("nope".to_owned()), &show, &quit);
        assert!(!show.take() && !quit.is_requested());
        // A click shows, once
        route_tray_event(&TrayEvent::Click, &show, &quit);
        assert!(show.take());
        assert!(!show.take());
    }

    #[test]
    fn menu_is_valid_for_the_tray() {
        // The tray rejects empty or duplicate ids
        assert!(NativeTray::new().set_menu(tray_menu()).is_ok());
    }

    #[test]
    fn the_first_tray_icon_is_the_sharex_logo_at_32_px() {
        let rgba = tray_icon_rgba();
        assert_eq!(rgba.len(), 32 * 32 * 4);
        // The same pixels the settings later redraw it with (plain variant): the logo of the design, not a flat disc
        let plain = render_tray_icon(&TrayIconOptions {
            size: 32,
            progress: None,
            white: false,
            template: false,
        });
        assert_eq!(rgba, plain.data.to_vec());
        // The blue petal is opaque, the corner and the hole in the middle of the logo are transparent
        assert_eq!(
            &rgba[(3 * 32 + 6) * 4..(3 * 32 + 6) * 4 + 4],
            &[0x42, 0x85, 0xF4, 0xff]
        );
        assert_eq!(rgba[3], 0x00);
        assert_eq!(rgba[(16 * 32 + 16) * 4 + 3], 0x00);
    }

    #[test]
    fn the_dock_icon_is_the_logo_inside_the_margin_of_a_macos_icon() {
        let icon = dock_icon();
        assert_eq!((icon.width, icon.height), (512, 512));
        assert_eq!(icon.rgba.len(), 512 * 512 * 4);
        // The alpha of a pixel
        let alpha = |x: usize, y: usize| icon.rgba[(y * 512 + x) * 4 + 3];
        // A margin of about a sixth stays free on every side: the edge rows and columns are empty
        assert!((0..512).all(|i| [alpha(i, 0), alpha(i, 511), alpha(0, i), alpha(511, i)] == [0; 4]));
        // The logo is 15% smaller than the 412 px it filled with the first margin of 50 px: about 350 px across, so the first
        // and last lines it touches are 81 px (+-1 for the anti-aliased edge) from the sides
        let touched: Vec<usize> = (0..512).filter(|&i| (0..512).any(|j| alpha(j, i) > 0)).collect();
        let (first, last) = (touched[0], touched[touched.len() - 1]);
        assert!((80..=82).contains(&first), "first line {first}");
        assert!((429..=431).contains(&last), "last line {last}");
        // The logo is there: the point (94, 50) of the logo's 464-unit square is inside its blue petal, and with a margin of 81 of
        // 512 px it lands at (81 + 94 * 350 / 464, 81 + 50 * 350 / 464) = (152, 119)
        assert_eq!(alpha(152, 119), 0xff);
    }
}
