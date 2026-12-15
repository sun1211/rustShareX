//! The runtime settings host (flow 01 §5, F-APP-14): after the settings load and after every edit, the subsystems that
//! cache a setting are told to re-read it.
//!
//! Original: `ApplicationSettingsRuntime.ApplyCore`. Ported from: `$TS apps/desktop/src/main/runtime-settings-host.ts` and
//! `packages/core/src/features/settings/runtime-apply.ts`. The URL encoding, clipboard, EXIF, browser, recent
//! colours, dev mode and taskbar progress are read on every use and need no applier. The proxy is read by the HTTP client
//! on every request in the original; here the client is rebuilt when the proxy changes ([`proxy_url`], [`frame_hook`]), and
//! the simultaneous upload limit goes to the task queue the same way. Rust-only addition: the
//! `screenshots` subsystem hands the pipeline its save folder (the original reads `ScreenshotsFolder` per capture) and
//! the quick task presets of the menu the pipeline asks, and the toast, sound and toast-text settings of a finished task.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::upload::follow_document;
use sx_kernel::Request;

/// The subsystems an edit can touch, in the order `ApplyCore` runs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subsystem {
    /// `ProxySettings` (the frame hook hands them to the HTTP client).
    Proxy,
    /// `UrlEncodeIgnoreEmoji` (read per use).
    UrlEncoding,
    /// The clipboard image options (read per use).
    Clipboard,
    /// `RotateImageByExifOrientationData` (read per use).
    ExifRotation,
    /// `BrowserPath` (read per launch).
    Browser,
    /// `RecentColors` (read per use).
    RecentColors,
    /// `DevMode` (read per use).
    DevMode,
    /// `RecentTasksMaxCount`.
    RecentTasks,
    /// The hotkey registration.
    Hotkeys,
    /// The tray icon.
    Tray,
    /// `TaskbarProgressEnabled` (read per use).
    Taskbar,
    /// The update check.
    Updates,
    /// The save folder, the quick task presets and the completion settings of the capture pipeline (Rust-only).
    Screenshots,
    /// The menus; every change reaches them.
    Menus,
}

/// Every subsystem in apply order.
const ALL: [Subsystem; 14] = [
    Subsystem::Proxy,
    Subsystem::UrlEncoding,
    Subsystem::Clipboard,
    Subsystem::ExifRotation,
    Subsystem::Browser,
    Subsystem::RecentColors,
    Subsystem::DevMode,
    Subsystem::RecentTasks,
    Subsystem::Hotkeys,
    Subsystem::Tray,
    Subsystem::Taskbar,
    Subsystem::Updates,
    Subsystem::Screenshots,
    Subsystem::Menus,
];

impl Subsystem {
    /// The log name.
    fn name(self) -> &'static str {
        // One name per subsystem
        match self {
            Self::Proxy => "proxy",
            Self::UrlEncoding => "url-encoding",
            Self::Clipboard => "clipboard",
            Self::ExifRotation => "exif-rotation",
            Self::Browser => "browser",
            Self::RecentColors => "recent-colors",
            Self::DevMode => "dev-mode",
            Self::RecentTasks => "recent-tasks",
            Self::Hotkeys => "hotkeys",
            Self::Tray => "tray",
            Self::Taskbar => "taskbar",
            Self::Updates => "updates",
            Self::Screenshots => "screenshots",
            Self::Menus => "menus",
        }
    }

    /// The `ApplicationConfig` keys the subsystem reads; the menus have none of their own.
    fn keys(self) -> &'static [&'static str] {
        // The keys of `RUNTIME_SETTING_KEYS`
        match self {
            Self::Proxy => &["ProxySettings"],
            Self::UrlEncoding => &["UrlEncodeIgnoreEmoji"],
            Self::Clipboard => &[
                "DefaultClipboardCopyImageFillBackground",
                "UseAlternativeClipboardCopyImage",
                "UseAlternativeClipboardGetImage",
            ],
            Self::ExifRotation => &["RotateImageByExifOrientationData"],
            Self::Browser => &["BrowserPath"],
            Self::RecentColors => &["RecentColors"],
            Self::DevMode => &["DevMode"],
            Self::RecentTasks => &["RecentTasksMaxCount"],
            Self::Hotkeys => &[
                "DisableHotkeys",
                "DisableHotkeysOnFullscreen",
                "HotkeyRepeatLimit",
            ],
            Self::Tray => &[
                "ShowTray",
                "UseWhiteShareXIcon",
                "TrayIconProgressEnabled",
                "TrayLeftClickAction",
                "TrayLeftDoubleClickAction",
                "TrayMiddleClickAction",
            ],
            Self::Taskbar => &["TaskbarProgressEnabled"],
            Self::Updates => &["AutoCheckUpdate", "UpdateChannel", "CheckPreReleaseUpdates"],
            Self::Screenshots => &[
                "UseCustomScreenshotsPath",
                "CustomScreenshotsPath",
                "CustomScreenshotsPath2",
                "SaveImageSubFolderPattern",
                "QuickTaskPresets",
                "DefaultTaskSettings",
            ],
            Self::Menus => &[],
        }
    }
}

