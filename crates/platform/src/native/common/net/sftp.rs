//! SFTP on `russh` + `russh-sftp` (ADR 0007), host keys trusted on first use (ADR 0017).
//!
//! Original: `ShareX.UploadersLib/FileUploaders/SFTP.cs` (SSH.NET). Ported from `$TS sftp-client.ts`.
//!
//! `russh` is async, so every session owns a private tokio runtime with one worker thread; it never appears in a
//! signature and every call blocks the caller. Cancel and the I/O limit are polled every 25 ms around each await, so a
//! stop costs at most one chunk. Messages never carry a path, user name or password.
#![allow(clippy::wildcard_enum_match_arm)] // matches on the external clients' non-exhaustive status and error enums

use super::remote::{CHUNK, SharedCancel, check_path};
use super::trust::{MemoryTrustStore, TrustStore, tofu};
use crate::error::{PlatformError, PlatformResult};
use crate::net::{RemoteEntry, RemoteSession, SftpAccount, SftpClient};
use russh::client::{self, Handler};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh_sftp::client::SftpSession as RawSftp;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::protocol::StatusCode;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_contracts::cancel::Cancel;
use tokio::io::AsyncWriteExt;
use tokio::runtime::Runtime;

/// How often the cancel token is looked at while an await is pending.
const POLL: Duration = Duration::from_millis(25);

/// Settings of the native SFTP client.
#[derive(Clone)]
pub struct NativeSftpConfig {
    /// Longest wait for the connection, the key exchange and the login together.
    pub connect_timeout: Duration,
    /// Longest silence on one SFTP request or one data chunk.
    pub io_timeout: Duration,
    /// Where host keys are remembered (ADR 0017).
    pub trust: Arc<dyn TrustStore>,
}

impl Default for NativeSftpConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(30),
            io_timeout: Duration::from_secs(60),
            trust: Arc::new(MemoryTrustStore::default()),
        }
    }
}

/// The native SFTP client.
pub struct NativeSftpClient {
    config: NativeSftpConfig,
}

impl NativeSftpClient {
    /// A client with `config`.
    pub fn new(config: NativeSftpConfig) -> Self {
        Self { config }
    }

    /// Connects and logs in; `cancel` stays with the session, so `upload` stops mid-transfer too.
    pub fn connect_cancellable(
        &self,
        account: &SftpAccount,
        cancel: SharedCancel,
    ) -> PlatformResult<Box<dyn RemoteSession>> {
        let mut session = self.open(account, None, &*cancel)?;
        session.cancel = Some(cancel);
        Ok(Box::new(session))
    }

    /// Opens the session on its own runtime; `approved` is the host key fingerprint the user accepted, `None` leaves the
    /// check to the client's own trust-on-first-use store.
    fn open(
        &self,
        account: &SftpAccount,
        approved: Option<&str>,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Session> {
        // Fail on a malformed account before any I/O
        if account.host.trim().is_empty() || account.port == 0 || account.username.is_empty() {
            return Err(PlatformError::Invalid("SFTP host, port or user".into()));
        }
        // A login needs a secret
        if account.password.is_none() && account.private_key_path.is_none() {
            return Err(PlatformError::Invalid(
                "SFTP needs a password or a private key".into(),
            ));
        }
        let runtime = new_runtime()?;
        let io_timeout = self.config.io_timeout;
        let opened = runtime.block_on(guarded(
            Some(cancel),
            self.config.connect_timeout,
            connect(account, &self.config, approved),
        ));
        // Connected, or the failure is mapped below
        match opened {
            Ok((handle, sftp)) => Ok(Session {
                runtime: Some(runtime),
                handle: Some(handle),
                sftp: Some(sftp),
                cancel: None,
                io_timeout,
                state: State::Open,
            }),
            Err(e) => {
                // Pending tasks of the failed attempt are dropped with the runtime
                runtime.shutdown_background();
                Err(e)
            }
        }
    }
}

/// A runtime of one worker thread, private to one SFTP connection.
fn new_runtime() -> PlatformResult<Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|_| PlatformError::Io("cannot start the SFTP runtime".into()))
}

