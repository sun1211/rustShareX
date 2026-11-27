//! What the settings dialogs ask of the operating system: the native file and folder pickers.

use std::sync::Arc;
use sx_feature_settings::ui::editors::{IntegrationList, IntegrationRow, IntegrationState};
use sx_feature_settings::ui::windows::{Pick, SettingsHost};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::integration::{Integration, IntegrationKind};

/// The pickers of the platform bundle.
pub struct NativeSettingsHost {
    dialogs: Arc<dyn Dialogs>,
}

impl NativeSettingsHost {
    /// A host over the platform's dialogs.
    pub fn new(dialogs: Arc<dyn Dialogs>) -> Self {
        Self { dialogs }
    }
}

impl SettingsHost for NativeSettingsHost {
    fn pick(&self, kind: Pick) -> Option<String> {
        // The backup extension is `.sxb`; a folder pick has none
        let options = FileDialogOptions {
            title: String::new(),
            directory: None,
            // A folder pick has no file extension filter
            extensions: if kind == Pick::Folder {
                Vec::new()
            } else {
                vec!["sxb".to_owned()]
            },
            file_name: (kind == Pick::SaveBackup).then(|| "ShareX-backup.sxb".to_owned()),
        };
        // A failed or cancelled dialog is "nothing chosen"
        let chosen = match kind {
            Pick::SaveBackup => self.dialogs.save_file(&options).ok().flatten(),
            Pick::OpenBackup => self
                .dialogs
                .open_files(&options)
                .ok()
                .and_then(|f| f.into_iter().next()),
            Pick::Folder => self.dialogs.pick_folder(&options).ok().flatten(),
        };
        chosen.map(|p| p.to_string_lossy().into_owned())
    }
}

/// The integrations the settings page lists, with the platform kind each switch drives.
const INTEGRATIONS: [(&str, IntegrationKind); 5] = [
    ("startup", IntegrationKind::RunAtLogin),
    ("shell-verbs", IntegrationKind::ShellVerbs),
    ("send-to", IntegrationKind::SendTo),
    ("file-associations", IntegrationKind::FileAssociations),
    ("native-messaging", IntegrationKind::NativeMessaging),
];

/// The OS integrations of the platform bundle as the settings page's list.
pub struct PlatformIntegrations {
    integration: Arc<dyn Integration>,
}

impl PlatformIntegrations {
    /// A list over the platform's integration service.
    pub fn new(integration: Arc<dyn Integration>) -> Self {
        Self { integration }
    }
}

impl IntegrationList for PlatformIntegrations {
    fn rows(&self) -> Vec<IntegrationRow> {
        INTEGRATIONS
            .iter()
            .map(|(id, kind)| {
                // What the OS says decides the state; the platform trait carries no policy information
                let (state, on) = match self.integration.is_enabled(*kind) {
                    Ok(true) => (IntegrationState::Enabled, true),
                    Ok(false) => (IntegrationState::Disabled, false),
                    Err(_) => (IntegrationState::Unsupported, false),
                };
                IntegrationRow {
                    id: (*id).to_owned(),
                    state,
                    on,
                    toggleable: state != IntegrationState::Unsupported,
                }
            })
            .collect()
    }

    fn set(&self, id: &str, on: bool) -> Result<(), String> {
        // An unknown row id has no platform kind
        let (_, kind) = INTEGRATIONS
            .iter()
            .find(|(row, _)| *row == id)
            .ok_or_else(|| format!("unknown integration {id}"))?;
        self.integration.set_enabled(*kind, on).map_err(|e| e.to_string())
    }
}
