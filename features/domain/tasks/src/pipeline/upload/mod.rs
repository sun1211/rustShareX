//! The upload step and the after-upload steps (plan R7-05): destination choice, the upload policies, retries and
//! the URL rewrites, shorten, share, copy, open and QR that follow. The destinations themselves are behind
//! [`UploadPort`], which the upload feature implements over the uploaders library.
//!
//! Original: `WorkerTask.DoUploadJob/DoUpload/ShortenURL/ShareURL/DoAfterUploadJobs`. Ported from:
//! `$TS packages/core/src/services/upload-service.ts`, `upload-tasks-service.ts`.

mod after;
mod configure;
mod document;
mod step;

pub use configure::{ConfigureUpload, UploadSettingsPatch, follow_settings};
pub use document::{follow_document, overlay_task_settings, overlay_upload_settings};

use crate::pipeline::store::Pipeline;
use crate::registry::{RegistryError, StepRegistry};
use std::sync::{Arc, PoisonError, RwLock};
use sx_contracts::cancel::Cancel;
use sx_contracts::ids::TaskId;
use sx_pipeline_plan::{
    DataType, DestinationChoices, FILE_UPLOADER, UploadServiceChoice, UploaderFilterRule,
    select_upload_service,
};

/// Why one upload attempt gave no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadError {
    /// The destination does not exist or lacks its settings; the destination settings are asked to open.
    NotConfigured,
    /// The upload was stopped.
    Cancelled,
}

/// What one upload (or shorten, or share) attempt returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    /// The link of the upload.
    pub url: Option<String>,
    /// The thumbnail link.
    pub thumbnail_url: Option<String>,
    /// The deletion link.
    pub deletion_url: Option<String>,
    /// The raw response text.
    pub response: Option<String>,
    /// The HTTP status of the response (`$TS` `responseInfo.statusCode`).
    pub response_status: Option<u16>,
    /// The URL the response came from.
    pub response_url: Option<String>,
    /// The headers of the response in order.
    pub response_headers: Vec<(String, String)>,
    /// Error texts; an attempt without any worked.
    pub errors: Vec<String>,
    /// Whether the destination promises a link (`IsURLExpected`); email, a Dropbox without sharing and the like do not.
    pub url_expected: bool,
}

impl Default for Attempt {
    /// An empty attempt that expects a link, like a fresh `UploadResult` (`$TS createUploadResult`: `isUrlExpected: true`).
    fn default() -> Self {
        Self {
            url: None,
            thumbnail_url: None,
            deletion_url: None,
            response: None,
            response_status: None,
            response_url: None,
            response_headers: Vec::new(),
            errors: Vec::new(),
            url_expected: true,
        }
    }
}

impl Attempt {
    /// Whether the attempt failed (Original: `UploadResult.IsError`; `$TS isResultError`): errors were collected and either no
    /// link is expected or none came back. Errors beside a link (Imgur keeps its first refusal after its own token refresh
    /// and retry) are warnings, not a failure.
    pub fn is_error(&self) -> bool {
        // No error at all: the attempt worked
        if self.errors.is_empty() {
            return false;
        }
        // Errors with a link are forgiven when a link was promised
        !self.url_expected || self.url.as_deref().is_none_or(str::is_empty)
    }
}

/// One upload as the destination receives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadRequest {
    /// The task that uploads.
    pub task: TaskId,
    /// The destination id, `kind:Name`.
    pub destination: String,
    /// The cleaned file name.
    pub file_name: String,
    /// `image`, `text` or `file`.
    pub data_type: String,
    /// The bytes.
    pub data: Vec<u8>,
    /// The workflow's FTP account, when it overrides.
    pub ftp_index: Option<i64>,
    /// The workflow's custom uploader, when it overrides.
    pub custom_uploader_index: Option<i64>,
}

/// One destination the before-upload window offers.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// The destination id, `kind:Name`.
    pub id: String,
    /// The host's name.
    pub host: String,
    /// The custom uploader's name, when the destination is the custom uploader.
    pub custom_name: Option<String>,
}

