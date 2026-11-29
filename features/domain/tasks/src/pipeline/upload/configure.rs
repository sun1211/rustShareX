//! Setting the upload step: the command that replaces its settings and the follow-up of the destinations chosen in the
//! settings documents.
//!
//! Original: `TaskSettings` upload members of `WorkerTask`. Ported from: `$TS` `upload-tasks-service.ts` settings reads.

use super::UploadSettings;
use crate::commands::meta_ui;
use crate::state::{TasksDeps, TasksEnv};
use serde::{Deserialize, Serialize};
use std::sync::PoisonError;
use sx_contracts::shared::uploaders_config_view::UploadersConfigView;
use sx_kernel::{Command, CommandError, Ctx, ReadView};

/// The upload settings that can be set by command; absent members keep the current value.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UploadSettingsPatch {
    /// Image destination name.
    pub image_destination: Option<String>,
    /// Text destination name.
    pub text_destination: Option<String>,
    /// File destination behind "File uploader" for images.
    pub image_file_destination: Option<String>,
    /// File destination behind "File uploader" for text.
    pub text_file_destination: Option<String>,
    /// File destination name.
    pub file_destination: Option<String>,
    /// `DisableUpload`.
    pub disable_upload: Option<bool>,
    /// `MaxUploadFailRetry`.
    pub max_upload_fail_retry: Option<i64>,
    /// The pause between attempts in milliseconds.
    pub retry_pause_ms: Option<u64>,
    /// `AfterUploadTasks` bits.
    pub after_upload: Option<u32>,
    /// `ResultForceHTTPS`.
    pub result_force_https: Option<bool>,
    /// The URL shortener destination name.
    pub shortener_destination: Option<String>,
    /// The URL sharing destination name.
    pub sharing_destination: Option<String>,
    /// `ClipboardContentFormat`.
    pub clipboard_content_format: Option<String>,
    /// `OpenURLFormat`.
    pub open_url_format: Option<String>,
}

impl UploadSettingsPatch {
    /// The settings with every given member replaced.
    pub fn apply(self, mut s: UploadSettings) -> UploadSettings {
        // Only the members the caller gave are touched
        // Every other setting keeps its current value
        // Each given member replaces its setting
        if let Some(v) = self.image_destination {
            s.destinations.image_destination = v;
        }
        // Text destination
        if let Some(v) = self.text_destination {
            s.destinations.text_destination = v;
        }
        // Image file destination
        if let Some(v) = self.image_file_destination {
            s.destinations.image_file_destination = v;
        }
        // Text file destination
        if let Some(v) = self.text_file_destination {
            s.destinations.text_file_destination = v;
        }
        // File destination
        if let Some(v) = self.file_destination {
            s.destinations.file_destination = v;
        }
        // Disable upload
        if let Some(v) = self.disable_upload {
            s.disable_upload = v;
        }
        // Retry count after a failed upload
        if let Some(v) = self.max_upload_fail_retry {
            s.max_upload_fail_retry = v;
        }
        // Pause between retries
        if let Some(v) = self.retry_pause_ms {
            s.retry_pause_ms = Some(v);
        }
        // After-upload tasks
        if let Some(v) = self.after_upload {
            s.after_upload = v;
        }
        // Force https in the result URL
        if let Some(v) = self.result_force_https {
            s.result_force_https = v;
        }
        // URL shortener destination
        if let Some(v) = self.shortener_destination {
            s.shortener_destination = v;
        }
        // Sharing destination
        if let Some(v) = self.sharing_destination {
            s.sharing_destination = v;
        }
        // Clipboard content format
        if let Some(v) = self.clipboard_content_format {
            s.clipboard_content_format = v;
        }
        // Open-URL format
        if let Some(v) = self.open_url_format {
            s.open_url_format = v;
        }
        s
    }
}

/// Patches the upload step's settings.
pub struct ConfigureUpload;

impl Command for ConfigureUpload {
    const ID: &'static str = "tasks.configure_upload";
    type Params = UploadSettingsPatch;
    type Output = ();

    fn metadata() -> sx_kernel::CommandMeta {
        meta_ui("cmd.tasks.configure_upload")
    }

    fn run(ctx: &mut Ctx, p: UploadSettingsPatch) -> Result<(), CommandError> {
        let env = ctx.read::<TasksEnv>()?;
        let up = env
            .0
            .upload
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        // Without a registered upload port there is nothing to set
        let Some(up) = up else {
            return Err(CommandError::InvalidParams(
                "no upload port is registered".to_owned(),
            ));
        };
        up.configure(p.apply(up.settings()));
        Ok(())
    }
}

/// Takes the destinations of the settings documents over into the upload step.
pub fn follow_settings(deps: &TasksDeps, view: &ReadView) {
    let up = deps.upload.lock().unwrap_or_else(PoisonError::into_inner).clone();
    // Without a registered port or a published view there is nothing to follow
    let (Some(up), Some(chosen)) = (up, view.get::<UploadersConfigView>()) else {
        return;
    };
    let name = |d: &Option<sx_contracts::ids::DestinationId>| d.as_ref().map(|d| d.0.clone());
    up.configure(
        UploadSettingsPatch {
            image_destination: name(&chosen.image_destination),
            text_destination: name(&chosen.text_destination),
            file_destination: name(&chosen.file_destination),
            ..UploadSettingsPatch::default()
        }
        .apply(up.settings()),
    );
}
