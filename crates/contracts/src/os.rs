//! Operating systems and versions the app distinguishes.
//!
//! Original: none. Ported from: the `$TS` platform ids.

use serde::{Deserialize, Serialize};

/// A supported desktop OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    /// Windows 10/11.
    Windows,
    /// macOS 13+.
    Macos,
    /// Linux (X11 or Wayland).
    Linux,
}

/// An OS version as reported by the platform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OsVersion {
    /// Major version.
    pub major: u32,
    /// Minor version.
    pub minor: u32,
    /// Patch or build number.
    pub patch: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_major_then_minor_then_patch() {
        assert!(
            OsVersion {
                major: 14,
                minor: 0,
                patch: 0
            } > OsVersion {
                major: 13,
                minor: 9,
                patch: 9
            }
        );
        assert_eq!(serde_json::to_string(&Os::Macos).unwrap(), "\"macos\"");
    }
}