/// The destinations and the windows around them, owned by the upload feature.
pub trait UploadPort: Send + Sync {
    /// Whether this destination id exists (an uploader filter naming an unknown one is skipped).
    fn is_known(&self, _id: &str) -> bool {
        true
    }
    /// One upload attempt. `cancel` is the task's stop token: once it is set the request in flight ends at once with
    /// [`UploadError::Cancelled`] (the host is not waited for).
    fn upload(&self, request: &UploadRequest, cancel: &dyn Cancel) -> Result<Attempt, UploadError>;
    /// Shortens a URL at the destination; `cancel` stops it like an upload.
    fn shorten(&self, url: &str, destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError>;
    /// Shares a URL at the destination; `cancel` stops it like an upload.
    fn share(&self, url: &str, destination: &str, cancel: &dyn Cancel) -> Result<Attempt, UploadError>;
    /// The destinations the before-upload window offers for this data type.
    fn offered(&self, _data_type: &str) -> Vec<String> {
        Vec::new()
    }
    /// The destinations the before-upload window lists for this data type, with their names (`custom_index`: the custom uploader
    /// a task overrides with). Without an answer of its own a port names each offered destination by the text after its kind.
    fn choices(&self, data_type: &str, _custom_index: Option<i64>) -> Vec<Choice> {
        self.offered(data_type)
            .into_iter()
            .map(|id| Choice {
                host: id
                    .split_once(':')
                    .map_or(id.as_str(), |(_, name)| name)
                    .to_owned(),
                id,
                custom_name: None,
            })
            .collect()
    }
    /// Opens the destination settings at a destination.
    fn open_settings(&self, _id: &str) {}
    /// Shows the QR code window.
    fn show_qr(&self, _text: &str) {}
    /// [`Self::upload`] that also tells `early` the link as soon as the destination knows it, before the upload ends
    /// (`EarlyCopyURL`). A port whose destinations have no early link just uploads.
    fn upload_early(
        &self,
        request: &UploadRequest,
        cancel: &dyn Cancel,
        _early: &dyn Fn(&str),
    ) -> Result<Attempt, UploadError> {
        self.upload(request, cancel)
    }
    /// Downloads a URL for the URL upload: the file name and the bytes, or the reason it failed.
    fn download(&self, _url: &str) -> Result<(String, Vec<u8>), String> {
        Err("Downloading is not available.".to_owned())
    }
}

/// The settings the upload steps read (names follow the original's settings).
#[derive(Clone, Debug, PartialEq)]
pub struct UploadSettings {
    /// Image, text and file destinations.
    pub destinations: DestinationChoices,
    /// `UploaderFilters`.
    pub filters: Vec<UploaderFilterRule>,
    /// System policy `DisableUpload`.
    pub policy_disable_upload: bool,
    /// `DisableUpload` of the application settings.
    pub disable_upload: bool,
    /// `MaxUploadFailRetry`.
    pub max_upload_fail_retry: i64,
    /// The pause between attempts; `None` is the original's one second.
    pub retry_pause_ms: Option<u64>,
    /// `ShowLargeFileSizeWarning` (MB or MiB); 0 is off.
    pub show_large_file_size_warning: f64,
    /// `ShowMultiUploadWarning`: more than ten files ask first (S-PIPE-06).
    pub show_multi_upload_warning: bool,
    /// `BinaryUnits`.
    pub binary_units: bool,
    /// `FileUploadReplaceProblematicCharacters`.
    pub replace_problematic: bool,
    /// The after-upload flags (`AfterUploadTasks` bits).
    pub after_upload: u32,
    /// `URLRegexReplace`.
    pub url_regex_replace: bool,
    /// `URLRegexReplacePattern`.
    pub url_regex_replace_pattern: String,
    /// `URLRegexReplaceReplacement`.
    pub url_regex_replace_replacement: String,
    /// `ResultForceHTTPS`.
    pub result_force_https: bool,
    /// `AutoShortenURLLength`; 0 is off.
    pub auto_shorten_url_length: usize,
    /// The URL shortener destination name.
    pub shortener_destination: String,
    /// The URL sharing service destination name.
    pub sharing_destination: String,
    /// `OverrideCustomUploader`.
    pub override_custom_uploader: bool,
    /// `CustomUploaderIndex`.
    pub custom_uploader_index: i64,
    /// `OverrideFTP`.
    pub override_ftp: bool,
    /// `FTPIndex`.
    pub ftp_index: i64,
    /// `ShowBeforeUploadWindow`.
    pub show_before_upload_window: bool,
    /// The clipboard format (upload-info tokens); empty copies the URL.
    pub clipboard_content_format: String,
    /// The open format; empty opens the URL.
    pub open_url_format: String,
    /// `AdvancedSettings.ImageExtensions`: the extensions that make a file an image (any case, with or without the dot).
    pub image_extensions: Vec<String>,
    /// `AdvancedSettings.TextExtensions`: the extensions that make a file text.
    pub text_extensions: Vec<String>,
    /// `FileUploadUseNamePattern`: a file uploads under a name from the name pattern, with its own extension.
    pub use_name_pattern: bool,
    /// `NameFormatPattern`: the pattern `use_name_pattern` names the upload with.
    pub name_pattern: String,
    /// `EarlyCopyURL`: the link goes to the clipboard as soon as the destination knows it (with the copy-URL flag).
    pub early_copy_url: bool,
    /// `FileUploadDefaultDirectory`: the folder the file picker of the `FileUpload` job starts in; empty is the dialog's own.
    pub file_dialog_folder: String,
    /// `ShowClipboardContentViewer`: the Upload menu's clipboard entry asks first (the original's default is on).
    pub show_clipboard_viewer: bool,
    /// `ClipboardContentFormats`: the user's formats (description, format) the after-upload window lists as Custom rows.
    pub clipboard_formats: Vec<(String, String)>,
    /// `AutoCloseAfterUploadForm`: the after-upload window closes by itself a minute after it opened.
    pub auto_close_after_upload_form: bool,
}

impl Default for UploadSettings {
    fn default() -> Self {
        Self {
            destinations: DestinationChoices {
                image_destination: String::new(),
                text_destination: String::new(),
                image_file_destination: String::new(),
                text_file_destination: String::new(),
                file_destination: String::new(),
            },
            filters: Vec::new(),
            policy_disable_upload: false,
            disable_upload: false,
            max_upload_fail_retry: 1,
            retry_pause_ms: None,
            show_large_file_size_warning: 0.0,
            show_multi_upload_warning: true,
            binary_units: false,
            replace_problematic: false,
            after_upload: 0,
            url_regex_replace: false,
            url_regex_replace_pattern: String::new(),
            url_regex_replace_replacement: String::new(),
            result_force_https: false,
            auto_shorten_url_length: 0,
            shortener_destination: "BITLY".to_owned(),
            sharing_destination: "Twitter".to_owned(),
            override_custom_uploader: false,
            custom_uploader_index: 0,
            override_ftp: false,
            ftp_index: 0,
            show_before_upload_window: false,
            clipboard_content_format: String::new(),
            open_url_format: String::new(),
            // The lists a step falls back to when no document gave its own: the extensions it always treated as pictures
            image_extensions: ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"]
                .map(str::to_owned)
                .to_vec(),
            text_extensions: Vec::new(),
            use_name_pattern: false,
            // The document's own default pattern (a random name)
            name_pattern: "%ra{10}".to_owned(),
            early_copy_url: false,
            file_dialog_folder: String::new(),
            show_clipboard_viewer: true,
            clipboard_formats: Vec::new(),
            auto_close_after_upload_form: false,
        }
    }
}

/// The destination id an upload of this data would use: a filter of a known destination wins, then the data type's
/// own destination, then the file destination (also behind "File uploader").
pub fn destination_id_for(
    settings: &UploadSettings,
    data_type: DataType,
    file_name: &str,
    known: &dyn Fn(&str) -> bool,
) -> String {
    // A filter naming a destination that does not exist is skipped, as the original skips unknown names.
    let filters: Vec<UploaderFilterRule> = settings
        .filters
        .iter()
        .filter(|f| known(&filter_id(&f.service)))
        .cloned()
        .collect();
    // The id by the kind of setting that chose.
    match select_upload_service(data_type, file_name, &filters, &settings.destinations) {
        UploadServiceChoice::Filter(name) => filter_id(&name),
        UploadServiceChoice::Image(name) => format!("image:{name}"),
        UploadServiceChoice::Text(name) => format!("text:{name}"),
        UploadServiceChoice::File(name) => format!("file:{name}"),
    }
}

/// The image destination the after-capture window preselects: the image host, or the file host behind "File uploader"
/// (Original: `ImageDestination`, or `FileUploader` with `ImageFileDestination`; `$TS` `currentImageDestinationId`).
pub(crate) fn current_image_destination(destinations: &DestinationChoices) -> String {
    // "File uploader" is no host of its own: the file destination of images is the one in use
    if destinations.image_destination == FILE_UPLOADER {
        return format!("file:{}", destinations.image_file_destination);
    }
    format!("image:{}", destinations.image_destination)
}

/// Replaces the destination of `data_type` by `id` (`kind:Name`), for one run's copy of the settings (`$TS`
/// `withDestinationId`).
pub(crate) fn with_destination_id(destinations: &mut DestinationChoices, data_type: DataType, id: &str) {
    // An id without a kind names no host
    let Some((kind, name)) = id.split_once(':') else {
        return;
    };
    // Image and text hosts replace their own destination; a file host replaces the file destination of the data type
    match (kind, data_type) {
        ("image", _) => destinations.image_destination = name.to_owned(),
        ("text", _) => destinations.text_destination = name.to_owned(),
        // A file host for a picture goes through "File uploader" and the image's file destination
        (_, DataType::Image) => {
            destinations.image_destination = FILE_UPLOADER.to_owned();
            destinations.image_file_destination = name.to_owned();
        }
        // The same for text
        (_, DataType::Text) => {
            destinations.text_destination = FILE_UPLOADER.to_owned();
            destinations.text_file_destination = name.to_owned();
        }
        // Any other file has one file destination
        (_, DataType::File) => destinations.file_destination = name.to_owned(),
    }
}

/// A filter names a file destination, with or without the kind prefix.
fn filter_id(service: &str) -> String {
    // An id with a kind stays as it is.
    if service.contains(':') {
        service.to_owned()
    } else {
        format!("file:{service}")
    }
}

/// The upload settings and port the registered steps use.
pub struct UploadPipeline {
    settings: RwLock<UploadSettings>,
    port: Arc<dyn UploadPort>,
}

impl UploadPipeline {
    /// Replaces the settings; steps that run later see them.
    pub fn configure(&self, settings: UploadSettings) {
        *self.settings.write().unwrap_or_else(PoisonError::into_inner) = settings;
    }

    /// A copy of the settings.
    pub fn settings(&self) -> UploadSettings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The large-file dialog's "don't show again": the warning limit becomes 0 (off).
    pub fn disable_large_file_warning(&self) {
        self.settings
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .show_large_file_size_warning = 0.0;
    }

    /// The destinations.
    pub(crate) fn port(&self) -> &dyn UploadPort {
        self.port.as_ref()
    }
}

/// Registers the `upload` step on the registry; the step also runs the after-upload steps on its result.
pub fn register(
    reg: &StepRegistry,
    pipe: &Arc<Pipeline>,
    port: Arc<dyn UploadPort>,
) -> Result<Arc<UploadPipeline>, RegistryError> {
    let up = Arc::new(UploadPipeline {
        settings: RwLock::new(UploadSettings::default()),
        port,
    });
    reg.register(
        "upload",
        Arc::new(step::UploadStep::new(Arc::clone(pipe), Arc::clone(&up))),
    )?;
    // Only now do the planners add the step to the plans of tasks that upload.
    pipe.enable_upload();
    // The after-capture window shows the after-upload flags of these settings
    pipe.attach_upload(Arc::clone(&up));
    Ok(up)
}
