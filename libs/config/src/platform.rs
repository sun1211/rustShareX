//! The OS family that a path or default-list rule is evaluated for.

/// The target OS of a rule (not the OS the code runs on: the rules are pure and tested for every OS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Windows: backslash paths, drive letters, the original's PrtSc defaults.
    Windows,
    /// macOS: slash paths, the X6 Ctrl+Option defaults.
    Macos,
    /// Linux: slash paths, the original's PrtSc defaults.
    Linux,
}