/// Why the appliers run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The first apply after start, a reset or an import.
    Boot,
    /// An `ApplicationConfig` edit.
    Application,
    /// A `HotkeysConfig` (workflow) edit.
    Hotkeys,
}

/// Which document an edit changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    /// `ApplicationConfig`.
    Application,
    /// `HotkeysConfig`.
    Hotkeys,
    /// `UploadersConfig`.
    Uploaders,
}

/// An applier that hands the settings to a subsystem and reports a failure as text.
pub type Applier = Box<dyn FnMut(&Value) -> Result<(), String>>;

/// How each subsystem the host caches re-reads its setting.
pub struct Deps {
    /// Shows or hides the tray icon and redraws it.
    pub tray: Box<dyn FnMut()>,
    /// Rebuilds the macOS menu bar and Dock menu.
    pub menus: Box<dyn FnMut()>,
    /// Re-reads the update settings.
    pub updates: Box<dyn FnMut()>,
    /// Re-registers the hotkeys; the argument says whether refused keys are reported.
    pub hotkeys: Box<dyn FnMut(bool)>,
    /// Trims the recent tasks to a lowered maximum.
    pub recent_tasks: Box<dyn FnMut()>,
    /// Hands the application settings to the capture pipeline.
    pub screenshots: Applier,
    /// `-NoHotkeys`: the failed-hotkeys message is suppressed this session.
    pub no_hotkeys: bool,
    /// A failing subsystem is reported here.
    pub log: Box<dyn FnMut(&str)>,
}

/// Applies edits to the subsystems that cache a setting.
pub struct RuntimeSettingsHost {
    deps: Deps,
    applied: Value,
}

impl RuntimeSettingsHost {
    /// A host that treats `initial` as the settings already applied.
    pub fn new(deps: Deps, initial: Value) -> Self {
        Self {
            deps,
            applied: initial,
        }
    }

    /// Runs every applier (start-up, or a reset or import that replaced the whole file).
    pub fn apply_all(&mut self, config: &Value) {
        self.applied = config.clone();
        self.apply(&ALL, Cause::Boot, config);
    }

    /// Reacts to an edit of one document.
    pub fn on_edit(&mut self, edit: Edit, config: &Value) {
        // Uploader settings are read per upload: nothing is cached
        match edit {
            Edit::Uploaders => {}
            // Workflows changed: re-register the hotkeys and rebuild the menus
            Edit::Hotkeys => self.apply(&[Subsystem::Hotkeys, Subsystem::Menus], Cause::Hotkeys, config),
            // The application document: apply what differs from the last snapshot
            Edit::Application => {
                let changed = self.changed(config);
                self.applied = config.clone();
                self.apply(&changed, Cause::Application, config);
            }
        }
    }

    /// The subsystems whose keys differ from the applied snapshot, in apply order; the menus always follow.
    fn changed(&self, next: &Value) -> Vec<Subsystem> {
        let mut changed: Vec<Subsystem> = ALL
            .iter()
            .copied()
            .filter(|s| s.keys().iter().any(|k| self.applied.get(*k) != next.get(*k)))
            .collect();
        // The menus show many settings: any change rebuilds them
        if !changed.contains(&Subsystem::Menus) {
            changed.push(Subsystem::Menus);
        }
        changed
    }

    /// Runs the appliers of `subsystems` in the fixed apply order; a failing one is logged and the rest still run.
    pub fn apply(&mut self, subsystems: &[Subsystem], cause: Cause, config: &Value) {
        // The order is the host's, whatever order the caller listed them in
        for subsystem in ALL {
            // Not asked for
            if !subsystems.contains(&subsystem) {
                continue;
            }
            // One failing subsystem must not leave the others with stale settings
            if let Err(error) = self.run(subsystem, cause, config) {
                let message = format!("Applying runtime settings failed ({}): {error}", subsystem.name());
                (self.deps.log)(&message);
            }
        }
    }

