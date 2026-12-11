//! The `upload` feature, part A: uploader settings, accounts and OAuth flows (plan R7-04, flow 10).
//!
//! Ported from: `$TS uploader-config-service.ts`, `account-service.ts`, `destination-actions.ts`, the Electron prompts adapter and
//! `listDestinationChoices`. The services take their platform pieces (transport, launcher, receiver, clock, random) as injected
//! parts, so tests drive them with the real code over scripted exchanges and the platform fakes.

pub mod account_commands;
pub mod accounts;
pub mod bridge;
pub mod choices;
pub mod commands;
pub mod config;
pub mod custom;
pub mod custom_destinations;
pub mod destination_actions;
pub mod destination_commands;
pub mod doc;
pub mod engine;
pub mod mega;
pub mod page_model;
pub mod pages;
pub mod platform_mega;
pub mod prompts;
pub mod providers;
pub mod remote;
pub mod state;
pub mod transport;
#[cfg(feature = "ui")]
pub mod ui;

/// The English catalog of this feature's window and commands.
pub const UPLOAD_EN: &str = include_str!("../i18n/en.ftl");

pub use accounts::{AccountDeps, AccountService, CALLBACK_URL, FAILED_MESSAGE, NO_KEY_MESSAGE};
pub use config::{MemoryStore, Refusal, SECRET_MASK, UploaderConfig, UploadersStore};
pub use engine::{Outcome, Refused, UploadServices};
pub use providers::Flavour;

use custom::{CustomUploaderService, EngineResult, UploadEngine, UploadRequest};
use destination_actions::HostActions;
use mega::{DestinationActions, Folder, MegaClient, MegaError, MegaSession};
pub use state::UploadState;
use state::{UploadDeps, UploadEnv};
use std::sync::{Arc, Mutex};
use sx_contracts::shared::uploaders_document::UploadersDraft;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::time::{Clock, Random};
use sx_sharex_json::Value;
use sx_uploaders::registry::Registry;
use sx_uploaders::types::MapConfig;
use sx_uploaders::validate::validate_destination;

/// The message of a test upload while the task pipeline has not registered its engine.
const NO_ENGINE: &str = "The upload engine is not available yet.";

/// The message of every MEGA call without a platform HTTP client.
const NO_MEGA: &str = "MEGA needs the network, which is not available here.";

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
    /// What the builders need to make the services again.
    parts: Parts,
}

/// The platform pieces the account flows use.
#[derive(Clone)]
struct Net {
    http: Arc<dyn sx_platform::net::HttpClient>,
    launcher: Arc<dyn sx_platform::launcher::Launcher>,
    receiver: Arc<dyn sx_platform::net::OAuthRedirectReceiver>,
    /// The pickers of the custom uploader window.
    dialogs: Arc<dyn sx_platform::dialogs::Dialogs>,
    /// The files the custom uploader window reads and writes.
    fs: Arc<dyn sx_platform::fs::FileSystem>,
}

/// The inputs the services are built from.
#[derive(Clone)]
struct Parts {
    store: Arc<dyn UploadersStore>,
    bridge: Option<Arc<bridge::SyncedStore>>,
    clock: Arc<dyn Clock>,
    version: String,
    registry: Arc<Registry>,
    engine: Arc<dyn UploadEngine>,
    /// The engine the task pipeline uploads through (present with a platform).
    services: Option<Arc<UploadServices>>,
    mega: Option<Arc<dyn MegaClient>>,
    net: Option<Net>,
}

/// The MEGA client without a platform: every call says so.
struct UnavailableMega;

impl MegaClient for UnavailableMega {
    fn login(&self, _: &str, _: &str, _: Option<&str>) -> Result<MegaSession, MegaError> {
        Err(MegaError {
            code: -1,
            message: NO_MEGA.to_owned(),
        })
    }

    fn folders(&self, _: &MegaSession, _: &str) -> Result<Vec<Folder>, MegaError> {
        Err(MegaError {
            code: -1,
            message: NO_MEGA.to_owned(),
        })
    }
}

