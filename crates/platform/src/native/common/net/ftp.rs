//! FTP and FTPS (explicit and implicit) on `suppaftp` with rustls (ADR 0007), certificates trusted on first use (ADR 0017).
//!
//! Original: `ShareX.UploadersLib/FileUploaders/FTP.cs` and `FTPSClient`. Ported from `$TS ftp-client.ts`.
//!
//! One job uses one session; after a cancelled transfer the control channel answers `426`, so the session is
//! finished and the next job connects again. Messages carry the FTP status code at most, never a path, user name or
//! password.
#![allow(clippy::wildcard_enum_match_arm)] // matches on the external clients' non-exhaustive status and error enums

use super::remote::{SharedCancel, SliceBody, check_path};
use super::trust::{MemoryTrustStore, TrustStore, tofu};
use super::watch::run_cancellable;
use crate::error::{PlatformError, PlatformResult};
use crate::net::{FtpAccount, FtpClient, FtpSecurity, RemoteEntry, RemoteSession};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};
use std::net::ToSocketAddrs;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use suppaftp::list::ListParser;
use suppaftp::types::FileType;
use suppaftp::{FtpError, RustlsConnector, RustlsFtpStream};
use sx_contracts::cancel::Cancel;

/// Settings of the native FTP client.
#[derive(Clone)]
pub struct NativeFtpConfig {
    /// Longest wait for the TCP connection.
    pub connect_timeout: Duration,
    /// Longest silence on the control channel before a call fails.
    pub io_timeout: Duration,
    /// Where FTPS certificates are remembered (ADR 0017).
    pub trust: Arc<dyn TrustStore>,
}

impl Default for NativeFtpConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(15),
            io_timeout: Duration::from_secs(60),
            trust: Arc::new(MemoryTrustStore::default()),
        }
    }
}

/// The native FTP/FTPS client.
pub struct NativeFtpClient {
    config: NativeFtpConfig,
}

impl NativeFtpClient {
    /// A client with `config`.
    pub fn new(config: NativeFtpConfig) -> Self {
        Self { config }
    }

    /// Connects and logs in; `cancel` stays with the session, so `upload` stops mid-transfer too.
    pub fn connect_cancellable(
        &self,
        account: &FtpAccount,
        cancel: SharedCancel,
    ) -> PlatformResult<Box<dyn RemoteSession>> {
        // A cancel that is set stops the connect; a later one stops the transfers of the session
        let session = self.open(account, &*cancel)?;
        Ok(Box::new(FtpSession {
            cancel: Some(cancel),
            ..session
        }))
    }

    /// Connects on a worker so the cancel token is honoured while the server is silent.
    fn open(&self, account: &FtpAccount, cancel: &dyn Cancel) -> PlatformResult<FtpSession> {
        // Fail on a malformed account before any I/O
        if account.host.trim().is_empty() || account.port == 0 {
            return Err(PlatformError::Invalid("FTP host or port".into()));
        }
        let account = account.clone();
        let config = self.config.clone();
        run_cancellable(cancel, move || connect(&account, &config))
    }
}

impl FtpClient for NativeFtpClient {
    fn connect(&self, account: &FtpAccount, cancel: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>> {
        // The trait only lends the token, so only the connect can be cancelled through it
        Ok(Box::new(self.open(account, cancel)?))
    }
}

/// SHA-256 of a certificate as lowercase hex.
fn fingerprint(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// What the certificate check decided; read after a failed handshake to tell a changed certificate from a bad link.
type Verdict = Arc<Mutex<Option<PlatformError>>>;

/// Accepts the certificate pinned for this server, pins it on first use, refuses any other one.
struct PinVerifier {
    store: Arc<dyn TrustStore>,
    id: String,
    algorithms: WebPkiSupportedAlgorithms,
    verdict: Verdict,
}

impl std::fmt::Debug for PinVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PinVerifier")
    }
}

