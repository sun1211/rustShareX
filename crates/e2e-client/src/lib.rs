//! Client of the control channel for the E2E suites (plan R5-07b, App. D §3).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/e2e/support/*`. One module per `$TS` support file with the same
//! function names in snake_case, so a ported test reads like the original. Modules whose app side does not exist yet
//! (pipeline, capture, editor, recording, settings sweep) arrive with the cards that build that side.
#![forbid(unsafe_code)]

pub mod client;
pub mod custom_uploaders;
pub mod destinations;
pub mod editor;
pub mod effects;
pub mod failure;
pub mod harness;
pub mod history_fixture;
pub mod hotkeys;
pub mod main_window;
pub mod mock_http;
pub mod parity;
pub mod pin;
pub mod pipeline;
pub mod png;
pub mod screens;
pub mod service_hosts;
pub mod session;
pub mod sftp_host;
pub mod upload_suites;
pub mod visual;

pub use client::{Client, base64_decode};
pub use session::{Session, SessionOptions};
