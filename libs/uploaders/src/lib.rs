//! The uploader framework: the destination registry, request plans as data, filters, configuration validation,
//! error mapping and upload progress.
//!
//! Original: `ShareX.UploadersLib` (`UploaderFactory`, `UploaderFilter`, `UploadersConfigValidator`, `UploaderErrorManager`,
//! `ProgressManager`, `FileHelpers`). Ported from: `$TS packages/core/src/features/uploaders/`.
//!
//! Sans-IO: a [`types::Destination`] turns an input into [`types::Operation`]s (requests as data) and maps the answers
//! back to an [`types::UploadResult`]; sending is the platform's job. Time is an input of [`progress::UploadProgress`].
#![forbid(unsafe_code)]

pub mod destinations;
pub mod errors;
pub mod file_types;
pub mod filters;
pub mod progress;
pub mod registry;
pub mod replay;
pub mod request;
pub mod stream;
pub mod types;
pub mod validate;