    /// One subsystem's applier; the subsystems read live have none.
    fn run(&mut self, subsystem: Subsystem, cause: Cause, config: &Value) -> Result<(), String> {
        // Each subsystem re-reads its own part of the settings
        match subsystem {
            Subsystem::RecentTasks => (self.deps.recent_tasks)(),
            // A reload warns about keys the OS refused unless -NoHotkeys; an edit re-registers silently
            Subsystem::Hotkeys => (self.deps.hotkeys)(cause == Cause::Boot && !self.deps.no_hotkeys),
            Subsystem::Tray => (self.deps.tray)(),
            Subsystem::Updates => (self.deps.updates)(),
            // The pipeline reports whether it accepted the settings; the result goes to the caller
            Subsystem::Screenshots => return (self.deps.screenshots)(config),
            // The tray icon and the macOS menus are the only cached parts of the menus
            Subsystem::Menus => {
                (self.deps.tray)();
                (self.deps.menus)();
            }
            // Read on every use: nothing to re-apply
            Subsystem::Proxy
            | Subsystem::UrlEncoding
            | Subsystem::Clipboard
            | Subsystem::ExifRotation
            | Subsystem::Browser
            | Subsystem::RecentColors
            | Subsystem::DevMode
            | Subsystem::Taskbar => {}
        }
        Ok(())
    }
}

/// A string setting, empty when missing.
fn text<'a>(config: &'a Value, key: &str) -> &'a str {
    config.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// `text` as the user-info part of a URL: letters, digits and `-._~` stay, every other UTF-8 byte becomes `%XX` (the HTTP client
