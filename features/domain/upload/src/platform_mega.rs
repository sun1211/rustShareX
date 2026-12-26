//! The MEGA client of the settings page over the platform HTTP client (login, two-factor retry, folder list).
//!
//! Ported from: `$TS destination-actions.ts` (`MegaClient`). The protocol is `sx_uploaders::destinations::files::mega`; this
//! adapter only supplies the transport, the clock and the entropy. File uploads run in the task pipeline, not here.

use crate::mega::{Folder, MegaClient, MegaError, MegaSession};
use crate::transport::PlatformTransport;
use std::sync::Arc;
use sx_platform::net::HttpClient;
use sx_platform::time::{Clock, Random};
use sx_uploaders::destinations::Env;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::files::mega;
use sx_uploaders::destinations::ports::Ports;
use sx_uploaders::request::Requester;
use sx_uploaders::types::MapConfig;

/// The operating system's cryptographically secure generator: the MEGA file keys, the sequence numbers and the
/// multipart boundaries all come from it.
pub struct SystemEntropy;

impl Random for SystemEntropy {
    fn fill(&self, buf: &mut [u8]) {
        // The trait cannot report a failure, and key material must never be predictable: stop the process instead
        if getrandom::fill(buf).is_err() {
            std::process::abort();
        }
    }
}

/// A float in [0, 1) from four random bytes.
pub(crate) fn unit_float(random: &dyn Random) -> f64 {
    let mut bytes = [0u8; 4];
    random.fill(&mut bytes);
    f64::from(u32::from_le_bytes(bytes)) / 4_294_967_296.0
}

/// The MEGA calls over a platform HTTP client.
pub struct PlatformMega {
    transport: PlatformTransport,
    clock: Arc<dyn Clock>,
    random: Arc<dyn Random>,
}

impl PlatformMega {
    /// A client that sends through `http`.
    pub fn new(http: Arc<dyn HttpClient>, clock: Arc<dyn Clock>, random: Arc<dyn Random>) -> Self {
        Self {
            transport: PlatformTransport::new(http),
            clock,
            random,
        }
    }

    /// Runs `f` over the env of one operation (no settings: login and listing take everything as arguments).
    fn with_env<R>(&self, f: impl FnOnce(&Env<'_>) -> R) -> R {
        let unit = || unit_float(self.random.as_ref());
        let requester = Requester::new(&self.transport, unit);
        // Every MEGA call runs with empty settings: the session travels in the arguments
        let config = MapConfig::from_pairs(&[]);
        let keys = ApiKeys::default();
        let sleep = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
        let env = Env {
            requester: &requester,
            config: &config,
            keys: &keys,
            now_ms: self.clock.now_ms(),
            random: &unit,
            sleep: &sleep,
            save: &|_: &str, _: &str| {},
            on_early_url: None,
            on_progress: None,
            ports: Ports::default(),
        };
        f(&env)
    }
}

/// The page's error from the protocol's (a failure on this side has no API code: -1).
fn page_error(error: mega::MegaError) -> MegaError {
    MegaError {
        code: error.code.unwrap_or(-1),
        message: error.message,
    }
}

impl MegaClient for PlatformMega {
    fn login(&self, email: &str, password: &str, code: Option<&str>) -> Result<MegaSession, MegaError> {
        let info = self
            .with_env(|env| mega::login(env, email, password, code))
            .map_err(page_error)?;
        Ok(MegaSession {
            session_id: info.session_id,
            master_key: info.master_key,
        })
    }

    fn folders(&self, session: &MegaSession, parent_id: &str) -> Result<Vec<Folder>, MegaError> {
        // A key that does not decode counts as no key, so the protocol answers "login required"
        let protocol = mega::MegaSession {
            session_id: session.session_id.clone(),
            master_key: mega::from_base64_url(&session.master_key).unwrap_or_default(),
        };
        let folders = self
            .with_env(|env| mega::folders(env, &protocol, parent_id))
            .map_err(page_error)?;
        Ok(folders
            .into_iter()
            .map(|folder| Folder {
                id: folder.id,
                name: folder.name,
            })
            .collect())
    }
}
