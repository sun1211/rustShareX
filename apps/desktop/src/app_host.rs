//! The host of the About, start screen and debug log windows (S-SHELL-05..07): the OS and store facts they show.
//!
//! Original: `AboutForm`, `StartupSettings` and `DebugForm` read these straight from the process. Ported from:
//! `$TS apps/desktop/src/main/host-impls.ts` (`appInfo`, `openUrl`, `openLogFile`, `openStartupFolder`) and
//! `apps/desktop/src/main/index.ts` (`uploadDebugLog`).

use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_settings::state::SettingsDocs;
use sx_feature_update::state::{Probe, UpdateState};
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_kernel::{CommandRequest, ReadView};
use sx_platform::integration::{Integration, IntegrationKind};
use sx_platform::launcher::Launcher;
use sx_shell::host::{AboutLink, AppHost, AppInfo, HostOs, StartupState};

/// The build's commit, set by the release pipeline; a local build says so.
const COMMIT: &str = match option_env!("SHAREX_COMMIT") {
    Some(commit) => commit,
    None => "dev",
};

/// What the windows need from the app.
pub struct DesktopHost {
    launcher: Arc<dyn Launcher>,
    integration: Arc<dyn Integration>,
    personal: PathBuf,
    /// Where the confirmed log upload goes: the kernel's inbox, as a command like any other UI request.
    inbox: InboxSender,
}

impl DesktopHost {
    /// The host over the platform services; `personal` holds the `Logs` folder and `inbox` reaches the kernel.
    pub fn new(
        launcher: Arc<dyn Launcher>,
        integration: Arc<dyn Integration>,
        personal: PathBuf,
        inbox: InboxSender,
    ) -> Self {
        Self {
            launcher,
            integration,
            personal,
            inbox,
        }
    }
}

/// The address a link opens.
pub fn link_url(link: AboutLink) -> &'static str {
    // One address per link
    match link {
        AboutLink::Website => "https://getsharex.com",
        AboutLink::Github => "https://github.com/ShareX/ShareX",
        AboutLink::Changelog => "https://getsharex.com/changelog",
        AboutLink::Privacy => "https://getsharex.com/privacy-policy",
        AboutLink::Donate => "https://getsharex.com/donate",
        AboutLink::X => "https://x.com/ShareX",
        AboutLink::Discord => "https://discord.gg/ShareX",
        AboutLink::Reddit => "https://www.reddit.com/r/ShareX",
        AboutLink::Jaex => "https://github.com/Jaex",
        AboutLink::McoreD => "https://github.com/McoreD",
    }
}

/// The address a menu link opens (the macOS Help menu and the links of the main window's menu).
pub fn external_url(link: sx_menu_model::ExternalLink) -> &'static str {
    use sx_menu_model::ExternalLink;
    // One address per link; the ones the About window also has share its table
    match link {
        ExternalLink::Website => link_url(AboutLink::Website),
        ExternalLink::Github => link_url(AboutLink::Github),
        ExternalLink::Changelog => link_url(AboutLink::Changelog),
        ExternalLink::Privacy => link_url(AboutLink::Privacy),
        ExternalLink::Donate => link_url(AboutLink::Donate),
        ExternalLink::X => link_url(AboutLink::X),
        ExternalLink::Discord => link_url(AboutLink::Discord),
        ExternalLink::Reddit => link_url(AboutLink::Reddit),
        ExternalLink::Jaex => link_url(AboutLink::Jaex),
        ExternalLink::Mcored => link_url(AboutLink::McoreD),
        // The old name of X
        ExternalLink::Twitter => "https://twitter.com/ShareX",
        ExternalLink::Docs => "https://getsharex.com/docs",
        ExternalLink::Issues => "https://github.com/ShareX/ShareX/issues",
    }
}