/// decodes it once, so a `:` or `@` in a password cannot end the user-info early).
fn escape_userinfo(text: &str) -> String {
    let mut out = String::new();
    // One byte at a time: the unreserved ones pass, the others are written in hex
    for byte in text.bytes() {
        // An unreserved byte is written as it is, any other as `%` and two hex digits
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The proxy the document's `ProxySettings` name as a URL (`http://[user[:password]@]host:port`); `None` for no proxy: the
/// method is not `Manual`, the host is empty or the port is not 1 to 65535 (original: `ProxyInfo.IsValidProxy`; `$TS`
/// `proxyFor`). The method `Automatic` (the system's choice) has no producer yet and goes direct. The URL can hold the
/// password: it is handed to the HTTP client and never logged (convention §13).
pub fn proxy_url(config: &Value) -> Option<String> {
    let proxy = config.get("ProxySettings")?;
    // Only a hand-written proxy is used here
    if text(proxy, "ProxyMethod") != "Manual" {
        return None;
    }
    let host = text(proxy, "Host").trim();
    // A proxy needs a host and a port that exists
    let port = proxy
        .get("Port")
        .and_then(Value::as_u64)
        .filter(|port| (1..=65535).contains(port))?;
    // Without a host there is no proxy
    if host.is_empty() {
        // Going direct
        return None;
    }
    // Only a user name makes the proxy ask for credentials (`$TS`: the Basic header needs a name); the password may be empty
    let user = text(proxy, "Username");
    // No user name: no credentials in the URL
    let credentials = if user.is_empty() {
        String::new()
    } else {
        format!(
            "{}:{}@",
            escape_userinfo(user),
            escape_userinfo(text(proxy, "Password"))
        )
    };
    Some(format!("http://{credentials}{host}:{port}"))
}

/// The upload buffer in bytes (`BufferSizePower`: 2^n KiB, original `Math.Pow(2, BufferSizePower) * 1024`). A missing or
/// non-number setting is the original's default power 5 (32 KiB); the settings page offers 0 to 10, so a power outside
/// that range is cut to it (`$TS` `coerceValue`).
pub fn buffer_size(config: &Value) -> usize {
    let power = config
        .get("BufferSizePower")
        .and_then(Value::as_i64)
        .unwrap_or(5)
        .clamp(0, 10);
    // 2^power KiB: the power is within 0..=10, so the shift cannot overflow
    1024usize << power
}

/// The most tasks that run at once (`UploadLimit`; 0 is no limit): a missing, negative or non-number setting is no limit.
fn upload_limit(config: &Value) -> usize {
    config
        .get("UploadLimit")
        .and_then(Value::as_i64)
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(0)
}

/// The params of `update.configure` for the application settings `config`: `AutoCheckUpdate` (on when missing),
/// `UpdateChannel` (`Release` when missing) and the `DisableUpdateCheck` policy. Only the call made when the app starts
/// (`at_startup`) waits a minute before its first check; a later one checks at once (`update-service.ts:127-139`).
pub fn update_configure_params(config: &Value, policy_disabled: bool, at_startup: bool) -> Value {
    json!({
        "autoCheck": config.get("AutoCheckUpdate").and_then(Value::as_bool).unwrap_or(true),
        "channel": config.get("UpdateChannel").and_then(Value::as_str).unwrap_or("Release"),
        "policyDisabled": policy_disabled,
        "atStartup": at_startup,
    })
}

/// The screenshots root (original: `AppPaths.ScreenshotsParentFolder`): the custom path, the secondary one when the
/// primary is missing, else `<personal>/Screenshots`.
pub fn screenshots_root(config: &Value, personal: &Path, exists: &dyn Fn(&Path) -> bool) -> PathBuf {
    let default = personal.join("Screenshots");
    // The default folder unless the custom path is switched on
    if config.get("UseCustomScreenshotsPath").and_then(Value::as_bool) != Some(true) {
        return default;
    }
    let (primary, secondary) = (
        text(config, "CustomScreenshotsPath"),
        text(config, "CustomScreenshotsPath2"),
    );
    // A set primary path is tried first
    if !primary.is_empty() {
        // Without a secondary, or when the primary exists, the primary wins
        if secondary.is_empty() || exists(Path::new(primary)) {
            return PathBuf::from(primary);
        }
    }
    // The primary is missing: the secondary takes over when it exists
    if !secondary.is_empty() && exists(Path::new(secondary)) {
        return PathBuf::from(secondary);
    }
    default
}

/// The frame hook that keeps the subsystems in step with the application settings document.
///
/// It runs every frame, compares the document with the last one it applied, and applies the difference (everything on
/// the first non-empty document). Only the pipeline's save folder and quick task presets have a live applier so far;
/// the tray, menus, hotkey and recent-task appliers have no setting-driven state in this build yet. The updater follows
/// `AutoCheckUpdate` and `UpdateChannel` (`update.configure`).
///
/// The same change also hands the upload members of the document (after-upload flags, URL rewrites, the shortener and
/// sharing choices, the extension lists, filters, retries, name pattern and early copy) to the upload step, together
/// with the previous document, so a member that did not change keeps what `tasks.configure_upload` set.
///
/// Two more settings reach their holders the same way: `UploadLimit` goes to the task queue (`tasks.configure`, which also
/// starts the queued tasks a raised limit lets through) and `ProxySettings` to the HTTP client `http` that every feature
/// sends through.
///
/// Original: `WorkerTask` reads `TaskSettings` when it starts. Ported from: `$TS upload-service.ts` (`taskSettings.*`).
pub fn frame_hook(
    pipeline: std::sync::Arc<sx_feature_tasks::pipeline::Pipeline>,
    personal: PathBuf,
    http: std::sync::Arc<crate::upload_host::ProxiedHttp>,
    log: Box<dyn FnMut(&str)>,
) -> crate::app::FrameHook {
    // The host's log and the hook's own reports (a proxy that cannot be used) are the same sink
    let log = std::rc::Rc::new(std::cell::RefCell::new(log));
    let host_log = std::rc::Rc::clone(&log);
    // The upload step follows the document through this handle; the screenshots applier below owns the other one
    let upload_pipeline = std::sync::Arc::clone(&pipeline);
    // The updates applier only notes that the update settings changed; the hook below sends them (an applier has no dispatcher)
    let updates_changed = std::rc::Rc::new(std::cell::Cell::new(false));
    let updates_noted = std::rc::Rc::clone(&updates_changed);
    let deps = Deps {
        tray: Box::new(|| {}),
        menus: Box::new(|| {}),
        updates: Box::new(move || updates_noted.set(true)),
        hotkeys: Box::new(|_| {}),
        recent_tasks: Box::new(|| {}),
        screenshots: Box::new(move |config| {
            // The folder, the completion, the actions and the combiner change here; the name patterns and the Image and
            // Advanced members follow the document through `follow_document`, which the frame hook calls on every edit
            let mut settings = pipeline.settings();
            // The custom paths are tested as they are used: with their `%Variables%` expanded
            settings.save_dir = screenshots_root(config, &personal, &|p| {
                Path::new(&pipeline.resolve_folder(&p.to_string_lossy())).is_dir()
            })
            .to_string_lossy()
            .into_owned();
            settings.save_sub_folder_pattern = text(config, "SaveImageSubFolderPattern").to_owned();
            // The toast, sounds and toast text of a finished task follow the default task settings
            sx_feature_tasks::pipeline::apply_completion_settings(&mut settings, config);
            // The Actions list decides whether `PerformActions` plans its step and gives the hook the programs to run
            sx_feature_tasks::pipeline::apply_action_settings(&mut settings, config);
            // The combine actions of the task menu use the saved image combiner options
            sx_feature_tasks::pipeline::apply_combiner_settings(&mut settings, config);
            pipeline.configure(settings);
            // The quick task menu of the next capture lists the presets of the settings
            pipeline.set_quick_task_presets(sx_feature_tasks::pipeline::quick_task_presets_of(config));
            Ok(())
        }),
        no_hotkeys: false,
        log: Box::new(move |message| (host_log.borrow_mut())(message)),
    };
    let mut host = RuntimeSettingsHost::new(deps, Value::Null);
    let mut applied: Option<Value> = None;
    // What the hook last handed to the HTTP client and to the task queue; nothing before the first document
    let mut proxy_sent: Option<Option<String>> = None;
    let mut limit_sent: Option<usize> = None;
    let mut buffer_sent: Option<usize> = None;
    // The drop window's settings the queue's state last got
    let mut drop_sent: Option<sx_feature_tasks::drop_window::DropWindowSettings> = None;
    Box::new(move |dispatcher| {
        // The settings slice is absent until the catalog loads
        let view = dispatcher.view();
        // Without the settings documents there is nothing to diff
        let Some(docs) = view.get::<sx_feature_settings::SettingsDocs>() else {
            // Wait for the documents to be loaded
            return;
        };
        // The plain serde form is what the host diffs
        let Ok(config) = sx_sharex_json::from_value::<Value>(&docs.application) else {
            return;
        };
        // A null document means nothing has loaded yet
        if !config.is_object() {
            return;
        }
        // The `DisableUpdateCheck` policy the settings feature read at the last load
        let update_policy = view
            .get::<sx_feature_settings::SettingsState>()
            .is_some_and(|s| s.update_check_disabled);
        // Nothing changed yet in this frame
        updates_changed.set(false);
        // An applied document is remembered; a failure is already logged by the host
        match &applied {
            // Unchanged since the last frame
            Some(last) if *last == config => {}
            // The first document: apply everything, and the upload step takes every member
            None => {
                follow_document(&upload_pipeline, None, &config);
                host.apply_all(&config);
            }
            // An edit: apply what differs, and the upload step takes the members that differ from the last document
            Some(last) => {
                follow_document(&upload_pipeline, Some(last), &config);
                host.on_edit(Edit::Application, &config);
                // `AutoCheckUpdate` or `UpdateChannel` changed: the update manager follows, and a switch to on checks at once
                if updates_changed.get() {
                    let params = update_configure_params(&config, update_policy, false);
                    // A refusal is logged and the next edit tries again
                    if let Err(error) =
                        dispatcher.dispatch(Request::new("update.configure", Origin::Ui).params(params))
                    {
                        (log.borrow_mut())(&format!("Applying runtime settings failed (updates): {error}"));
                    }
                }
            }
        }
        // The proxy goes to the HTTP client at the first document and whenever the URL it names changes (an edit of the
        // method, the host or the port gives a new URL; one that names none, like a half-typed host, keeps going direct)
        let proxy = proxy_url(&config);
        // Only a URL that differs from the one the client got is handed over
        if proxy_sent.as_ref() != Some(&proxy) {
            // A proxy the client cannot use is reported (without its URL) and the client stays as it was
            if let Err(error) = http.set_proxy(proxy.as_deref()) {
                (log.borrow_mut())(&format!("Applying runtime settings failed (proxy): {error}"));
            }
            proxy_sent = Some(proxy);
        }
        // The upload buffer goes to the HTTP client at the first document and whenever it changes
        let buffer = buffer_size(&config);
        // Only a size that differs from the one the client got is handed over
        if buffer_sent != Some(buffer) {
            http.set_buffer_size(buffer);
            buffer_sent = Some(buffer);
        }
        // The upload limit goes to the task queue at the first document and whenever it changes
        let limit = upload_limit(&config);
        // Only a limit that differs from the one the queue got is handed over
        if limit_sent != Some(limit) {
            let request = Request::new("tasks.configure", Origin::Ui).params(json!({ "uploadLimit": limit }));
            // A refusal is logged by the dispatcher and the next frame tries again
            if dispatcher.dispatch(request).is_ok() {
                limit_sent = Some(limit);
            }
        }
        // The drop window follows its five members the same way: at the first document and whenever one changes
        let drop = sx_feature_tasks::drop_window::drop_window_settings_of(&config);
        // Only settings that differ from the ones the state got are handed over
        if drop_sent.as_ref() != Some(&drop) {
            let request = Request::new("tasks.configure", Origin::Ui).params(json!({ "dropWindow": drop }));
            // A refusal is logged by the dispatcher and the next frame tries again
            if dispatcher.dispatch(request).is_ok() {
                drop_sent = Some(drop);
            }
        }
        applied = Some(config);
    })
}