/// The document as the validator's config: scalar members by their camelCase name (the `$TS` property names).
fn doc_config(doc: &Value) -> MapConfig {
    let mut pairs: Vec<(String, String)> = Vec::new();
    // Only top-level scalars are settings a destination checks; accounts and lists are objects.
    if let Some(object) = doc.as_object() {
        // One pair per scalar member
        for (key, value) in object.iter() {
            // Only scalars become text; nested members are skipped
            let text = match value {
                Value::String(s) => s.clone(),
                Value::Bool(b) => b.to_string(),
                Value::Number(n) => n.to_string(),
                // Null, lists and objects carry no plain text
                Value::Null | Value::Array(_) | Value::Object(_) => continue,
            };
            let mut chars = key.chars();
            let name: String = chars
                .next()
                .map(|c| c.to_lowercase().chain(chars).collect())
                .unwrap_or_default();
            pairs.push((name, text));
        }
    }
    let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    MapConfig::from_pairs(&refs)
}

impl Upload {
    /// The feature over its own uploaders document (defaults), stamping new custom uploaders with `version`.
    pub fn new(clock: Arc<dyn Clock>, version: &str) -> Self {
        let doc = sx_config::default_value("UploadersConfig")
            .unwrap_or(Value::Object(sx_sharex_json::Object::new()));
        let store = Arc::new(bridge::SyncedStore::new(doc));
        Self::build(Parts {
            store: store.clone(),
            bridge: Some(store),
            clock,
            version: version.to_owned(),
            registry: Arc::new(Registry::new()),
            engine: Arc::new(NoEngine),
            services: None,
            mega: None,
            net: None,
        })
    }

    /// The feature over the given document store (no link to the settings feature).
    pub fn with_store(store: Arc<dyn UploadersStore>, clock: Arc<dyn Clock>, version: &str) -> Self {
        Self::build(Parts {
            store,
            bridge: None,
            clock,
            version: version.to_owned(),
            registry: Arc::new(Registry::new()),
            engine: Arc::new(NoEngine),
            services: None,
            mega: None,
            net: None,
        })
    }

    /// The same feature validating pages against `registry` (the destinations register themselves into it).
    pub fn with_registry(self, registry: Registry) -> Self {
        Self::build(Parts {
            registry: Arc::new(registry),
            ..self.parts
        })
    }

    /// The same feature running the custom uploader tests through `engine`.
    pub fn with_engine(self, engine: Arc<dyn UploadEngine>) -> Self {
        Self::build(Parts { engine, ..self.parts })
    }

    /// The same feature talking to MEGA through `mega`.
    pub fn with_mega(self, mega: Arc<dyn MegaClient>) -> Self {
        Self::build(Parts {
            mega: Some(mega),
            ..self.parts
        })
    }

    /// The same feature with the account flows running over the platform's HTTP client, launcher and loopback receiver.
    pub fn with_platform(self, platform: &sx_platform::bundle::Platform) -> Self {
        // The real engine runs the destinations over the platform HTTP client and this feature's document
        let services = Arc::new(
            UploadServices::new(
                Arc::clone(&platform.http),
                self.parts.store.clone(),
                Arc::clone(&self.parts.clock),
            )
            .with_remote(Arc::clone(&platform.ftp), Arc::clone(&platform.sftp))
            .with_mail(Arc::clone(&platform.smtp))
            .with_browser(Arc::clone(&platform.launcher))
            .with_files(Arc::clone(&platform.fs)),
        );
        Self::build(Parts {
            engine: services.clone(),
            services: Some(services),
            net: Some(Net {
                http: Arc::clone(&platform.http),
                launcher: Arc::clone(&platform.launcher),
                receiver: Arc::clone(&platform.oauth),
                dialogs: Arc::clone(&platform.dialogs),
                fs: Arc::clone(&platform.fs),
            }),
            ..self.parts
        })
    }

    /// The engine of the task pipeline; `None` until the feature has a platform.
    pub fn services(&self) -> Option<Arc<UploadServices>> {
        self.parts.services.clone()
    }

