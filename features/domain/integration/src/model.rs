//! The integration ids, their states and the original labels (flow 18 §3-5).
//!
//! Original: `StartupState` plus "unsupported" for integrations the OS does not have. Ported from:
//! `$TS packages/core/src/features/integration/model.ts`.

use serde::{Deserialize, Serialize};

/// One switchable OS integration. The order is the order of the settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IntegrationId {
    /// Start with the user session.
    Startup,
    /// "Upload with ShareX" in the file manager menu.
    ShellUpload,
    /// "Edit with ShareX" in the file manager menu.
    ShellEdit,
    /// The Send To entry.
    SendTo,
    /// `.sxcu` custom uploader files.
    FileTypeSxcu,
    /// `.sxie` image effect files.
    FileTypeSxie,
    /// Chrome / Edge native messaging.
    Chrome,
    /// Firefox native messaging.
    Firefox,
}

/// The state an integration reports (Original: `StartupState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IntegrationState {
    /// On.
    Enabled,
    /// Off.
    Disabled,
    /// Switched off by the user in the OS settings.
    DisabledByUser,
    /// A machine policy forces it on.
    EnabledByPolicy,
    /// A machine policy forces it off.
    DisabledByPolicy,
    /// The OS has no such integration.
    Unsupported,
}

impl IntegrationState {
    /// Whether the settings toggle shows "on".
    pub fn is_on(self) -> bool {
        // Policy-forced on counts as on too.
        matches!(self, Self::Enabled | Self::EnabledByPolicy)
    }

    /// A policy-locked or unsupported integration cannot be toggled.
    pub fn is_toggleable(self) -> bool {
        !matches!(
            self,
            Self::EnabledByPolicy | Self::DisabledByPolicy | Self::Unsupported
        )
    }
}

/// The operating systems with integrations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Os {
    /// Windows.
    Windows,
    /// macOS.
    Macos,
    /// Linux.
    Linux,
}

/// One row of the integration table: the id, the label and the systems that have it.
pub struct IntegrationInfo {
    /// The id.
    pub id: IntegrationId,
    /// English label (the UI translates through its own catalog).
    pub label: &'static str,
    /// The systems that have it.
    pub platforms: &'static [Os],
}

/// Every integration with its label and systems.
pub const INTEGRATIONS: [IntegrationInfo; 8] = [
    IntegrationInfo {
        id: IntegrationId::Startup,
        label: "Start ShareX when the computer starts",
        platforms: &[Os::Windows, Os::Macos, Os::Linux],
    },
    IntegrationInfo {
        id: IntegrationId::ShellUpload,
        label: "Show \u{201c}Upload with ShareX\u{201d} in the file manager context menu",
        platforms: &[Os::Windows],
    },
    IntegrationInfo {
        id: IntegrationId::ShellEdit,
        label: "Show \u{201c}Edit with ShareX\u{201d} in the file manager context menu",
        platforms: &[Os::Windows],
    },
    IntegrationInfo {
        id: IntegrationId::SendTo,
        label: "Show ShareX in the \u{201c}Send to\u{201d} menu",
        platforms: &[Os::Windows],
    },
    IntegrationInfo {
        id: IntegrationId::FileTypeSxcu,
        label: "Open .sxcu custom uploader files with ShareX",
        platforms: &[Os::Windows, Os::Linux],
    },
    IntegrationInfo {
        id: IntegrationId::FileTypeSxie,
        label: "Open .sxie image effect files with ShareX",
        platforms: &[Os::Windows, Os::Linux],
    },
    IntegrationInfo {
        id: IntegrationId::Chrome,
        label: "Enable Chrome extension support",
        platforms: &[Os::Windows, Os::Macos, Os::Linux],
    },
    IntegrationInfo {
        id: IntegrationId::Firefox,
        label: "Enable Firefox addon support",
        platforms: &[Os::Windows, Os::Macos, Os::Linux],
    },
];

/// The Chrome extension id from `host-manifest-chrome.json`.
pub const CHROME_EXTENSION_IDS: [&str; 1] = ["nlkoigbdolhchiicbonbihbphgamnaoc"];
/// The Firefox add-on id from `host-manifest-firefox.json`.
pub const FIREFOX_EXTENSION_IDS: [&str; 1] = ["firefox@getsharex.com"];
/// The run-at-login command line (Original: the Run entry starts with `-silent`).
pub const STARTUP_ARGUMENTS: [&str; 1] = ["-silent"];
