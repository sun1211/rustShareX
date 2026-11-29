//! Runtime settings: which subsystem a settings change touches and in which order the appliers run.
//!
//! Original: `Program.cs` / `SettingManager.cs` apply paths. Ported from:
//! `$TS packages/core/src/features/settings/runtime-apply.ts`.

use crate::platform::Platform;
use sx_sharex_json::Value;

/// A runtime subsystem that caches settings, in the order its applier runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subsystem {
    /// Proxy settings.
    Proxy,
    /// URL encoding of emoji.
    UrlEncoding,
    /// Clipboard image options.
    Clipboard,
    /// EXIF orientation rotation.
    ExifRotation,
    /// Browser used for links.
    Browser,
    /// Recent colours.
    RecentColors,
    /// Developer mode.
    DevMode,
    /// Recent tasks length.
    RecentTasks,
    /// Hotkey registration.
    Hotkeys,
    /// Tray icon.
    Tray,
    /// Taskbar progress.
    Taskbar,
    /// Update checker.
    Updates,
    /// Menus (always last).
    Menus,
}

/// Every subsystem in applier order.
pub const ORDER: [Subsystem; 13] = [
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
    Subsystem::Menus,
];

/// The `ApplicationConfig` keys a subsystem caches.
pub fn runtime_keys(subsystem: Subsystem) -> &'static [&'static str] {
    // One arm per subsystem, listing the keys it reads
    match subsystem {
        Subsystem::Proxy => &["ProxySettings"],
        Subsystem::UrlEncoding => &["URLEncodeIgnoreEmoji"],
        Subsystem::Clipboard => &[
            "DefaultClipboardCopyImageFillBackground",
            "UseAlternativeClipboardCopyImage",
            "UseAlternativeClipboardGetImage",
        ],
        Subsystem::ExifRotation => &["RotateImageByExifOrientationData"],
        Subsystem::Browser => &["BrowserPath"],
        Subsystem::RecentColors => &["RecentColors"],
        Subsystem::DevMode => &["DevMode"],
        Subsystem::RecentTasks => &["RecentTasksMaxCount"],
        Subsystem::Hotkeys => &[
            "DisableHotkeys",
            "DisableHotkeysOnFullscreen",
            "HotkeyRepeatLimit",
        ],
        Subsystem::Tray => &[
            "ShowTray",
            "UseWhiteShareXIcon",
            "TrayIconProgressEnabled",
            "TrayLeftClickAction",
            "TrayLeftDoubleClickAction",
            "TrayMiddleClickAction",
        ],
        Subsystem::Taskbar => &["TaskbarProgressEnabled"],
        Subsystem::Updates => &["AutoCheckUpdate", "UpdateChannel", "CheckPreReleaseUpdates"],
        Subsystem::Menus => &[],
    }
}

/// The subsystems whose keys differ between two snapshots; the menus are always refreshed after a change.
pub fn changed_runtime_subsystems(previous: &Value, next: &Value) -> Vec<Subsystem> {
    // The same snapshot is no change at all
    if previous == next {
        return Vec::new();
    }
    // Keep the subsystems with at least one differing key
    let mut changed: Vec<Subsystem> = ORDER
        .iter()
        .copied()
        .filter(|&subsystem| {
            runtime_keys(subsystem).iter().any(|key| {
                previous.as_object().and_then(|o| o.get(key)) != next.as_object().and_then(|o| o.get(key))
            })
        })
        .collect();
    // Original: every Apply rebuilds the menus
    changed.push(Subsystem::Menus);
    changed
}

/// Why appliers run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyCause {
    /// First application at startup.
    Boot,
    /// The workflows (HotkeysConfig) changed.
    Hotkeys,
    /// The ApplicationConfig changed.
    Application,
}

/// Which settings document changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    /// ApplicationConfig.
    Application,
    /// HotkeysConfig.
    Hotkeys,
    /// UploadersConfig (nothing to apply).
    Uploaders,
}

