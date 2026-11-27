//! The `upload` feature, part A: uploader settings, accounts and OAuth flows (plan R7-04, flow 10).
//!
//! Ported from: `$TS uploader-config-service.ts`, `account-service.ts`, `destination-actions.ts`, the Electron prompts adapter and
//! `listDestinationChoices`. The services take their platform pieces (transport, launcher, receiver, clock, random) as injected
//! parts, so tests drive them with the real code over scripted exchanges and the platform fakes.

pub mod accounts;
pub mod choices;
pub mod config;
pub mod doc;
pub mod mega;
pub mod pages;
pub mod prompts;
pub mod providers;

pub use accounts::{AccountDeps, AccountService, CALLBACK_URL, FAILED_MESSAGE, NO_KEY_MESSAGE};
pub use config::{MemoryStore, Refusal, SECRET_MASK, UploaderConfig, UploadersStore};
pub use providers::Flavour;
