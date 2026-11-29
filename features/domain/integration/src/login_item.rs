//! The run-at-login item state (Original: `StartupManager`; F-INT-08, MAC-24).
//!
//! Ported from: `$TS apps/desktop/src/main/login-item.ts`. Windows reads the Run entry and its StartupApproved flag;
//! macOS 13+ reports the SMAppService status, where "requires approval" means the user switched ShareX off in System
//! Settings. Only the state mapping lives here; reading the OS is a native `LoginItem` (lane D).

use crate::model::{IntegrationState, Os};

/// macOS 13+ SMAppService status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacStatus {
    /// Registered and approved.
    Enabled,
    /// Registered; the user has not approved or switched it off.
    RequiresApproval,
    /// Not registered.
    NotRegistered,
    /// The service was not found.
    NotFound,
}

/// What the OS reports about the login item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoginSettings {
    /// The entry exists.
    pub open_at_login: bool,
    /// macOS 13+: the service status.
    pub status: Option<MacStatus>,
    /// Windows: the executable will start at login.
    pub executable_will_launch: Option<bool>,
    /// Windows: the approval flag of each entry.
    pub launch_items: Vec<bool>,
}

/// The app's login item state from the OS answer.
pub fn login_item_state(item: &LoginSettings, os: Os) -> IntegrationState {
    // macOS 13+: the service status is authoritative (the entry flag is false while it waits for approval).
    if let (Os::Macos, Some(status)) = (os, item.status) {
        // One state per status.
        return match status {
            MacStatus::Enabled => IntegrationState::Enabled,
            // The user switched ShareX off in System Settings.
            MacStatus::RequiresApproval => IntegrationState::DisabledByUser,
            // Plain off.
            MacStatus::NotRegistered | MacStatus::NotFound => IntegrationState::Disabled,
        };
    }
    // Windows and older macOS: the entry exists and runs.
    if item.open_at_login || item.executable_will_launch == Some(true) {
        return IntegrationState::Enabled;
    }
    // An entry the user disabled in Task Manager / Settings is "disabled by user".
    if item.launch_items.iter().any(|enabled| !enabled) {
        IntegrationState::DisabledByUser
    } else {
        IntegrationState::Disabled
    }
}

/// Whether the OS login item started this launch (macOS only; review PS-09 b). macOS passes no login arguments, so the
/// `-silent` the item is registered with never reaches the app; Windows and Linux put `-silent` on the command line.
pub fn launched_at_login(was_opened_at_login: Option<bool>, os: Os) -> bool {
    os == Os::Macos && was_opened_at_login == Some(true)
}