type Apply = Box<dyn FnMut(ApplyCause) -> Result<(), String>>;
type OnError = Box<dyn FnMut(Subsystem, String)>;

/// Runs the registered appliers in the fixed order when settings change.
pub struct RuntimeApplier {
    last: Value,
    appliers: Vec<(Subsystem, Apply)>,
    on_error: Option<OnError>,
    disposed: bool,
}

impl RuntimeApplier {
    /// An applier whose diff baseline is the given snapshot.
    pub fn new(snapshot: Value) -> Self {
        Self {
            last: snapshot,
            appliers: Vec::new(),
            on_error: None,
            disposed: false,
        }
    }

    /// Registers the applier of one subsystem.
    pub fn on(
        &mut self,
        subsystem: Subsystem,
        apply: impl FnMut(ApplyCause) -> Result<(), String> + 'static,
    ) {
        self.appliers.push((subsystem, Box::new(apply)));
    }

    /// Registers the sink for applier failures.
    pub fn on_error(&mut self, sink: impl FnMut(Subsystem, String) + 'static) {
        self.on_error = Some(Box::new(sink));
    }

    /// Runs the given subsystems in the fixed order; one failure never stops the others.
    pub fn apply(&mut self, subsystems: &[Subsystem], cause: ApplyCause) {
        // Walk the fixed order, not the request order
        for subsystem in ORDER {
            // Skip subsystems not requested
            if !subsystems.contains(&subsystem) {
                continue;
            }
            // Run every applier registered for it
            for (owner, apply) in &mut self.appliers {
                // Another subsystem's applier
                if *owner != subsystem {
                    continue;
                }
                // Report a failure and carry on
                if let Err(message) = apply(cause) {
                    // Without a sink the failure is dropped
                    if let Some(sink) = self.on_error.as_mut() {
                        sink(subsystem, message);
                    }
                }
            }
        }
    }

    /// Boot: every subsystem, and the new diff baseline.
    pub fn apply_all(&mut self, snapshot: &Value) {
        self.last = snapshot.clone();
        self.apply(&ORDER, ApplyCause::Boot);
    }

    /// A settings document changed: re-apply what it affects.
    pub fn on_changed(&mut self, kind: ChangeKind, application: &Value) {
        // Nothing after dispose
        if self.disposed {
            return;
        }
        // Each document affects different subsystems
        match kind {
            // Uploaders have no runtime cache
            ChangeKind::Uploaders => {}
            // Original: ReloadAsync re-registers hotkeys and rebuilds menus
            ChangeKind::Hotkeys => self.apply(&[Subsystem::Hotkeys, Subsystem::Menus], ApplyCause::Hotkeys),
            // Diff against the last applied snapshot, then advance it
            ChangeKind::Application => {
                let changed = changed_runtime_subsystems(&self.last, application);
                self.last = application.clone();
                self.apply(&changed, ApplyCause::Application);
            }
        }
    }

    /// Stops reacting to changes.
    pub fn dispose(&mut self) {
        self.disposed = true;
    }
}

/// The browser to force on a launch request: only `open-url` requests without one, and a non-blank setting.
pub fn browser_for_launch(is_open_url: bool, explicit: Option<&str>, setting: &str) -> Option<String> {
    let trimmed = setting.trim();
    // Paths, explicit choices and an empty setting stay untouched
    if !is_open_url || explicit.is_some() || trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Program and arguments that open a URL in the chosen browser; macOS bundles go through `open -a`.
pub fn browser_launch_argv(path: &str, url: &str, platform: Platform) -> (String, Vec<String>) {
    // A bundle directory (not an executable inside it) is opened by LaunchServices
    if platform == Platform::Macos && (path.ends_with(".app") || path.ends_with(".app/")) {
        return (
            "open".to_owned(),
            vec!["-a".to_owned(), path.to_owned(), url.to_owned()],
        );
    }
    (path.to_owned(), vec![url.to_owned()])
}