impl ServerCertVerifier for PinVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        // Trust on first use: pin the fingerprint or compare it with the pinned one
        match tofu(&*self.store, &self.id, &fingerprint(end_entity.as_ref())) {
            Ok(()) => Ok(ServerCertVerified::assertion()),
            // Keep the typed reason; rustls only carries text
            Err(e) => {
                // A poisoned lock just loses the typed reason, the refusal still stands
                if let Ok(mut slot) = self.verdict.lock() {
                    *slot = Some(e);
                }
                Err(rustls::Error::General("server certificate refused".into()))
            }
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// The TLS connector of one FTPS connection and the slot that reports why a certificate was refused.
fn tls_connector(
    config: &NativeFtpConfig,
    account: &FtpAccount,
) -> PlatformResult<(RustlsConnector, Verdict)> {
    // The ring provider signs and verifies; the verdict slot is shared with the verifier
    let provider: Arc<CryptoProvider> = Arc::new(rustls::crypto::ring::default_provider());
    let verdict: Verdict = Arc::default();
    // Pins are keyed per scheme, host and port
    let verifier = PinVerifier {
        store: Arc::clone(&config.trust),
        id: format!("ftps://{}:{}", account.host, account.port),
        algorithms: provider.signature_verification_algorithms,
        verdict: Arc::clone(&verdict),
    };
    // Certificate checking is replaced by the pin verifier, since FTP servers rarely have CA certificates
    let tls = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| PlatformError::Io("FTP TLS setup failed".into()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    Ok((RustlsConnector::from(Arc::new(tls)), verdict))
}

/// Opens the control connection, secures it, logs in and switches to binary.
fn connect(account: &FtpAccount, config: &NativeFtpConfig) -> PlatformResult<FtpSession> {
    let target = format!("{}:{}", account.host, account.port);
    let (connector, verdict) = tls_connector(config, account)?;
    // The security mode decides how the control channel is opened
    let stream = match account.secure {
        // TLS from the first byte
        FtpSecurity::Implicit => {
            RustlsFtpStream::connect_secure_implicit(target.as_str(), connector, &account.host)
        }
        // Plain, then (explicit) upgraded with AUTH TLS
        FtpSecurity::None | FtpSecurity::Explicit => {
            let plain = connect_plain(&target, config.connect_timeout);
            // Only explicit mode upgrades; plain FTP stays as it is
            plain.and_then(|s| match account.secure {
                FtpSecurity::Explicit => s.into_secure(connector, &account.host),
                _ => Ok(s),
            })
        }
    };
    let mut stream = stream.map_err(|e| {
        // A refused certificate is a trust failure, not a network one
        if let Some(reason) = verdict.lock().ok().and_then(|mut v| v.take()) {
            return reason;
        }
        map_error(&e)
    })?;
    // Bound every wait on the control channel
    let timeout = Some(config.io_timeout);
    let _ = stream.get_ref().set_read_timeout(timeout);
    let _ = stream.get_ref().set_write_timeout(timeout);
    // Active mode asks the server to connect back (the caller chose it)
    if !account.passive {
        stream = stream.active_mode(config.io_timeout);
    }
    stream
        .login(account.username.as_str(), account.password.as_str())
        .map_err(|e| login_error(&e))?;
    // Images must not be touched by the CRLF conversion of ASCII mode
    stream
        .transfer_type(FileType::Binary)
        .map_err(|e| map_error(&e))?;
    Ok(FtpSession {
        stream,
        cancel: None,
        state: State::Open,
    })
}

/// A plain TCP connection to the first address that answers.
fn connect_plain(target: &str, timeout: Duration) -> Result<RustlsFtpStream, FtpError> {
    let addrs = target.to_socket_addrs().map_err(FtpError::ConnectionError)?;
    let mut last = FtpError::ConnectionError(std::io::Error::from(std::io::ErrorKind::NotFound));
    // One iteration per resolved address (IPv6 and IPv4 of the same name)
    for addr in addrs {
        // The first address that connects wins, otherwise the last error is kept
        match RustlsFtpStream::connect_timeout(addr, timeout) {
            Ok(s) => return Ok(s),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// An FTP answer to the login: a refusal is `Permission`.
fn login_error(e: &FtpError) -> PlatformError {
    match e {
        // 530 not logged in, 430 invalid credentials, 332 account needed
        FtpError::UnexpectedResponse(r) if matches!(r.status.code(), 530 | 430 | 332 | 331 | 421) => {
            PlatformError::Permission("FTP login refused".into())
        }
        other => map_error(other),
    }
}

/// Maps a library error to a platform one without echoing server text.
fn map_error(e: &FtpError) -> PlatformError {
    match e {
        FtpError::ConnectionError(io) => PlatformError::Io(format!("FTP connection: {}", io.kind())),
        FtpError::SecureError(_) => PlatformError::Io("FTP TLS handshake failed".into()),
        FtpError::UnexpectedResponse(r) => match r.status.code() {
            530 | 532 => PlatformError::Permission("FTP not logged in".into()),
            550 | 450 => PlatformError::NotFound("FTP path".into()),
            code => PlatformError::Io(format!("FTP server answered {code}")),
        },
        FtpError::BadResponse | FtpError::InvalidAddress(_) => PlatformError::Io("FTP bad response".into()),
        FtpError::DataConnectionAlreadyOpen => PlatformError::Invalid("FTP data connection busy".into()),
    }
}

/// Where a session is in its life.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Open,
    /// A cancel or a broken link left the control channel unusable.
    Broken,
    Closed,
}

/// A logged-in FTP control connection.
struct FtpSession {
    stream: RustlsFtpStream,
    cancel: Option<SharedCancel>,
    state: State,
}

impl FtpSession {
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

    /// True when the directory exists (the probe the error mapping relies on).
    fn is_dir(&mut self, path: &str) -> bool {
        self.stream.cwd(path).is_ok()
    }

    /// Marks the session broken when the failure was the link and not an FTP answer.
    fn note(&mut self, e: &FtpError) {
        if matches!(
            e,
            FtpError::ConnectionError(_) | FtpError::SecureError(_) | FtpError::BadResponse
        ) {
            self.state = State::Broken;
        }
    }
}

/// The parent folder of an absolute path.
fn parent_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(i) => path.get(..i).unwrap_or("/"),
    }
}

impl RemoteSession for FtpSession {
    fn upload(
        &mut self,
        remote_path: &str,
        data: &[u8],
        progress: &mut dyn FnMut(u64),
    ) -> PlatformResult<()> {
        self.usable()?;
        check_path(remote_path)?;
        // A token that is already set sends nothing
        if self.cancel.as_ref().is_some_and(|c| c.is_cancelled()) {
            return Err(PlatformError::Cancelled);
        }
        let mut body = SliceBody::new(data, progress, self.cancel.as_ref());
        let result = self.stream.put_file(remote_path, &mut body);
        let cancelled = body.cancelled;
        // Success, a cancelled transfer, or a refusal each map to their own error
        match result {
            Ok(_) => Ok(()),
            // The server keeps the partial file; the control channel needs a new connection
            Err(_) if cancelled => {
                self.state = State::Broken;
                Err(PlatformError::Cancelled)
            }
            // 550/553: the folder is missing or the server refuses; tell them apart
            Err(FtpError::UnexpectedResponse(r)) if matches!(r.status.code(), 550 | 553) => {
                // The parent exists, so the server refuses the write itself
                if self.is_dir(parent_of(remote_path)) {
                    Err(PlatformError::Permission("FTP upload refused".into()))
                } else {
                    Err(PlatformError::NotFound(parent_of(remote_path).to_owned()))
                }
            }
            Err(e) => {
                self.note(&e);
                Err(map_error(&e))
            }
        }
    }

    fn list(&mut self, remote_path: &str) -> PlatformResult<Vec<RemoteEntry>> {
        self.usable()?;
        check_path(remote_path)?;
        // A folder that cannot be entered does not exist (or is not ours to read)
        if let Err(e) = self.stream.cwd(remote_path) {
            self.note(&e);
            // A server answer means "no such folder"; anything else is a transport error
            return Err(match e {
                FtpError::UnexpectedResponse(_) => PlatformError::NotFound(remote_path.to_owned()),
                other => map_error(&other),
            });
        }
        // MLSD is exact; servers without it answer with LIST in the Unix or DOS layout
        // `machine` records which layout the lines have
        let (lines, machine) = match self.stream.mlsd(None) {
            Ok(lines) => (lines, true),
            Err(FtpError::UnexpectedResponse(_)) => {
                (self.stream.list(None).map_err(|e| map_error(&e))?, false)
            }
            Err(e) => {
                self.note(&e);
                // A transport failure cannot be listed around
                return Err(map_error(&e));
            }
        };
        let mut out = Vec::new();
        // One iteration per listing line; lines that are not entries ("total 0") are skipped
        for line in &lines {
            // Pick the parser that matches the listing layout
            let parsed = if machine {
                ListParser::parse_mlsd(line)
            } else {
                ListParser::parse_posix(line).or_else(|_| ListParser::parse_dos(line))
            };
            // Unparseable lines are dropped
            if let Ok(file) = parsed {
                let name = file.name();
                // The folder itself and its parent are not children
                if !matches!(name, "." | "..") && !name.is_empty() {
                    out.push(RemoteEntry {
                        name: name.to_owned(),
                        is_directory: file.is_directory(),
                        // Folders have no meaningful size
                        size: (!file.is_directory()).then(|| file.size() as u64),
                        modified_ms: file
                            .modified()
                            .duration_since(std::time::UNIX_EPOCH)
                            .ok()
                            .and_then(|d| u64::try_from(d.as_millis()).ok()),
                    });
                }
            }
        }
        Ok(out)
    }

    fn download(&mut self, remote_path: &str) -> PlatformResult<Vec<u8>> {
        self.usable()?;
        check_path(remote_path)?;
        // The file comes whole into memory (the browser downloads one file at a time)
        match self.stream.retr_as_buffer(remote_path) {
            Ok(cursor) => Ok(cursor.into_inner()),
            // A server answer means the file is not there (or not readable)
            Err(FtpError::UnexpectedResponse(_)) => Err(PlatformError::NotFound(remote_path.to_owned())),
            Err(e) => {
                self.note(&e);
                Err(map_error(&e))
            }
        }
    }

    fn rename(&mut self, from: &str, to: &str) -> PlatformResult<()> {
        self.usable()?;
        check_path(from)?;
        check_path(to)?;
        // RNFR/RNTO; the server refuses when the source is missing
        match self.stream.rename(from, to) {
            Ok(()) => Ok(()),
            Err(FtpError::UnexpectedResponse(_)) => Err(PlatformError::NotFound(from.to_owned())),
            Err(e) => {
                self.note(&e);
                Err(map_error(&e))
            }
        }
    }

    fn mkdir(&mut self, remote_path: &str) -> PlatformResult<()> {
        self.usable()?;
        check_path(remote_path)?;
        // Created, or refused for a reason that is worked out below
        match self.stream.mkdir(remote_path) {
            Ok(()) => Ok(()),
            // Refused: it exists already (fine), the parent is missing, or the server forbids it
            Err(FtpError::UnexpectedResponse(_)) => {
                // Probe the folder and its parent to tell the refusals apart
                if self.is_dir(remote_path) {
                    Ok(())
                } else if !self.is_dir(parent_of(remote_path)) {
                    Err(PlatformError::NotFound(parent_of(remote_path).to_owned()))
                } else {
                    Err(PlatformError::Permission("FTP mkdir refused".into()))
                }
            }
            Err(e) => {
                self.note(&e);
                Err(map_error(&e))
            }
        }
    }

    fn delete(&mut self, remote_path: &str) -> PlatformResult<()> {
        self.usable()?;
        check_path(remote_path)?;
        // A root can never be deleted
        if remote_path == "/" {
            return Err(PlatformError::Invalid("the root cannot be deleted".into()));
        }
        // A file first, then an (empty) directory
        match self.stream.rm(remote_path) {
            // Deleted as a file: done
            Ok(()) => return Ok(()),
            Err(FtpError::UnexpectedResponse(_)) => {}
            Err(e) => {
                self.note(&e);
                // Transport failure: no point trying the directory form
                return Err(map_error(&e));
            }
        }
        // Not a file, so try removing it as a directory
        match self.stream.rmdir(remote_path) {
            Ok(()) => Ok(()),
            Err(FtpError::UnexpectedResponse(_)) => {
                // Both refused: a directory that is not empty, or nothing there
                if self.is_dir(remote_path) {
                    Err(PlatformError::Invalid(format!("{remote_path} is not empty")))
                } else {
                    Err(PlatformError::NotFound(remote_path.to_owned()))
                }
            }
            Err(e) => {
                self.note(&e);
                Err(map_error(&e))
            }
        }
    }

    fn close(&mut self) -> PlatformResult<()> {
        // Closing twice is fine
        if self.state == State::Closed {
            return Ok(());
        }
        // A broken channel cannot say goodbye; QUIT is best effort
        if self.state == State::Open {
            let _ = self.stream.quit();
        }
        self.state = State::Closed;
        Ok(())
    }
}
