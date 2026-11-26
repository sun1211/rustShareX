//! `Integration`: file associations, shell verbs, Send To, run at login, native messaging (architect §7.11).
//!
//! Original: `ShellContextMenu`, `ShortcutHelpers`, `StartupManagerBase` in `ShareX.HelpersLib`.

use crate::error::PlatformResult;

/// An OS integration that can be switched on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IntegrationKind {
    /// Start with the user session.
    RunAtLogin,
    /// "Upload with ShareX" and friends in the file manager menu.
    ShellVerbs,
    /// An entry in the Send To menu.
    SendTo,
    /// File type associations (.sxcu, .sxie).
    FileAssociations,
    /// The browser native-messaging manifest.
    NativeMessaging,
}

/// Registers and removes OS integrations.
pub trait Integration: Send + Sync {
    /// Turns an integration on or off; doing it twice is not an error.
    fn set_enabled(&self, kind: IntegrationKind, enabled: bool) -> PlatformResult<()>;
    /// Whether the integration is currently registered with the OS.
    fn is_enabled(&self, kind: IntegrationKind) -> PlatformResult<bool>;
}
