//! The `settings` feature: load, save, backups, `.sxb`, reset and the install import (architect §5.5, plan R4-01 and
//! R4-02).
//!
//! Original: `SettingManager.cs`, `ApplicationConfig.cs`. Ported from: `$TS packages/core/src/services/
//! {settings-service,backup-service,import-service}.ts`. No UI here: the page model of the settings window is a later
//! card. The libraries (`sx-config`, `sx-zip-safe`) own the rules; this feature owns the files, the secret store and
//! the shared views.

mod archive;
mod cleanup;
pub mod commands;
pub mod flows;
mod install_import;
pub mod state;
pub mod store;
#[cfg(feature = "ui")]
pub mod ui;

/// The English catalog of the feature (commands, messages and the settings window).
pub const SETTINGS_EN: &str = include_str!("../i18n/en.ftl");

pub use install_import::INTEGRATIONS_TO_REAPPLY;
pub use state::{
    LegacySecretDecryptor, SecretsCipher, SettingsDeps, SettingsDocs, SettingsEnv, SettingsState,
};

use std::sync::Arc;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_contracts::shared::uploaders_config_view::UploadersConfigView;
use sx_contracts::shared::uploaders_document::UploadersDocument;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};

/// The feature. Holds what its commands need (the kernel's job environment does not carry the platform yet).
pub struct Settings {
    deps: Arc<SettingsDeps>,
}

impl Settings {
    /// Settings on the given dependencies.
    pub fn new(deps: SettingsDeps) -> Self {
        Self { deps: Arc::new(deps) }
    }
}

impl Feature for Settings {
    fn id(&self) -> &'static str {
        "settings"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The deps first: commands read them from this slice.
        ins.slice(false, SettingsEnv(Arc::clone(&self.deps)))?;
        // The documents (never inspected) and the state the settings UI shows.
        ins.slice(false, SettingsDocs::default())?;
        ins.slice(true, SettingsState::default())?;
        // The views other features read.
        ins.slice(true, AppConfigView::default())?;
        ins.slice(true, UploadersConfigView::default())?;
        // The document as text for the upload feature (serialises its revision only).
        ins.slice(true, UploadersDocument::default())?;
        // The dialog flows of the settings window (backup dialogs, import wizard).
        ins.slice(true, flows::BackupFlow::default())?;
        ins.slice(true, flows::ImportFlow::default())?;
        commands::install(ins)?;
        flows::install(ins)
    }
}