impl SftpClient for NativeSftpClient {
    fn connect(&self, account: &SftpAccount, cancel: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>> {
        // The trait only lends the token, so only the connect can be cancelled through it
        Ok(Box::new(self.open(account, None, cancel)?))
    }

    fn host_key(&self, account: &SftpAccount, cancel: &dyn Cancel) -> PlatformResult<String> {
        // Fail on a malformed address before any I/O (no user or secret: nothing is sent to the server)
        if account.host.trim().is_empty() || account.port == 0 {
            return Err(PlatformError::Invalid("SFTP host or port".into()));
        }
        let runtime = new_runtime()?;
        let seen = runtime.block_on(guarded(
            Some(cancel),
            self.config.connect_timeout,
            look_at_host_key(account),
        ));
        // Nothing of the attempt is kept: the key exchange is all it did
        runtime.shutdown_background();
        seen
    }

    fn connect_trusting(
        &self,
        account: &SftpAccount,
        trusted: &str,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Box<dyn RemoteSession>> {
        // Only the approved key passes; the client's own store is not asked
        Ok(Box::new(self.open(account, Some(trusted), cancel)?))
    }
}

/// Awaits `fut`, failing with `Cancelled` when the token is set and with `Io` after `limit`.
async fn guarded<T>(
    cancel: Option<&dyn Cancel>,
    limit: Duration,
    fut: impl Future<Output = PlatformResult<T>>,
) -> PlatformResult<T> {
    let mut fut = std::pin::pin!(fut);
    let deadline = Instant::now() + limit;
    // One iteration per poll slice until the future finishes, the token is set or the limit passes
    loop {
        // The caller cancelled
        if cancel.is_some_and(|c| c.is_cancelled()) {
            // Drop the future by leaving
            return Err(PlatformError::Cancelled);
        }
        // The time limit passed
        if Instant::now() >= deadline {
            // Report a timeout
            return Err(PlatformError::Io("SFTP timed out".into()));
        }
        // A finished future ends the loop; a timed-out slice polls again
        if let Ok(done) = tokio::time::timeout(POLL, fut.as_mut()).await {
            // The request's own result
            return done;
        }
    }
}

/// What the host key check does with the key the server shows.
enum KeyPolicy {
    /// The first key is pinned in the platform's store, a later one must match the pin (ADR 0017).
    FirstUse(Arc<dyn TrustStore>),
    /// Exactly this fingerprint, the one the user approved; the store is not asked.
    Approved(String),
    /// No key passes: the caller only wants to see the fingerprint, so the key exchange ends before any login.
    Look,
}

/// The host key check: applies its policy and records what the server showed and why it refused.
struct Tofu {
    policy: KeyPolicy,
    id: String,
    /// The fingerprint the server showed.
    seen: Arc<Mutex<Option<String>>>,
    verdict: Arc<Mutex<Option<PlatformError>>>,
}

impl Handler for Tofu {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        // Certificates are not used by the servers we talk to; only plain host keys can be pinned
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            // Refuse a certificate-based host
            return Ok(false);
        };
        let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
        // A poisoned lock only loses what the caller wanted to see
        if let Ok(mut slot) = self.seen.lock() {
            *slot = Some(fingerprint.clone());
        }
        // Pin the key, compare it with the pinned or approved one, or refuse it to only look
        let checked = match &self.policy {
            KeyPolicy::FirstUse(store) => tofu(&**store, &self.id, &fingerprint),
            // The key must be the one the user approved
            KeyPolicy::Approved(approved) if *approved == fingerprint => Ok(()),
            // Another key than the approved one: a swap between the question and the connection
            KeyPolicy::Approved(_) => Err(PlatformError::Permission(format!(
                "host key of {} changed",
                self.id
            ))),
            // Nothing is accepted, and nothing is sent: the fingerprint is already noted
            KeyPolicy::Look => return Ok(false),
        };
        // An accepted key goes on to the login, a refused one ends the handshake
        match checked {
            Ok(()) => Ok(true),
            // Refused before any credential is sent; the reason survives for the caller
            Err(e) => {
                // A poisoned lock only loses the typed reason
                if let Ok(mut slot) = self.verdict.lock() {
                    *slot = Some(e);
                }
                Ok(false)
            }
        }
    }
}

/// The pin id of a server, per scheme, host and port.
fn server_id(account: &SftpAccount) -> String {
    format!("ssh://{}:{}", account.host, account.port)
}

