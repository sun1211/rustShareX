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
pub mod services;
pub mod text;

pub use common::Env;
