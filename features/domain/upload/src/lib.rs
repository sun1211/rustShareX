//! The `upload` feature, part A: uploader settings, accounts and OAuth flows (plan R7-04, flow 10).
//!
//! Ported from: `$TS uploader-config-service.ts`, `account-service.ts`, `destination-actions.ts`, the Electron prompts adapter and
//! `listDestinationChoices`. The services take their platform pieces (transport, launcher, receiver, clock, random) as injected
//! parts, so tests drive them with the real code over scripted exchanges and the platform fakes.

pub mod accounts;
pub mod choices;
pub mod commands;
pub mod config;
pub mod custom;
pub mod doc;
pub mod mega;
pub mod pages;
pub mod prompts;
pub mod providers;
pub mod state;

pub use accounts::{AccountDeps, AccountService, CALLBACK_URL, FAILED_MESSAGE, NO_KEY_MESSAGE};
pub use config::{MemoryStore, Refusal, SECRET_MASK, UploaderConfig, UploadersStore};
pub use providers::Flavour;

use custom::{CustomUploaderService, EngineResult, UploadEngine, UploadRequest};
pub use state::UploadState;
use state::{UploadDeps, UploadEnv};
use std::sync::{Arc, Mutex};
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::time::{Clock, Random};
use sx_sharex_json::Value;

/// The message of a test upload while the task pipeline has not registered its engine.
const NO_ENGINE: &str = "The upload engine is not available yet.";

/// Entropy for the URL syntax test: a xorshift stream seeded from the clock (the syntax test needs no secure randomness).
struct ClockRandom {
    clock: Arc<dyn Clock>,
    state: Mutex<u64>,
}

impl Random for ClockRandom {
    fn fill(&self, buf: &mut [u8]) {
        // A poisoned lock falls back to the clock alone
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Every byte takes one xorshift step, mixed with the clock on the first use
        if *state == 0 {
            *state = self.clock.now_ms() | 1;
        }
        // One xorshift step per output byte
        for byte in buf.iter_mut() {
            *state ^= *state << 13;
            *state ^= *state >> 7;
            *state ^= *state << 17;
            *byte = (*state & 0xff) as u8;
        }
    }
}

/// The engine of the test uploads until the task pipeline provides one: every call reports it is missing.
struct NoEngine;

impl UploadEngine for NoEngine {
    fn upload(&self, _request: &UploadRequest<'_>) -> Result<EngineResult, String> {
        Err(NO_ENGINE.to_owned())
    }

    fn shorten(&self, _url: &str, _settings: &Value) -> Result<EngineResult, String> {
        Err(NO_ENGINE.to_owned())
    }

    fn share(&self, _url: &str, _settings: &Value) -> Result<EngineResult, String> {
        Err(NO_ENGINE.to_owned())
    }
}

/// The feature.
pub struct Upload {
    env: UploadEnv,
}

impl Upload {
    /// The feature over its own uploaders document (defaults), stamping new custom uploaders with `version`.
    pub fn new(clock: Arc<dyn Clock>, version: &str) -> Self {
        let doc = sx_config::default_value("UploadersConfig")
            .unwrap_or(Value::Object(sx_sharex_json::Object::new()));
        Self::with_store(Arc::new(MemoryStore::new(doc)), clock, version)
    }

    /// The feature over the given document store (the settings feature's, once bridged).
    pub fn with_store(store: Arc<dyn UploadersStore>, clock: Arc<dyn Clock>, version: &str) -> Self {
        let random = Arc::new(ClockRandom {
            clock,
            state: Mutex::new(0),
        });
        // No destination is configured until the registry validator is wired
        let config = UploaderConfig::new(store.clone(), Box::new(|_, _| false));
        let custom = CustomUploaderService::new(store, Arc::new(NoEngine), random, version);
        Self {
            env: UploadEnv(Arc::new(UploadDeps { config, custom })),
        }
    }
}

impl Feature for Upload {
    fn id(&self) -> &'static str {
        "upload"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The services first: commands read them from this slice
        ins.slice(false, self.env.clone())?;
        // Counts and indexes only
        ins.slice(true, UploadState::default())?;
        commands::install(ins)
    }
}