/// Runs the key exchange with `account`'s server and returns the fingerprint it showed; no login is attempted.
async fn look_at_host_key(account: &SftpAccount) -> PlatformResult<String> {
    let seen = Arc::new(Mutex::new(None));
    let handler = Tofu {
        policy: KeyPolicy::Look,
        id: server_id(account),
        seen: Arc::clone(&seen),
        verdict: Arc::default(),
    };
    let ssh = Arc::new(client::Config::default());
    // The handler refuses the key on purpose, so the connect itself ends in an error whenever the key was seen
    let attempt = client::connect(ssh, (account.host.as_str(), account.port), handler).await;
    let fingerprint = seen.lock().ok().and_then(|mut slot| slot.take());
    // What the server showed decides, whatever the refused connect says
    match (fingerprint, attempt) {
        // The server showed its key: that is the answer
        (Some(fingerprint), _) => Ok(fingerprint),
        // The key exchange never got that far: the network or the protocol failed
        (None, Err(e)) => Err(PlatformError::Io(format!(
            "SSH connection failed: {}",
            ssh_kind(&e)
        ))),
        // A server that completes the exchange without showing a key cannot be trusted
        (None, Ok(_)) => Err(PlatformError::Io("SSH server showed no host key".into())),
    }
}

/// Connects, authenticates and opens the `sftp` subsystem.
async fn connect(
    account: &SftpAccount,
    config: &NativeSftpConfig,
    approved: Option<&str>,
) -> PlatformResult<(client::Handle<Tofu>, RawSftp)> {
    let verdict = Arc::new(Mutex::new(None));
    // The key the user approved wins over the client's own store
    let policy = match approved {
        Some(fingerprint) => KeyPolicy::Approved(fingerprint.to_owned()),
        None => KeyPolicy::FirstUse(Arc::clone(&config.trust)),
    };
    let handler = Tofu {
        policy,
        id: server_id(account),
        seen: Arc::default(),
        verdict: Arc::clone(&verdict),
    };
    let ssh = Arc::new(client::Config::default());
    let mut handle = client::connect(ssh, (account.host.as_str(), account.port), handler)
        .await
        .map_err(|e| {
            // A refused host key is a trust failure, everything else a network one
            verdict
                .lock()
                .ok()
                .and_then(|mut v| v.take())
                .unwrap_or_else(|| PlatformError::Io(format!("SSH connection failed: {}", ssh_kind(&e))))
        })?;
    let mut accepted = false;
    // A key is tried first; the password follows when it was not enough
    if let Some(path) = &account.private_key_path {
        // A file that is not there is a missing path, not a refused secret
        if !std::path::Path::new(path).is_file() {
            return Err(PlatformError::NotFound("SSH private key file".into()));
        }
        let key = russh::keys::load_secret_key(path, account.passphrase.as_deref())
            .map_err(|_| PlatformError::Permission("SSH private key could not be read".into()))?;
        let result = handle
            .authenticate_publickey(
                account.username.as_str(),
                PrivateKeyWithHashAlg::new(Arc::new(key), Some(HashAlg::Sha256)),
            )
            .await
            .map_err(|e| PlatformError::Io(format!("SSH login failed: {}", ssh_kind(&e))))?;
        accepted = result.success();
    }
    // Password login is the fallback when key login was not accepted or not offered
    if !accepted && let Some(password) = &account.password {
        let result = handle
            .authenticate_password(account.username.as_str(), password.as_str())
            .await
            .map_err(|e| PlatformError::Io(format!("SSH login failed: {}", ssh_kind(&e))))?;
        accepted = result.success();
    }
    // Wrong password or unknown key
    if !accepted {
        return Err(PlatformError::Permission("SSH login refused".into()));
    }
    let channel = handle
        .channel_open_session()
        .await
        .map_err(|e| PlatformError::Io(format!("SSH channel failed: {}", ssh_kind(&e))))?;
    channel
        .request_subsystem(true, "sftp")
        .await
        .map_err(|e| PlatformError::Io(format!("SFTP subsystem refused: {}", ssh_kind(&e))))?;
    let sftp = RawSftp::new(channel.into_stream())
        .await
        .map_err(|e| map_sftp(&e))?;
    Ok((handle, sftp))
}

/// A short, secret-free name of an SSH error.
fn ssh_kind(e: &russh::Error) -> &'static str {
    match e {
        russh::Error::IO(_) => "io",
        russh::Error::ConnectionTimeout | russh::Error::InactivityTimeout => "timeout",
        russh::Error::UnknownKey => "unknown key",
        russh::Error::Disconnect => "disconnected",
        _ => "protocol",
    }
}

