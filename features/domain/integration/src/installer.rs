//! Installer tasks and uninstall cleanup: what the installers decide, apart from the packaging itself.
//!
//! Original: `ShareX-setup.iss` ([Tasks], `IsUpdating`, `IsNoRun`, `uninsdeletekey`). Ported from:
//! `$TS apps/desktop/build/installer.nsh` (plan P7-20, flow 03 §5, 18 §6).

use crate::registry::{root_keys, windows_keys};

/// A task of the original setup wizard, in the original order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstallerTask {
    /// A desktop shortcut.
    DesktopShortcut,
    /// "Upload with ShareX" in the file manager menu.
    ContextMenu,
    /// A Send To shortcut.
    SendTo,
    /// Run when the system starts.
    Startup,
    /// Browser extension support.
    BrowserSupport,
    /// "Disable Print Screen key for Snipping Tool".
    DisablePrintScreenKey,
}

/// The installer's command-line switches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InstallerFlags {
    /// `/UPDATE`: an update over an existing install.
    pub update: bool,
    /// `/NORUN`: do not start the app afterwards.
    pub no_run: bool,
}

/// What the installer does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallPlan {
    /// The tasks to run, in the original order.
    pub tasks: Vec<InstallerTask>,
    /// Start the app after the install.
    pub launch_after: bool,
}

/// Reads `/UPDATE` and `/NORUN` (Inno's `CmdLineParamExists` ignores the case).
pub fn parse_installer_flags(args: &[String]) -> InstallerFlags {
    let has = |flag: &str| args.iter().any(|a| a.eq_ignore_ascii_case(flag));
    InstallerFlags {
        update: has("/UPDATE"),
        no_run: has("/NORUN"),
    }
}

/// The tasks to run for the user's `selected` ones.
pub fn installer_plan(
    selected: &[InstallerTask],
    desktop_icon_exists: bool,
    flags: InstallerFlags,
) -> InstallPlan {
    // An update keeps what the user chose before: no task runs (`Check: not IsUpdating`).
    let tasks = if flags.update {
        Vec::new()
    } else {
        let mut tasks: Vec<InstallerTask> = selected
            .iter()
            .copied()
            // The desktop shortcut is not offered again when it exists.
            .filter(|t| !(*t == InstallerTask::DesktopShortcut && desktop_icon_exists))
            .collect();
        // The original order, whatever order the user clicked in.
        tasks.sort();
        tasks.dedup();
        tasks
    };
    InstallPlan {
        tasks,
        launch_after: !flags.no_run,
    }
}

/// What the uninstaller removes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallCleanup {
    /// Registry keys, deleted with everything below.
    pub registry_keys: Vec<String>,
    /// `(key, value name)` pairs to delete.
    pub registry_values: Vec<(String, String)>,
    /// Files, with `%APPDATA%` for the roaming folder.
    pub files: Vec<String>,
}

/// Everything the app and its installer can register on Windows, to be removed on uninstall.
pub fn uninstall_cleanup() -> UninstallCleanup {
    let mut registry_keys: Vec<String> = Vec::new();
    // Every root key of every integration (shell verbs, file types, browser hosts).
    for keys in windows_keys("", "", "").values() {
        registry_keys.extend(root_keys(keys));
    }
    registry_keys.sort();
    UninstallCleanup {
        registry_keys,
        registry_values: vec![
            // Give the Print Screen key back to the Snipping Tool.
            (
                "HKCU\\Control Panel\\Keyboard".to_owned(),
                "PrintScreenKeyForSnippingEnabled".to_owned(),
            ),
            // Run at login.
            (
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_owned(),
                "ShareX".to_owned(),
            ),
        ],
        files: vec!["%APPDATA%\\Microsoft\\Windows\\SendTo\\ShareX.lnk".to_owned()],
    }
}
