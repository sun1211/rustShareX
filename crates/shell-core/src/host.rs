//! What the app windows (debug log, About, start screen) ask of the host application (plan R5-15).
//!
//! Original: `AboutForm`, `DebugForm`, `StartupForm` called the OS and the settings directly. Ported from: `$TS`
//! `services.app`, `services.debugLog`, `services.integration` and `services.updates`. The windows live below the
//! application and may not reach the OS or other features, so the application supplies one [`AppHost`].

use serde_json::Value;
use sx_kernel::ReadView;

/// The operating system, for the texts that name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostOs {
    /// Windows.
    Windows,
    /// macOS.
    MacOs,
    /// Linux.
    Linux,
}

/// The name of the system as the texts spell it.
pub fn os_label(os: HostOs) -> &'static str {
    // One display name per system
    match os {
        HostOs::Windows => "Windows",
        HostOs::MacOs => "macOS",
        HostOs::Linux => "Linux",
    }
}

/// Build facts the About window shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppInfo {
    /// The application version.
    pub version: String,
    /// The commit the build was made from.
    pub commit: String,
    /// The system the app runs on.
    pub os: HostOs,
    /// The CPU architecture.
    pub arch: String,
}

/// The state of the "run at startup" integration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupState {
    /// On.
    Enabled,
    /// Off.
    Disabled,
    /// On, forced by the organization.
    EnabledByPolicy,
    /// Off, forced by the organization.
    DisabledByPolicy,
    /// Off in the system's own startup settings.
    DisabledByUser,
    /// Not known yet or not supported here.
    Unknown,
}

/// A link of the About window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AboutLink {
    /// The website.
    Website,
    /// The project page.
    Github,
    /// The changelog.
    Changelog,
    /// The privacy policy.
    Privacy,
    /// Donations.
    Donate,
    /// The X profile.
    X,
    /// The Discord server.
    Discord,
    /// The subreddit.
    Reddit,
    /// Jaex's page.
    Jaex,
    /// McoreD's page.
    McoreD,
}

/// The application's side of the app windows.
pub trait AppHost: Send + Sync {
    /// Version, commit and system.
    fn info(&self) -> AppInfo;
    /// The last About probe: `up-to-date`, `update-available`, `disabled` or `failed`; `None` while it is running.
    fn update_status(&self, view: &ReadView) -> Option<&'static str>;
    /// A value of the application settings by document path (`ThemeOptions.Theme`).
    fn setting(&self, view: &ReadView, path: &str) -> Option<Value>;
    /// The state of the startup integration.
    fn startup(&self) -> StartupState;
    /// Switches the startup integration.
    fn set_startup(&self, on: bool);
    /// Opens a page of the About window in the browser.
    fn open_link(&self, link: AboutLink);
    /// Opens the log file.
    fn open_log_file(&self);
    /// Opens the folder the application runs from.
    fn open_app_folder(&self);
    /// Uploads the whole debug log as text.
    fn upload_log(&self, text: &str);
}
