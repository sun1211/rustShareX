//! `describe_error` for the shared error vocabulary, and constructors that redact (convention §10, R1-12).
//!
//! Original: none. Ported from: `$TS errors/describe-error.ts`, `errors/errors.ts`.
//!
//! Every feature owns one `describe_error(&Error) -> Message`; [`describe`] is the model to copy:
//!
//! ```
//! use sx_kernel::error::{describe, SxError};
//! let message = describe(&SxError::RateLimit { retry_after_seconds: Some(30) });
//! assert_eq!(message.key, "error.rateLimit");
//! ```

use crate::message::{MessageExt, message};
use crate::redact::redact;
use sx_contracts::message::Message;

/// What a permission error is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionKind {
    /// Screen recording (macOS) or capture portal (Wayland).
    ScreenRecording,
    /// Accessibility / input control.
    Accessibility,
    /// Microphone.
    Microphone,
    /// Camera.
    Camera,
    /// File access.
    Files,
}

impl std::fmt::Display for PermissionKind {
    /// Stable name used in message arguments (`$TS` kind strings).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PermissionKind::ScreenRecording => "screen-recording",
            PermissionKind::Accessibility => "accessibility",
            PermissionKind::Microphone => "microphone",
            PermissionKind::Camera => "camera",
            PermissionKind::Files => "files",
        })
    }
}

/// Failure kinds shared by libraries and features. Cancellation is listed so callers can map it, but the UI treats
/// it as "nothing happened".
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SxError {
    /// The user or a stop request cancelled the work.
    #[error("cancelled")]
    Cancelled,
    /// A screen capture failed.
    #[error("capture failed: {0}")]
    Capture(String),
    /// An OS permission is missing.
    #[error("permission missing: {0}")]
    Permission(PermissionKind),
    /// An upload failed; the excerpt is already redacted.
    #[error("upload to {destination} failed")]
    Upload {
        /// Destination id.
        destination: String,
        /// HTTP status when there was one.
        status: Option<u16>,
        /// Redacted response excerpt.
        excerpt: Option<String>,
    },
    /// Credentials were refused.
    #[error("authentication failed")]
    Auth,
    /// A quota was exceeded.
    #[error("quota exceeded")]
    Quota,
    /// The service asked to slow down.
    #[error("rate limited")]
    RateLimit {
        /// Seconds to wait, when the service said.
        retry_after_seconds: Option<u32>,
    },
    /// FFmpeg exited with an error; the stderr tail is already redacted.
    #[error("ffmpeg failed")]
    Ffmpeg {
        /// Exit code when the process ended normally.
        exit_code: Option<i32>,
        /// Redacted last lines of stderr.
        stderr_tail: String,
    },
    /// The feature does not exist on this OS.
    #[error("feature not supported on this platform: {feature}")]
    Unsupported {
        /// Feature id, e.g. `capture.scrolling`.
        feature: String,
    },
    /// Input did not pass validation.
    #[error("validation failed: {0}")]
    Validation(String),
    /// Disk or database failure.
    #[error("storage failure: {0}")]
    Storage(String),
    /// Transport failure.
    #[error("network failure: {0}")]
    Network(String),
    /// No network connection.
    #[error("offline")]
    Offline,
    /// The server answered with a failing status.
    #[error("http status {status}")]
    Http {
        /// Status code.
        status: u16,
    },
    /// Importing an existing install failed.
    #[error("import failed: {reason}")]
    Import {
        /// File being imported.
        file: String,
        /// Why it failed.
        reason: String,
    },
}

/// An upload error whose excerpt is redacted on the way in, so no secret can be stored.
pub fn upload_error(destination: &str, status: Option<u16>, excerpt: Option<&str>) -> SxError {
    SxError::Upload {
        destination: destination.to_owned(),
        status,
        excerpt: excerpt.map(redact),
    }
}

/// An FFmpeg error whose stderr tail is redacted on the way in.
pub fn ffmpeg_error(exit_code: Option<i32>, stderr_tail: &str) -> SxError {
    SxError::Ffmpeg {
        exit_code,
        stderr_tail: redact(stderr_tail),
    }
}

/// Maps an error to its stable translation key and arguments (the `$TS` table).
pub fn describe(err: &SxError) -> Message {
    // One arm per kind; the keys and arguments are the `$TS` contract.
    match err {
        SxError::Cancelled => message("error.cancelled"),
        SxError::Permission(kind) => message("error.permission").with("kind", kind.to_string()),
        SxError::Unsupported { feature } => message("error.unsupported").with("feature", feature.as_str()),
        SxError::RateLimit { retry_after_seconds } => {
            message("error.rateLimit").with("retryAfter", retry_after_seconds.unwrap_or(0))
        }
        SxError::Quota => message("error.quota"),
        SxError::Auth => message("error.auth"),
        SxError::Upload {
            destination, status, ..
        } => message("error.upload")
            .with("destination", destination.as_str())
            .with("status", u32::from(status.unwrap_or(0))),
        SxError::Ffmpeg { exit_code, .. } => {
            message("error.ffmpeg").with("exitCode", i64::from(exit_code.unwrap_or(-1)))
        }
        SxError::Http { status } => message("error.http").with("status", u32::from(*status)),
        SxError::Offline => message("error.offline"),
        SxError::Network(_) => message("error.network"),
        SxError::Import { reason, .. } => message("error.import").with("reason", reason.as_str()),
        SxError::Storage(_) => message("error.storage"),
        SxError::Validation(_) => message("error.validation"),
        SxError::Capture(_) => message("error.capture"),
    }
}

