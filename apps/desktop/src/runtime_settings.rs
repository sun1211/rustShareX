//! The runtime settings host (flow 01 §5, F-APP-14): after the settings load and after every edit, the subsystems that
//! cache a setting are told to re-read it.
//!
//! Original: `ApplicationSettingsRuntime.ApplyCore`. Ported from: `$TS apps/desktop/src/main/runtime-settings-host.ts` and
//! `packages/core/src/features/settings/runtime-apply.ts`. The proxy, URL encoding, clipboard, EXIF, browser, recent
//! colours, dev mode and taskbar progress are read on every use and need no applier. Rust-only addition: the
//! `screenshots` subsystem hands the pipeline its save folder (the original reads `ScreenshotsFolder` per capture) and
//! the quick task presets of the menu the pipeline asks, and the toast, sound and toast-text settings of a finished task.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The subsystems an edit can touch, in the order `ApplyCore` runs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subsystem {
    /// `ProxySettings` (read per request).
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
/// the tray, menus, updater, hotkey and recent-task appliers have no setting-driven state in this build yet.
pub fn frame_hook(
    pipeline: std::sync::Arc<sx_feature_tasks::pipeline::Pipeline>,
    personal: PathBuf,
    mut log: Box<dyn FnMut(&str)>,
) -> crate::app::FrameHook {
    let deps = Deps {
        tray: Box::new(|| {}),
        menus: Box::new(|| {}),
        updates: Box::new(|| {}),
        hotkeys: Box::new(|_| {}),
        recent_tasks: Box::new(|| {}),
        screenshots: Box::new(move |config| {
            // Only the folder and completion settings change; the rest of the pipeline settings stay as composed
            let mut settings = pipeline.settings();
            settings.save_dir = screenshots_root(config, &personal, &|p| p.is_dir())
                .to_string_lossy()
                .into_owned();
            settings.save_sub_folder_pattern = text(config, "SaveImageSubFolderPattern").to_owned();
            // The toast, sounds and toast text of a finished task follow the default task settings
            sx_feature_tasks::pipeline::apply_completion_settings(&mut settings, config);
            pipeline.configure(settings);
            // The quick task menu of the next capture lists the presets of the settings
            pipeline.set_quick_task_presets(sx_feature_tasks::pipeline::quick_task_presets_of(config));
            Ok(())
        }),
        no_hotkeys: false,
        log: Box::new(move |message| log(message)),
    };
    let mut host = RuntimeSettingsHost::new(deps, Value::Null);
    let mut applied: Option<Value> = None;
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
        // An applied document is remembered; a failure is already logged by the host
        match &applied {
            // Unchanged since the last frame
            Some(last) if *last == config => {}
            // The first document: apply everything
            None => host.apply_all(&config),
            // An edit: apply what differs
            Some(_) => host.on_edit(Edit::Application, &config),
        }
        applied = Some(config);
    })
}