/// Maps an SFTP error without echoing server text.
fn map_sftp(e: &SftpError) -> PlatformError {
    match e {
        SftpError::Status(s) => match s.status_code {
            StatusCode::NoSuchFile => PlatformError::NotFound("SFTP path".into()),
            StatusCode::PermissionDenied => PlatformError::Permission("SFTP permission denied".into()),
            _ => PlatformError::Io("SFTP request failed".into()),
        },
        SftpError::Timeout => PlatformError::Io("SFTP timed out".into()),
        _ => PlatformError::Io("SFTP I/O error".into()),
    }
}

/// True when the SFTP error is "no such file".
fn is_missing(e: &SftpError) -> bool {
    matches!(e, SftpError::Status(s) if s.status_code == StatusCode::NoSuchFile)
}

/// Where a session is in its life.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Open,
    /// A cancel or a broken link left the connection unusable.
    Broken,
    Closed,
}

/// A logged-in SFTP session with its runtime.
struct Session {
    runtime: Option<Runtime>,
    handle: Option<client::Handle<Tofu>>,
    sftp: Option<RawSftp>,
    cancel: Option<SharedCancel>,
    io_timeout: Duration,
    state: State,
}

impl Drop for Session {
    fn drop(&mut self) {
        // Dropping a runtime inside async code would block; this one is dropped from plain threads only
        self.sftp = None;
        self.handle = None;
        // Shut the runtime down without waiting for stuck tasks
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_background();
        }
    }
}

impl Session {
    /// The session may be used: open, not cancelled, not closed.
    fn usable(&self) -> PlatformResult<()> {
        match self.state {
            State::Open => Ok(()),
            State::Broken => Err(PlatformError::Invalid(
                "session unusable after a failure; connect again".into(),
            )),
            State::Closed => Err(PlatformError::Invalid("session closed".into())),
        }
    }

    /// Runs one SFTP request with the cancel token and the I/O limit.
    fn run<T>(&mut self, f: impl AsyncFnOnce(&RawSftp) -> PlatformResult<T>) -> PlatformResult<T> {
        self.usable()?;
        // A closed session has no runtime or client
        let (Some(rt), Some(sftp)) = (&self.runtime, &self.sftp) else {
            // Nothing to run the request on
            return Err(PlatformError::Invalid("session closed".into()));
        };
        let cancel = self.cancel.as_deref().map(|c| c as &dyn Cancel);
        let result = rt.block_on(guarded(cancel, self.io_timeout, f(sftp)));
        // A cancel or a lost link leaves requests in flight: the session is finished
        if link_lost(&result) {
            self.state = State::Broken;
        }
        result
    }
}

/// True when the result is a cancel or a dead link (not an ordinary server refusal).
fn link_lost<T>(result: &PlatformResult<T>) -> bool {
    match result {
        Err(PlatformError::Cancelled) => true,
        Err(PlatformError::Io(m)) => m != "SFTP request failed",
        _ => false,
    }
}

/// The parent folder of an absolute path.
fn parent_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(i) => path.get(..i).unwrap_or("/"),
    }
}

impl RemoteSession for Session {
    fn upload(
        &mut self,
        remote_path: &str,
        data: &[u8],
        progress: &mut dyn FnMut(u64),
    ) -> PlatformResult<()> {
        self.usable()?;
        check_path(remote_path)?;
        // A closed session has no runtime or client
        let (Some(rt), Some(sftp)) = (&self.runtime, &self.sftp) else {
            // Nothing to upload through
            return Err(PlatformError::Invalid("session closed".into()));
        };
        let cancel = self.cancel.as_deref().map(|c| c as &dyn Cancel);
        let limit = self.io_timeout;
        let result = rt.block_on(async {
            // A token that is already set sends nothing
            if cancel.is_some_and(|c| c.is_cancelled()) {
                return Err(PlatformError::Cancelled);
            }
            let mut file = guarded(cancel, limit, async {
                sftp.create(remote_path).await.map_err(|e| {
                    // A missing folder is NotFound of the folder, not of the file
                    if is_missing(&e) {
                        PlatformError::NotFound(parent_of(remote_path).to_owned())
                    } else {
                        map_sftp(&e)
                    }
                })
            })
            .await?;
            let mut sent = 0usize;
            // One iteration per chunk: write, then report
            for chunk in data.chunks(CHUNK) {
                guarded(cancel, limit, async {
                    file.write_all(chunk)
                        .await
                        .map_err(|_| PlatformError::Io("SFTP write failed".into()))
                })
                .await?;
                sent += chunk.len();
                progress(sent as u64);
            }
            // Closing flushes the last packets
            guarded(cancel, limit, async {
                file.shutdown()
                    .await
                    .map_err(|_| PlatformError::Io("SFTP close failed".into()))
            })
            .await
        });
        // A stop leaves the partial file on the server and the channel in an unknown state
        if link_lost(&result) {
            self.state = State::Broken;
        }
        result
    }