/// The message of a capture that the OS refused for want of the Screen Recording permission.
pub fn capture_permission_message() -> Message {
    message("error.capture.permission")
}

/// The message of a capture that failed for a reason the user cannot name.
pub fn capture_failed_message() -> Message {
    message("error.capture")
}

/// The message of a custom region capture without a usable region.
pub fn capture_region_message() -> Message {
    message("error.capture.region")
}

/// The message of a capture whose window or monitor is gone.
pub fn capture_target_message() -> Message {
    message("error.capture.target")
}

/// The message of a window capture whose window was not found.
pub fn capture_window_message() -> Message {
    message("error.capture.window")
}

/// HTTP status to error kind (the mapping the upload libraries share).
pub fn from_http_status(destination: &str, status: u16, excerpt: &str) -> SxError {
    // 401/403 are credentials, 429 is a rate limit, 507 is storage quota; everything else stays an upload failure.
    match status {
        401 | 403 => SxError::Auth,
        429 => SxError::RateLimit {
            retry_after_seconds: None,
        },
        507 => SxError::Quota,
        _ => upload_error(destination, Some(status), Some(excerpt)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sx_contracts::message::MessageArg;

    #[test]
    fn upload_excerpt_and_ffmpeg_stderr_are_redacted() {
        // Criterion ($TS "redacts upload excerpts and ffmpeg stderr").
        let SxError::Upload { excerpt, .. } =
            upload_error("imgur", Some(401), Some("access_token=abc123xyz"))
        else {
            panic!("wrong variant");
        };
        assert_eq!(excerpt.as_deref(), Some("access_token=[redacted]"));
        // The FFmpeg variant must carry the redacted tail.
        let SxError::Ffmpeg { stderr_tail, .. } = ffmpeg_error(Some(1), "open /Users/bob/a.mp4 failed")
        else {
            panic!("wrong variant");
        };
        assert!(stderr_tail.contains("/Users/[user]/"));
    }

    #[test]
    fn errors_describe_with_stable_keys() {
        // Criterion ($TS "describes errors with stable keys").
        assert_eq!(describe(&SxError::Cancelled).key, "error.cancelled");
        let permission = describe(&SxError::Permission(PermissionKind::ScreenRecording));
        assert_eq!(
            permission,
            message("error.permission").with("kind", "screen-recording")
        );
        let rate = describe(&SxError::RateLimit {
            retry_after_seconds: Some(30),
        });
        assert_eq!(rate.arg("retryAfter"), Some(&MessageArg::Int(30)));
        let upload = describe(&upload_error("imgur", Some(500), None));
        assert_eq!(
            upload,
            message("error.upload")
                .with("destination", "imgur")
                .with("status", 500u32)
        );
    }

    #[test]
    fn missing_values_use_the_ts_defaults() {
        // Criterion: no status gives 0, no exit code gives -1, no retry-after gives 0.
        assert_eq!(
            describe(&upload_error("x", None, None)).arg("status"),
            Some(&MessageArg::Int(0))
        );
        assert_eq!(
            describe(&ffmpeg_error(None, "")).arg("exitCode"),
            Some(&MessageArg::Int(-1))
        );
        assert_eq!(
            describe(&SxError::RateLimit {
                retry_after_seconds: None
            })
            .arg("retryAfter"),
            Some(&MessageArg::Int(0))
        );
    }

    #[test]
    fn http_status_maps_to_kinds() {
        // Criterion: 401/403 auth, 429 rate limit, 507 quota, others an upload error with a redacted excerpt.
        assert_eq!(from_http_status("d", 401, ""), SxError::Auth);
        assert_eq!(from_http_status("d", 403, ""), SxError::Auth);
        assert!(matches!(
            from_http_status("d", 429, ""),
            SxError::RateLimit { .. }
        ));
        assert_eq!(from_http_status("d", 507, ""), SxError::Quota);
        // Other statuses stay upload failures with the excerpt redacted.
        let SxError::Upload { status, excerpt, .. } = from_http_status("d", 500, "token=abc") else {
            panic!("wrong variant");
        };
        assert_eq!(
            (status, excerpt.as_deref()),
            (Some(500), Some("token=[redacted]"))
        );
    }
}
