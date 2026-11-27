//! What differs per OS in the shell group: the opener, the sound player and the policy readers, as pure argv builders.
//!
//! Original: `URLHelpers.OpenURL`, `FileHelpers.OpenFolderWithFile` (`explorer /select,`), `SoundPlayer`.
//! Ported from: `$TS packages/node/src/node-process-launcher.ts` and the Electron `shell.*` behaviour (`open -R`,
//! `xdg-open`). A program is always started from an argument vector, never from a shell string (convention §11).
//! All three OS builders compile everywhere, so their argv are unit-tested on any machine; running them needs the OS.

use crate::error::{PlatformError, PlatformResult};
use std::path::{Path, PathBuf};

/// The OS family a builder targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    /// macOS.
    MacOs,
    /// Windows.
    Windows,
    /// Linux and the other desktop Unixes.
    Linux,
}

impl Os {
    /// The OS this binary was built for.
    pub fn current() -> Self {
        // Exactly one of the three branches is compiled in
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

/// A program and its arguments (plus extra environment): what the launcher and the sound player run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Argv {
    /// The program, looked up on `PATH`.
    pub program: String,
    /// The arguments, one per element.
    pub args: Vec<String>,
    /// Extra environment variables of the child.
    pub env: Vec<(String, String)>,
}

impl Argv {
    fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            env: Vec::new(),
        }
    }
}

/// The URL schemes `open_url` hands to the OS. Added (labelled, parity RD6): the original opens any text, but a
/// URL that comes back from an upload server must not start a local program through a custom scheme.
pub const OPENABLE_SCHEMES: [&str; 6] = ["http", "https", "ftp", "ftps", "sftp", "mailto"];

/// Checks that `url` has an allowed scheme and no whitespace or control characters; returns it unchanged.
pub fn validate_url(url: &str) -> PlatformResult<&str> {
    // The scheme is everything before the first colon
    let Some((scheme, rest)) = url.split_once(':') else {
        return Err(PlatformError::Invalid("url has no scheme".to_owned()));
    };
    // A scheme starts with a letter and continues with letters, digits, `+`, `-` or `.`
    let scheme_ok = scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    // A malformed scheme is not a URL at all
    if !scheme_ok {
        // Named by what was wrong, never echoing the text
        return Err(PlatformError::Invalid("url scheme".to_owned()));
    }
    // Whitespace and control characters would split or hide an argument
    if rest.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(PlatformError::Invalid("url".to_owned()));
    }
    // Only web-like schemes are opened
    if !OPENABLE_SCHEMES.iter().any(|s| scheme.eq_ignore_ascii_case(s)) {
        return Err(PlatformError::Invalid(format!(
            "url scheme {scheme:?} is not opened"
        )));
    }
    Ok(url)
}

/// `path` as one argument that cannot be read as an option: a leading `-` gets a `./` in front.
fn path_arg(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    // `open -x` and `xdg-open -x` would treat the name as a flag
    if text.starts_with('-') {
        format!("./{text}")
    } else {
        text
    }
}

/// Opens a validated URL or an existing path with the default application.
pub fn open_target(os: Os, target: &str) -> Argv {
    match os {
        Os::MacOs => Argv::new("open", &[target]),
        // `rundll32` opens URLs and files without `cmd /c start` (no shell, no `&` injection)
        Os::Windows => Argv::new("rundll32.exe", &["url.dll,FileProtocolHandler", target]),
        Os::Linux => Argv::new("xdg-open", &[target]),
    }
}

/// Opens `path` with its default application.
pub fn open_path(os: Os, path: &Path) -> Argv {
    open_target(os, &path_arg(path))
}

/// Shows `path` in the file manager, selected where the OS can.
pub fn reveal(os: Os, path: &Path) -> Argv {
    // Each OS has its own way to show a file in its file manager
    match os {
        Os::MacOs => Argv::new("open", &["-R", &path_arg(path)]),
        Os::Windows => Argv::new("explorer.exe", &[&format!("/select,{}", path.display())]),
        // No portable "select" on Linux: open the containing folder
        Os::Linux => {
            let folder: PathBuf = path
                .parent()
                .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
            Argv::new("xdg-open", &[&path_arg(&folder)])
        }
    }
}

/// Plays the audio file `file` to the end.
pub fn play_file(os: Os, file: &Path) -> Argv {
    match os {
        Os::MacOs => Argv::new("afplay", &[&path_arg(file)]),
        // The path travels in the environment so no quoting rule of PowerShell applies to it
        Os::Windows => Argv {
            program: "powershell.exe".to_owned(),
            args: ["-NoProfile", "-NonInteractive", "-Command"]
                .iter()
                .map(|a| (*a).to_owned())
                .chain(["(New-Object System.Media.SoundPlayer $env:SX_SOUND_FILE).PlaySync()".to_owned()])
                .collect(),
            env: vec![("SX_SOUND_FILE".to_owned(), file.to_string_lossy().into_owned())],
        },
        Os::Linux => Argv::new("paplay", &[&path_arg(file)]),
    }
}
