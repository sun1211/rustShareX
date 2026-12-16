//! What the settings dialogs ask of the operating system: the native file and folder pickers, the browser for a store page, and the
//! list of OS integrations.

use std::sync::Arc;
use sx_feature_integration::{IntegrationId, IntegrationService, IntegrationState as ServiceState};
use sx_feature_settings::ui::editors::{IntegrationList, IntegrationRow, IntegrationState};
use sx_feature_settings::ui::windows::{Pick, SettingsHost};
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::integration::{Integration, IntegrationKind};
use sx_platform::launcher::Launcher;

/// The pickers and the launcher of the platform bundle.
pub struct NativeSettingsHost {
    dialogs: Arc<dyn Dialogs>,
    launcher: Arc<dyn Launcher>,
}

impl NativeSettingsHost {
    /// A host over the platform's dialogs and launcher.
    pub fn new(dialogs: Arc<dyn Dialogs>, launcher: Arc<dyn Launcher>) -> Self {
        Self { dialogs, launcher }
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

    fn open_url(&self, url: &str) {
        // A launcher failure has nowhere to be shown
        let _ = self.launcher.open_url(url);
    }

    fn open_path(&self, path: &str) {
        // A folder that cannot be opened (gone, no file manager) has nowhere to be shown either
        let _ = self.launcher.open_path(std::path::Path::new(path));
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

/// The row id the settings window uses for an integration of the service (the text keys `set-int-<id>` follow it).
fn get_row_id(id: IntegrationId) -> &'static str {
    // One id per integration of the `$TS` table
    match id {
        IntegrationId::Startup => "startup",
        IntegrationId::ShellUpload => "shell-upload",
        IntegrationId::ShellEdit => "shell-edit",
        IntegrationId::SendTo => "send-to",
        IntegrationId::FileTypeSxcu => "file-type-sxcu",
        IntegrationId::FileTypeSxie => "file-type-sxie",
        IntegrationId::Chrome => "chrome",
        IntegrationId::Firefox => "firefox",
    }
}

/// The integration a row id of the settings window stands for.
fn get_service_id(row: &str) -> Option<IntegrationId> {
    // The ids of the table; anything else is not an integration
    [
        IntegrationId::Startup,
        IntegrationId::ShellUpload,
        IntegrationId::ShellEdit,
        IntegrationId::SendTo,
        IntegrationId::FileTypeSxcu,
        IntegrationId::FileTypeSxie,
        IntegrationId::Chrome,
        IntegrationId::Firefox,
    ]
    .into_iter()
    .find(|id| get_row_id(*id) == row)
}

/// The state the settings window shows for a state of the service.
fn get_shown_state(state: ServiceState) -> IntegrationState {
    // The two enums list the same six states
    match state {
        ServiceState::Enabled => IntegrationState::Enabled,
        ServiceState::Disabled => IntegrationState::Disabled,
        ServiceState::DisabledByUser => IntegrationState::DisabledByUser,
        ServiceState::EnabledByPolicy => IntegrationState::EnabledByPolicy,
        ServiceState::DisabledByPolicy => IntegrationState::DisabledByPolicy,
        ServiceState::Unsupported => IntegrationState::Unsupported,
    }
}

/// The integrations of the running OS (`$TS` `integration-service.ts`) as the settings page's list.
pub struct ServiceIntegrations {
    service: Arc<IntegrationService>,
}

impl ServiceIntegrations {
    /// A list over the integration service.
    pub fn new(service: Arc<IntegrationService>) -> Self {
        Self { service }
    }
}

impl IntegrationList for ServiceIntegrations {
    fn rows(&self) -> Vec<IntegrationRow> {
        // The service lists the rows this OS has, in the order of the page
        self.service
            .list()
            .into_iter()
            .map(|status| IntegrationRow {
                id: get_row_id(status.id).to_owned(),
                state: get_shown_state(status.state),
                on: status.on,
                toggleable: status.toggleable,
            })
            .collect()
    }

    fn set(&self, id: &str, on: bool) -> Result<(), String> {
        // An unknown row id is no integration
        let id = get_service_id(id).ok_or_else(|| format!("unknown integration {id}"))?;
        // The service says why when the OS or a policy refuses
        self.service.set(id, on).map(|_| ())
    }
}