    fn list(&mut self, remote_path: &str) -> PlatformResult<Vec<RemoteEntry>> {
        check_path(remote_path)?;
        self.run(async |sftp| {
            let entries = sftp.read_dir(remote_path).await.map_err(|e| {
                // A missing folder is NotFound, everything else maps by kind
                if is_missing(&e) {
                    PlatformError::NotFound(remote_path.to_owned())
                } else {
                    map_sftp(&e)
                }
            })?;
            let mut out = Vec::new();
            // One iteration per directory entry; the folder itself and its parent are not children
            for entry in entries {
                let name = entry.file_name();
                // Skip the dot entries
                if name != "." && name != ".." {
                    let meta = entry.metadata();
                    let is_directory = entry.file_type().is_dir();
                    out.push(RemoteEntry {
                        name,
                        is_directory,
                        // Folders have no meaningful size
                        size: if is_directory { None } else { meta.size },
                        modified_ms: meta.mtime.map(|s| u64::from(s) * 1000),
                    });
                }
            }
            Ok(out)
        })
    }

    fn download(&mut self, remote_path: &str) -> PlatformResult<Vec<u8>> {
        check_path(remote_path)?;
        self.run(async |sftp| {
            // The file comes whole into memory
            sftp.read(remote_path).await.map_err(|e| {
                // A missing file is its own error so callers can tell it from a failed read
                if is_missing(&e) {
                    PlatformError::NotFound(remote_path.to_owned())
                } else {
                    map_sftp(&e)
                }
            })
        })
    }

    fn rename(&mut self, from: &str, to: &str) -> PlatformResult<()> {
        // Both names are checked before the server is asked
        check_path(from)?;
        check_path(to)?;
        self.run(async |sftp| {
            sftp.rename(from, to).await.map_err(|e| {
                // A missing source is reported by its own name
                if is_missing(&e) {
                    PlatformError::NotFound(from.to_owned())
                } else {
                    map_sftp(&e)
                }
            })
        })
    }

    fn mkdir(&mut self, remote_path: &str) -> PlatformResult<()> {
        check_path(remote_path)?;
        self.run(async |sftp| match sftp.create_dir(remote_path).await {
            Ok(()) => Ok(()),
            // Missing parent
            Err(e) if is_missing(&e) => Err(PlatformError::NotFound(parent_of(remote_path).to_owned())),
            // OpenSSH answers "failure" when the folder exists already, which is fine
            Err(e) => match sftp.metadata(remote_path).await {
                Ok(meta) if meta.is_dir() => Ok(()),
                _ => Err(map_sftp(&e)),
            },
        })
    }

    fn delete(&mut self, remote_path: &str) -> PlatformResult<()> {
        check_path(remote_path)?;
        // A root can never be deleted
        if remote_path == "/" {
            return Err(PlatformError::Invalid("the root cannot be deleted".into()));
        }
        self.run(async |sftp| {
            let meta = sftp.metadata(remote_path).await.map_err(|e| {
                // A missing target is NotFound, everything else maps by kind
                if is_missing(&e) {
                    PlatformError::NotFound(remote_path.to_owned())
                } else {
                    map_sftp(&e)
                }
            })?;
            // A folder goes with rmdir, which refuses a non-empty one
            if meta.is_dir() {
                sftp.remove_dir(remote_path)
                    .await
                    .map_err(|_| PlatformError::Invalid(format!("{remote_path} is not empty")))
            } else {
                sftp.remove_file(remote_path).await.map_err(|e| map_sftp(&e))
            }
        })
    }

    fn close(&mut self) -> PlatformResult<()> {
        // Closing twice is fine
        if self.state == State::Closed {
            return Ok(());
        }
        // Best effort: say goodbye while the link is still good
        if self.state == State::Open
            && let (Some(rt), Some(sftp)) = (&self.runtime, &self.sftp)
        {
            let _ = rt.block_on(guarded(None, Duration::from_secs(5), async {
                sftp.close().await.map_err(|e| map_sftp(&e))
            }));
        }
        self.sftp = None;
        self.handle = None;
        // Shut the runtime down without waiting for stuck tasks
        if let Some(rt) = self.runtime.take() {
            rt.shutdown_background();
        }
        self.state = State::Closed;
        Ok(())
    }
}
