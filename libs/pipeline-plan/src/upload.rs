//! Upload-side decisions (`$ORIG WorkerTask.IsUploadJob/IsUploadAllowed/DoUpload`, flow 08 §6).

use sx_contracts::flags::AfterCaptureTasks;

use crate::types::{DataType, TaskJob};

/// A `Job` task uploads only with the flag; every other upload kind always uploads.
#[must_use]
pub fn is_upload_job(job: TaskJob, flags: AfterCaptureTasks) -> bool {
    // A capture job uploads only when the user enabled the flag
    if job == TaskJob::Job {
        return flags.contains(AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST);
    }
    // Every other kind exists to upload, except a pure download
    job != TaskJob::Download
}

/// Why an upload is not allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadBlockReason {
    /// The system policy disables upload.
    Policy,
    /// The user's "disable upload" setting.
    Setting,
}

/// Whether the upload may run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadDecision {
    /// Upload may run.
    Allowed,
    /// Upload is blocked for this reason.
    Blocked(UploadBlockReason),
}

/// The policy wins over the setting so the message names the real cause.
#[must_use]
pub const fn is_upload_allowed(policy_disable: bool, setting_disable: bool) -> UploadDecision {
    // Policy first, then the user setting
    if policy_disable {
        UploadDecision::Blocked(UploadBlockReason::Policy)
    } else if setting_disable {
        UploadDecision::Blocked(UploadBlockReason::Setting)
    } else {
        UploadDecision::Allowed
    }
}

/// Large-file warning: a positive limit that the data exceeds; binary units make the limit MiB.
#[must_use]
pub fn needs_large_file_warning(size_bytes: u64, limit_mb: f64, binary_units: bool) -> bool {
    // A zero or negative limit disables the warning
    if limit_mb <= 0.0 {
        return false;
    }
    // MiB with binary units, MB otherwise
    let unit = if binary_units {
        1024.0 * 1024.0
    } else {
        1_000_000.0
    };
    // Sizes stay far below 2^53, so the float comparison is exact
    #[allow(clippy::cast_precision_loss)]
    let size = size_bytes as f64;
    size > limit_mb * unit
}

/// An uploader filter: the extensions it takes and the service it chooses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploaderFilterRule {
    /// Extensions, with or without the dot, any case.
    pub extensions: Vec<String>,
    /// The chosen service.
    pub service: String,
}

/// Which setting chose the service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UploadServiceChoice {
    /// An uploader filter.
    Filter(String),
    /// The image destination.
    Image(String),
    /// The text destination.
    Text(String),
    /// A file destination.
    File(String),
}

/// The configured destinations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationChoices {
    /// Image destination.
    pub image_destination: String,
    /// Text destination.
    pub text_destination: String,
    /// File destination used for images when the image destination is the file uploader.
    pub image_file_destination: String,
    /// File destination used for text when the text destination is the file uploader.
    pub text_file_destination: String,
    /// File destination for everything else.
    pub file_destination: String,
}

/// The marker for "File uploader" as an image or text destination.
pub const FILE_UPLOADER: &str = "FileUploader";

/// Lower-case extension after the last dot, `""` when there is none.
fn extension_of(file_name: &str) -> String {
    // No dot means no extension
    match file_name.rfind('.') {
        Some(dot) => file_name[dot + 1..].to_lowercase(),
        None => String::new(),
    }
}

/// Whether a list entry (with or without a leading dot, any case) names `ext`.
fn entry_matches(entry: &str, ext: &str) -> bool {
    entry.strip_prefix('.').unwrap_or(entry).to_lowercase() == ext
}

/// The service for a file: first matching filter, then the destination of the data type, then the file destination.
#[must_use]
pub fn select_upload_service(
    data_type: DataType,
    file_name: &str,
    filters: &[UploaderFilterRule],
    destinations: &DestinationChoices,
) -> UploadServiceChoice {
    let ext = extension_of(file_name);
    // The first filter listing the extension wins; no extension never matches
    if !ext.is_empty() {
        // Walk the filters in order
        for filter in filters {
            // The first filter that lists the extension wins
            if filter.extensions.iter().any(|entry| entry_matches(entry, &ext)) {
                return UploadServiceChoice::Filter(filter.service.clone());
            }
        }
    }
    // Images and text go to their own destination unless it is the file uploader
    if data_type == DataType::Image && destinations.image_destination != FILE_UPLOADER {
        return UploadServiceChoice::Image(destinations.image_destination.clone());
    }
    // Text likewise
    if data_type == DataType::Text && destinations.text_destination != FILE_UPLOADER {
        // The text destination serves it
        return UploadServiceChoice::Text(destinations.text_destination.clone());
    }
    // Everything else uses the file destination of its data type
    UploadServiceChoice::File(match data_type {
        DataType::Image => destinations.image_file_destination.clone(),
        DataType::Text => destinations.text_file_destination.clone(),
        DataType::File => destinations.file_destination.clone(),
    })
}

/// How often and how long to wait between upload attempts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RetryPlan {
    /// Attempts including the first.
    pub attempts: u32,
    /// Pause between attempts.
    pub pause_ms: u64,
}

/// Retries up to `MaxUploadFailRetry` times with a one-second pause; negative counts as zero.
#[must_use]
pub fn plan_retries(max_upload_fail_retry: i64) -> RetryPlan {
    // Clamp into u32 so a huge setting cannot overflow
    let retries = u32::try_from(max_upload_fail_retry.max(0)).unwrap_or(u32::MAX - 1);
    RetryPlan {
        attempts: 1 + retries,
        pause_ms: 1000,
    }
}

/// Removes bidi control characters, then optionally replaces every non-unreserved character with `_`.
#[must_use]
pub fn prepare_upload_file_name(file_name: &str, replace_problematic: bool) -> String {
    // U+200E-200F, U+202A-202E and U+2066-2069 are the bidirectional controls
    let is_bidi =
        |c: char| matches!(c, '\u{200E}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    // Reserved characters become "_" per code point when the option is on
    file_name
        .chars()
        .filter(|c| !is_bidi(*c))
        .map(|c| {
            // Anything outside the RFC 3986 unreserved set is replaced
            if replace_problematic && !(c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~')) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// Image, text or file by the extension lists (case-insensitive, optional dot).
#[must_use]
pub fn data_type_by_extension(
    file_name: &str,
    image_extensions: &[String],
    text_extensions: &[String],
) -> DataType {
    let ext = extension_of(file_name);
    // Without an extension nothing can match a list
    if ext.is_empty() {
        return DataType::File;
    }
    // The image list is checked first
    if image_extensions.iter().any(|entry| entry_matches(entry, &ext)) {
        // A listed image extension
        return DataType::Image;
    }
    // Then the text list
    if text_extensions.iter().any(|entry| entry_matches(entry, &ext)) {
        // A listed text extension
        return DataType::Text;
    }
    DataType::File
}