/// The value at a dotted document path; only the member found is converted, never the whole document.
fn at_path(root: &sx_sharex_json::Value, path: &str) -> Option<Value> {
    let mut node = root;
    // Walk one key per segment; a missing key, or a node that is no object, ends the lookup
    for key in path.split('.') {
        node = node.as_object()?.get(key)?;
    }
    serde_json::to_value(node).ok()
}

impl AppHost for DesktopHost {
    fn info(&self) -> AppInfo {
        // The OS family and the CPU architecture of this build
        let os = match std::env::consts::OS {
            "windows" => HostOs::Windows,
            "macos" => HostOs::MacOs,
            _ => HostOs::Linux,
        };
        AppInfo {
            version: crate::compose::VERSION.to_owned(),
            commit: COMMIT.to_owned(),
            os,
            arch: std::env::consts::ARCH.to_owned(),
        }
    }

    fn update_status(&self, view: &ReadView) -> Option<&'static str> {
        // No probe yet means the check is still running
        let probe = view.get::<UpdateState>()?.probe?;
        // One status word per probe result
        Some(match probe {
            Probe::Available => "update-available",
            Probe::UpToDate => "up-to-date",
            Probe::Failed => "failed",
            Probe::Disabled => "disabled",
        })
    }

    fn setting(&self, view: &ReadView, path: &str) -> Option<Value> {
        let docs = view.get::<SettingsDocs>()?;
        // The document is the sharex-json value; plain JSON is what the windows read
        at_path(&docs.application, path)
    }

    fn startup(&self) -> StartupState {
        // The OS answers on or off; an error is shown as unknown
        match self.integration.is_enabled(IntegrationKind::RunAtLogin) {
            Ok(true) => StartupState::Enabled,
            Ok(false) => StartupState::Disabled,
            Err(_) => StartupState::Unknown,
        }
    }

    fn set_startup(&self, on: bool) {
        // A refusal leaves the switch as the OS reports it on the next frame
        let _ = self.integration.set_enabled(IntegrationKind::RunAtLogin, on);
    }

    fn open_link(&self, link: AboutLink) {
        // A launcher failure has nowhere to be shown
        let _ = self.launcher.open_url(link_url(link));
    }

    fn open_log_file(&self) {
        let folder = self.personal.join("Logs");
        // The month's log file is what opens (`$TS` `openLogFile` launches the log file itself)
        let file = folder.join(crate::logging::current_log_name());
        // Before the first line of the month there is no file: the folder is the nearest thing to open
        if self.launcher.open_path(&file).is_err() {
            let _ = self.launcher.open_path(&folder);
        }
    }

    fn open_app_folder(&self) {
        // The folder of the executable is shown, the executable itself selected
        if let Ok(exe) = std::env::current_exe() {
            let _ = self.launcher.reveal(&exe);
        }
    }

    fn upload_log(&self, text: &str) {
        // Ported: $TS UploadTasks.uploadText: empty text creates no task (the text job would open the text window)
        if text.is_empty() {
            return;
        }
        // Ported: $TS uploadDebugLog = uploadTasks.uploadText(text). `tasks.job_text` with a text starts the text
        // task over the task settings (text destination, after-upload tasks), as the text window's answer does
        self.inbox.post(InboxItem {
            request: CommandRequest {
                id: "tasks.job_text".into(),
                params: serde_json::json!({ "file": text }),
            },
            origin: Origin::Ui,
            stamp: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dotted path reads nested keys; a missing key is `None`.
    #[test]
    fn a_dotted_path_reads_nested_keys() {
        let root =
            sx_sharex_json::to_value(&serde_json::json!({ "ThemeOptions": { "Theme": "Dark" } })).unwrap();
        assert_eq!(at_path(&root, "ThemeOptions.Theme"), Some(Value::from("Dark")));
        assert_eq!(at_path(&root, "ThemeOptions.Missing"), None);
        // A path through a value that is no object ends the lookup too
        assert_eq!(at_path(&root, "ThemeOptions.Theme.Deeper"), None);
    }
}