    /// The services over the parts.
    fn build(parts: Parts) -> Self {
        let random = Arc::new(ClockRandom {
            clock: Arc::clone(&parts.clock),
            state: Mutex::new(0),
        });
        let registry = Arc::clone(&parts.registry);
        let engine = parts.services.clone();
        // A page is ready when a destination accepts the document: the real destinations of the engine when there is one (the
        // keys they read are the document's own, nested members joined by dots), else the registry (the tests' destinations)
        let config = UploaderConfig::new(
            parts.store.clone(),
            // The engine decides when there is one, the registry otherwise
            Box::new(move |id, doc| match &engine {
                Some(engine) => engine.is_configured(id, doc),
                None => validate_destination(&registry, id, &doc_config(doc)),
            }),
        );
        let custom = CustomUploaderService::new(
            parts.store.clone(),
            Arc::clone(&parts.engine),
            random.clone(),
            &parts.version,
        );
        // The account flows exist only with the platform pieces
        let accounts = parts.net.as_ref().map(|net| {
            Arc::new(AccountService::new(AccountDeps {
                store: parts.store.clone(),
                transport: Arc::new(transport::PlatformTransport::new(Arc::clone(&net.http))),
                launcher: Arc::clone(&net.launcher),
                clock: Arc::clone(&parts.clock),
                random,
                receiver: Arc::clone(&net.receiver),
            }))
        });
        // An injected client wins; with the platform the real protocol runs; otherwise every call says MEGA is unavailable
        let mega: Arc<dyn MegaClient> = match (&parts.mega, &parts.net) {
            (Some(injected), _) => Arc::clone(injected),
            (None, Some(net)) => Arc::new(platform_mega::PlatformMega::new(
                Arc::clone(&net.http),
                Arc::clone(&parts.clock),
                Arc::new(platform_mega::SystemEntropy),
            )),
            (None, None) => Arc::new(UnavailableMega),
        };
        let actions = Arc::new(DestinationActions::new(parts.store.clone(), mega));
        // The logins, lists and links of the destination pages need the engine and the launcher, so only a platform build has them
        let hosts = match (&parts.services, &parts.net) {
            (Some(services), Some(net)) => Some(Arc::new(HostActions::new(
                parts.store.clone(),
                Arc::clone(services),
                Arc::clone(&actions),
                Arc::clone(&net.launcher),
            ))),
            (Some(_), None) | (None, Some(_)) | (None, None) => None,
        };
        // The custom uploader window's pickers, files and browser need the platform pieces too
        let desktop = parts.net.as_ref().map(|net| {
            Arc::new(custom::CustomHost::new(
                Arc::clone(&net.dialogs),
                Arc::clone(&net.fs),
                Arc::clone(&net.launcher),
            ))
        });
        Self {
            env: UploadEnv(Arc::new(UploadDeps {
                config,
                custom,
                bridge: parts.bridge.clone(),
                accounts,
                actions,
                hosts,
                folders: Mutex::new(Vec::new()),
                desktop,
                custom_last: Mutex::new(state::CustomLast::default()),
                services: parts.services.clone(),
            })),
            parts,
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
        // The edited document, for the settings feature to take over (serialises its revision only)
        ins.slice(true, UploadersDraft::default())?;
        // A document the settings feature loads or changes reaches the engine before the next upload
        if let Some(store) = self.parts.bridge.clone() {
            ins.subscribe::<sx_contracts::events::settings::SettingsChanged>(move |_event, view, _rx| {
                bridge::pull_view(view, &store);
            });
        }
        // A finished task hands over what its upload saved (a refreshed token): the upload job has no command context to do it
        ins.subscribe::<sx_contracts::events::tasks::TaskCompleted>(|_event, _view, reactions| {
            reactions.enqueue(sx_kernel::CommandRequest {
                id: <account_commands::HandOver as sx_kernel::Command>::ID.into(),
                params: serde_json::Value::Null,
            });
        });
        commands::install(ins)
    }
}
