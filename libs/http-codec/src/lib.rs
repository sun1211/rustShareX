//! HTTP request encoding for the uploaders: multipart, forms and queries, AWS SigV4, OAuth 1.0a, PKCE and the
//! OAuth 2 flows as state machines.
//!
//! Original: `RequestHelpers`, `URLHelpers`, `OAuthManager`, `AmazonS3` (SigV4), `OAuth2ProofKey`, `OAuthListener`.
//! Ported from: `$TS packages/core/src/formats/{http,crypto,encoding}/` and `features/oauth/`.
//!
//! Sans-IO: nothing here sends a request. Callers get an [`HttpRequest`], hand it to the platform `Network` trait and
//! feed the [`HttpResponse`] back. Time, randomness and emoji tables are inputs, so every function is deterministic.
#![forbid(unsafe_code)]

pub mod aes;
pub mod base58;
pub mod base64;
pub mod content_types;
pub mod crc32;
pub mod error;
pub mod forms;
pub mod hash;
pub mod http;
pub mod loopback;
pub mod multipart;
pub mod oauth1;
pub mod oauth1_flow;
pub mod oauth2;
pub mod pkce;
pub mod registrations;
pub mod sigv4;
pub mod time;
pub mod url_encoding;

pub use error::CodecError;
pub use http::{Body, HttpMethod, HttpRequest, HttpResponse};
