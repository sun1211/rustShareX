//! The destination implementations, one module per `$TS` destination file, in five groups.
//!
//! Original: `ShareX.UploadersLib` (`ImageUploaders`, `TextUploaders`, `FileUploaders`, `URLShorteners`, `URLSharingServices`).
//! Ported from: `$TS packages/core/src/features/uploaders/destinations/`.
//!
//! A destination is a function over an [`Env`]: it asks the [`Requester`](crate::request::Requester) for requests and reads
//! its settings from the [`ConfigSource`](crate::types::ConfigSource). Nothing here sends a byte or knows the operating system.
//!
//! **Settings keys** are the member names of the `UploadersConfig` JSON (PascalCase, nested members joined by `.`, for example
//! `ImgurOAuth2Info.Token.access_token` or `FTPAccountList`), so the feature layer can adapt the real settings with one lookup.

pub mod api_keys;
pub mod cloud;
pub mod common;
pub mod files;
pub mod image;
pub mod ports;
pub mod services;
pub mod text;
pub mod xml;

pub use common::Env;

use crate::request::Cancelled;
use crate::types::{ConfigSource, UploadResult};
use api_keys::ApiKeys;

/// What a destination answers: the result, or `Err` when the user stopped the upload.
pub type Uploaded = Result<UploadResult, Cancelled>;
/// A destination that takes a file (image, text or file uploader): name and content.
pub type FileUpload = fn(&Env<'_>, &str, &[u8]) -> Uploaded;
/// A destination that takes an address (shortener or sharing service).
pub type UrlUpload = fn(&Env<'_>, &str) -> Uploaded;

/// How a destination is called.
#[derive(Clone, Copy)]
pub enum Action {
    /// An image, text or file uploader.
    File(FileUpload),
    /// A URL shortener or sharing service.
    Url(UrlUpload),
}

/// One registry row of an implemented destination (Original: `UploaderFactory` definitions).
#[derive(Clone, Copy)]
pub struct Entry {
    /// The registry id (`<kind>:<Name>`).
    pub id: &'static str,
    /// Original: `CheckConfig`: whether the settings are complete enough to upload.
    pub check: fn(&dyn ConfigSource, &ApiKeys) -> bool,
    /// The upload itself.
    pub action: Action,
}

/// Every implemented destination in registry order.
pub fn entries() -> Vec<&'static Entry> {
    [
        image::ENTRIES,
        text::ENTRIES,
        cloud::ENTRIES,
        files::ENTRIES,
        services::ENTRIES,
    ]
    .into_iter()
    .flat_map(|group| group.iter())
    .collect()
}
