//! Slices and events of the hotkeys feature. Descriptions are user content, so only counts and indices are
//! inspectable (convention §13).

use serde::{Deserialize, Serialize, Serializer};
use std::collections::BTreeMap;
use std::sync::Arc;
use sx_contracts::events::Event;
use sx_hotkeys_model::HotkeyPlatform;
use sx_platform::input::GlobalHotkeys;
use sx_platform::windows::WindowInspector;

/// The job that stays registered while hotkeys are disabled, so the toggle still works.
pub const DISABLE_JOB: &str = "DisableHotkeys";

/// One workflow as the hotkeys feature sees it; `workflows.*` pushes these.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Position of the workflow.
    pub index: usize,
    /// Job name.
    pub job: String,
    /// Description (user content).
    #[serde(default)]
    pub description: String,
    /// `InputKey` name of the main key; empty when unset.
    #[serde(default)]
    pub key: String,
    /// Control held.
    #[serde(default)]
    pub ctrl: bool,
    /// Shift held.
    #[serde(default)]
    pub shift: bool,
    /// Alt held.
    #[serde(default)]
    pub alt: bool,
    /// Win/Command held.
    #[serde(default)]
    pub meta: bool,
}

/// What happened to one workflow's registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// Active.
    Registered,
    /// Nothing to register (no key, or hotkeys are disabled).
    NotConfigured,
    /// Another application owns it.
    InUse,
    /// The combination is not valid.
    Invalid,
    /// This OS cannot register it.
    Unsupported,
    /// The OS refused (permission).
    Refused,
}

impl Status {
    /// Whether the registration failed (as opposed to registered or not wanted).
    pub fn failed(self) -> bool {
        !matches!(self, Status::Registered | Status::NotConfigured)
    }
}

/// The state the settings page and the status bar read.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeysState {
    /// `DisableHotkeys`.
    pub disabled: bool,
    /// `DisableHotkeysOnFullscreen`.
    pub disable_on_fullscreen: bool,
    /// `HotkeyRepeatLimit` in ms.
    pub repeat_limit_ms: u64,
    /// `-NoHotkeys`: only the failed-hotkeys message is suppressed.
    pub ignore_warning: bool,
    /// True while the user records a new hotkey (FS-03-05).
    pub recording: bool,
    /// One status per workflow.
    pub statuses: Vec<Status>,
    /// Counts the registrations; a result of an older one is ignored.
    pub generation: u64,
    /// The workflows to register.
    #[serde(skip)]
    pub entries: Vec<Entry>,
    /// When each workflow last fired (ms).
    #[serde(skip)]
    pub last_fired: BTreeMap<usize, u64>,
}

impl Default for HotkeysState {
    fn default() -> Self {
        Self {
            disabled: false,
            disable_on_fullscreen: false,
            repeat_limit_ms: 500,
            ignore_warning: false,
            recording: false,
            statuses: Vec::new(),
            generation: 0,
            entries: Vec::new(),
            last_fired: BTreeMap::new(),
        }
    }
}

/// The platform handles commands use (`Command::run` has no `self`).
pub struct HotkeysDeps {
    /// The OS registration.
    pub hotkeys: Arc<dyn GlobalHotkeys>,
    /// The fullscreen check.
    pub windows: Arc<dyn WindowInspector>,
    /// Display text of combinations and the OS hints.
    pub os: HotkeyPlatform,
}

/// Holds [`HotkeysDeps`] in a slice. Never written.
#[derive(Clone)]
pub struct HotkeysEnv(pub Arc<HotkeysDeps>);

impl Serialize for HotkeysEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Nothing to show: the handles are not state.
        serializer.serialize_unit()
    }
}

/// A warning about hotkeys that could not be registered; the notifications feature shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistrationFailed {
    /// Title.
    pub title: String,
    /// Text.
    pub text: String,
}

impl Event for RegistrationFailed {}

/// Hotkeys were turned off or on; the notifications feature plays the sound and shows the tip.
#[derive(Clone, Debug, PartialEq)]
pub struct Toggled {
    /// The new state.
    pub disabled: bool,
    /// "Hotkeys disabled." / "Hotkeys enabled."
    pub text: String,
    /// The triggering workflow's notification settings; `None` for the tray toggle.
    pub settings: Option<serde_json::Value>,
}

impl Event for Toggled {}

/// A press was accepted and its workflow was asked to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pressed {
    /// Position of the workflow.
    pub index: usize,
}

impl Event for Pressed {}
