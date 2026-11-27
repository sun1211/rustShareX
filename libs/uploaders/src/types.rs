//! The uploader framework's shared types: a destination as pure functions over request data.
//!
//! Original: `ShareX.UploadersLib` `BaseUploaders` / `BaseServices` / `UploadResult` / `ResponseInfo`.
//! Ported from: `$TS uploaders/types.ts`. Nothing here sends a request or knows the operating system: a destination
//! plans [`Operation`]s, the platform runs them, and the answers come back as [`OperationResult`]s.

use std::collections::BTreeMap;

use sx_http_codec::{HttpRequest, HttpResponse};

use crate::errors::UploaderErrors;
use crate::validate::FtpAccount;

/// The five kinds of destination; the original enum names collide across kinds, so ids are `<kind>:<Name>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UploaderKind {
    /// Image uploaders.
    Image,
    /// Text uploaders.
    Text,
    /// File uploaders.
    File,
    /// URL shorteners.
    Shortener,
    /// URL sharing services.
    Sharing,
}

impl UploaderKind {
    /// Every kind in registry order.
    pub const ALL: [UploaderKind; 5] = [
        UploaderKind::Image,
        UploaderKind::Text,
        UploaderKind::File,
        UploaderKind::Shortener,
        UploaderKind::Sharing,
    ];

    /// The id prefix.
    pub const fn name(self) -> &'static str {
        // One prefix per kind
        match self {
            UploaderKind::Image => "image",
            UploaderKind::Text => "text",
            UploaderKind::File => "file",
            UploaderKind::Shortener => "shortener",
            UploaderKind::Sharing => "sharing",
        }
    }
}

/// Original: `ResponseInfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResponseInfo {
    /// The status code.
    pub status_code: u16,
    /// The status text.
    pub status_description: String,
    /// Whether the status is a success.
    pub is_success: bool,
    /// The final URL (after redirects).
    pub response_url: String,
    /// Headers in order.
    pub headers: Vec<(String, String)>,
    /// The body as text.
    pub response_text: String,
}

/// Original: `UploadResult`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UploadResult {
    /// The uploaded file's URL.
    pub url: Option<String>,
    /// The thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// The deletion URL.
    pub deletion_url: Option<String>,
    /// The shortened URL.
    pub shortened_url: Option<String>,
    /// The last response text (shown in the response window, parsed by custom uploaders).
    pub response: Option<String>,
    /// The last response.
    pub response_info: Option<ResponseInfo>,
    /// True when the service answered successfully with a non-empty body.
    pub is_success: bool,
    /// What went wrong.
    pub errors: UploaderErrors,
    /// Original: `IsURLExpected`: a result with errors but a URL (or no URL expected) is not an error.
    pub is_url_expected: bool,
}

impl UploadResult {
    /// A fresh empty result (Original: `new UploadResult()`).
    pub fn new() -> Self {
        Self {
            url: None,
            thumbnail_url: None,
            deletion_url: None,
            shortened_url: None,
            response: None,
            response_info: None,
            is_success: false,
            errors: UploaderErrors::new(),
            is_url_expected: true,
        }
    }
}

impl Default for UploadResult {
    fn default() -> Self {
        Self::new()
    }
}

/// What a destination is asked to send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadInput<'a> {
    /// An image, text or file (Original: `GenericUploader.Upload(stream, fileName)`).
    File {
        /// The name shown to the service.
        file_name: &'a str,
        /// The content.
        bytes: &'a [u8],
    },
    /// An address to shorten or share (Original: `URLShortener.ShortenURL`, `URLSharer.ShareURL`).
    Url(&'a str),
}

/// A remote-storage upload (FTP, FTPS or SFTP).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteOperation {
    /// The account to connect with.
    pub account: FtpAccount,
    /// The path on the server.
    pub remote_path: String,
    /// The content.
    pub bytes: Vec<u8>,
}

/// A mail to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmtpMessage {
    /// The recipient.
    pub to: String,
    /// The subject.
    pub subject: String,
    /// The text body.
    pub body: String,
    /// The attached file's name and content, if any.
    pub attachment: Option<(String, Vec<u8>)>,
}

/// One step of an upload, as data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Operation {
    /// An HTTP request for the platform `Network` trait.
    Http(HttpRequest),
    /// An FTP or FTPS upload.
    Ftp(RemoteOperation),
    /// An SFTP upload.
    Sftp(RemoteOperation),
    /// A mail.
    Smtp(SmtpMessage),
}

/// What the platform reports for one operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OperationResult {
    /// The HTTP answer.
    Http(HttpResponse),
    /// A remote-storage or mail step finished.
    Done,
    /// A remote-storage or mail step failed with this text.
    Failed(String),
}

/// Why a destination cannot plan an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// The destination does not take this kind of input.
    Unsupported(String),
    /// The settings are not complete enough (a field name).
    MissingSetting(String),
}

/// The uploaders settings a destination reads, by settings key (secrets are resolved by the caller).
pub trait ConfigSource {
    /// The text value of a key, if set.
    fn text(&self, key: &str) -> Option<&str>;
}

/// A key to text map as a [`ConfigSource`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapConfig(BTreeMap<String, String>);

impl MapConfig {
    /// Builds a map from key/value pairs.
    pub fn from_pairs(pairs: &[(&str, &str)]) -> Self {
        Self(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }
}

impl ConfigSource for MapConfig {
    fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
}

/// An implementation of one destination. The registry holds these by id.
pub trait Destination: Send + Sync {
    /// The registry id (`<kind>:<Name>`).
    fn id(&self) -> &str;

    /// Original: `CheckConfig`: whether the settings are complete enough to upload.
    fn check_config(&self, config: &dyn ConfigSource) -> bool;

    /// The request plan for one input: requests and remote operations as data, in order.
    fn plan(&self, input: &UploadInput<'_>, config: &dyn ConfigSource) -> Result<Vec<Operation>, PlanError>;

    /// The response mapper: the platform's results of the planned operations, in order, to the upload result.
    fn map_results(&self, results: &[OperationResult]) -> UploadResult;
}
