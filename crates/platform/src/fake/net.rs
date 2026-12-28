//! Fakes for the network traits: replayed HTTP exchanges, FTP/SFTP servers, SMTP, the OAuth loopback and counters.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/fakes/{fake-http-client,recording-http}.ts`.
//! Messages built here name method and URL path only, never query strings, headers or bodies (they may hold secrets).

use super::lock;
use crate::error::{PlatformError, PlatformResult};
use crate::net::{
    FtpAccount, FtpClient, HttpClient, HttpOptions, HttpRequest, HttpResponse, InterfaceCounters,
    MailMessage, NetworkStats, OAuthCallback, OAuthRedirectReceiver, RedirectListener, RemoteEntry,
    RemoteSession, SftpAccount, SftpClient, SmtpAccount, SmtpClient,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_contracts::cancel::Cancel;

/// One recorded exchange the replay client expects and answers.
#[derive(Clone, Debug)]
pub struct Exchange {
    /// Expected method.
    pub method: String,
    /// Expected URL; compared without its query string unless `match_query` is set.
    pub url: String,
    /// Compare the query string too.
    pub match_query: bool,
    /// Expected body; `None` accepts any.
    pub body: Option<Vec<u8>>,
    /// What to answer: a response, or an error to simulate.
    pub outcome: Result<HttpResponse, PlatformError>,
    /// With `outcome` an error: fail after this many body bytes went out (`None` fails before sending).
    pub fail_after_bytes: Option<u64>,
    /// Progress granularity in bytes.
    pub chunk: usize,
}

impl Exchange {
    /// Expects `method url` and answers `status` with `body`.
    pub fn ok(method: &str, url: &str, status: u16, body: &[u8]) -> Self {
        Self {
            method: method.to_owned(),
            url: url.to_owned(),
            match_query: false,
            body: None,
            outcome: Ok(HttpResponse {
                status,
                headers: Vec::new(),
                body: body.to_vec(),
                url: url.to_owned(),
            }),
            fail_after_bytes: None,
            chunk: 4,
        }
    }

    /// Expects `method url` and fails with `error`.
    pub fn fail(method: &str, url: &str, error: PlatformError) -> Self {
        Self {
            outcome: Err(error),
            ..Self::ok(method, url, 0, b"")
        }
    }
}

/// `scheme://host/path` of a URL: the query and fragment dropped.
fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// Replays recorded exchanges in order; a request that differs from the next exchange fails with a diff.
#[derive(Clone, Default)]
pub struct ReplayHttpClient {
    queue: Arc<Mutex<std::collections::VecDeque<Exchange>>>,
}

impl ReplayHttpClient {
    /// Replays `exchanges` in order.
    pub fn new(exchanges: Vec<Exchange>) -> Self {
        Self {
            queue: Arc::new(Mutex::new(exchanges.into())),
        }
    }

    /// The exchanges that were never asked for (a test asserts this is empty).
    pub fn unused(&self) -> Vec<String> {
        lock(&self.queue)
            .iter()
            .map(|e| format!("{} {}", e.method, without_query(&e.url)))
            .collect()
    }
}

impl HttpClient for ReplayHttpClient {
    fn request(&self, request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // A relative URL can never be sent.
        if !request.url.contains("://") {
            // Reject before consuming a queued exchange.
            return Err(PlatformError::Invalid("relative URL".into()));
        }
        let cancelled = || options.cancel.is_some_and(|c| c.is_cancelled());
        // Honour a cancel that arrived before the request started.
        if cancelled() {
            // Nothing was sent, so the exchange stays queued.
            return Err(PlatformError::Cancelled);
        }
        let exchange = lock(&self.queue).pop_front().ok_or_else(|| {
            PlatformError::Invalid(format!(
                "unexpected request {} {}",
                request.method,
                without_query(&request.url)
            ))
        })?;
        // Diff: method, URL (query optional), then body when the exchange pins one.
        let (want_url, got_url) = if exchange.match_query {
            (exchange.url.as_str(), request.url.as_str())
        } else {
            (without_query(&exchange.url), without_query(&request.url))
        };
        // A different method or URL than scripted fails the test loudly.
        if exchange.method != request.method || want_url != got_url {
            // Name both sides so the mismatch is easy to read.
            return Err(PlatformError::Invalid(format!(
                "request mismatch: expected {} {want_url}, got {} {got_url}",
                exchange.method, request.method
            )));
        }
        // Only compare the body when the exchange pins one.
        if let Some(want) = &exchange.body {
            // Report the first differing byte to locate the difference.
            if *want != *request.body {
                return Err(PlatformError::Invalid(format!(
                    "body mismatch for {} {got_url}: expected {} bytes, got {} bytes (first difference at byte {})",
                    request.method,
                    want.len(),
                    request.body.len(),
                    want.iter()
                        .zip(request.body.iter())
                        .position(|(a, b)| a != b)
                        .unwrap_or(want.len().min(request.body.len()))
                )));
            }
        }
        // Simulate the body going out in chunks, with progress, cancellation and mid-upload failure.
        let total = request.body.len() as u64;
        let step = exchange.chunk.max(1) as u64;
        let mut sent = 0u64;
        // One iteration per uploaded chunk.
        while sent < total {
            sent = (sent + step).min(total);
            // A scripted failure can strike part-way through the upload.
            if let (Err(e), Some(limit)) = (&exchange.outcome, exchange.fail_after_bytes) {
                // Enough bytes went out: the connection breaks here.
                if sent >= limit {
                    // Surface the scripted error.
                    return Err(e.clone());
                }
            }
            // Progress is optional.
            if let Some(progress) = options.on_upload_progress {
                progress(sent, total);
            }
            // Cancelling mid-upload aborts the request.
            if cancelled() {
                // The rest of the body is never sent.
                return Err(PlatformError::Cancelled);
            }
        }
        let response = exchange.outcome?;
        // Then the response body comes in the same way.
        let rtotal = response.body.len() as u64;
        let mut received = 0u64;
        // One iteration per downloaded chunk.
        while received < rtotal {
            received = (received + step).min(rtotal);
            // Progress is optional.
            if let Some(progress) = options.on_download_progress {
                progress(received, Some(rtotal));
            }
            // Cancelling mid-download aborts the request.
            if cancelled() {
                // The caller never sees the partial response.
                return Err(PlatformError::Cancelled);
            }
        }
        Ok(response)
    }
}

/// One fake server for FTP and SFTP.
#[derive(Clone)]
struct Server {
    password: String,
    host_key: String,
    files: BTreeMap<String, Vec<u8>>,
    dirs: BTreeSet<String>,
}

/// How a connect judges the host key the server shows.
#[derive(Clone, Copy)]
enum HostKeyCheck<'a> {
    /// FTP: no host key.
    None,
    /// SFTP: the first key is remembered, a later different one is refused (X9).
    FirstUse,
    /// SFTP: exactly the fingerprint the user approved.
    Approved(&'a str),
}

/// Fake FTP and SFTP servers sharing one directory tree per host; SFTP trusts host keys on first use (X9).
#[derive(Clone, Default)]
pub struct FakeRemoteServers {
    servers: Arc<Mutex<BTreeMap<String, Server>>>,
    known_hosts: Arc<Mutex<BTreeMap<String, String>>>,
}

impl FakeRemoteServers {
    /// No servers: every host is unreachable.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a server that accepts `password` and shows `host_key`.
    pub fn add_server(&self, host: &str, password: &str, host_key: &str) {
        let mut dirs = BTreeSet::new();
        dirs.insert("/".to_owned());
        lock(&self.servers).insert(
            host.to_owned(),
            Server {
                password: password.to_owned(),
                host_key: host_key.to_owned(),
                files: BTreeMap::new(),
                dirs,
            },
        );
    }

    /// Changes the key a server shows (a man-in-the-middle, or a reinstall).
    pub fn set_host_key(&self, host: &str, key: &str) {
        if let Some(s) = lock(&self.servers).get_mut(host) {
            s.host_key = key.to_owned();
        }
    }

    /// The content of a remote file.
    pub fn file(&self, host: &str, path: &str) -> Option<Vec<u8>> {
        lock(&self.servers)
            .get(host)
            .and_then(|s| s.files.get(path).cloned())
    }

    fn open(
        &self,
        host: &str,
        password: &str,
        cancel: &dyn Cancel,
        check: HostKeyCheck<'_>,
    ) -> PlatformResult<Box<dyn RemoteSession>> {
        // A cancelled connect never reaches the server.
        if cancel.is_cancelled() {
            // Stop before any login attempt.
            return Err(PlatformError::Cancelled);
        }
        let servers = lock(&self.servers);
        let server = servers
            .get(host)
            .ok_or_else(|| PlatformError::Io(format!("cannot reach {host}")))?;
        // The key check of the handshake, by the way the caller wants it done.
        match check {
            // FTP shows no host key.
            HostKeyCheck::None => {}
            // SFTP: remember the key the first time, refuse a different one later.
            HostKeyCheck::FirstUse => {
                let mut known = lock(&self.known_hosts);
                // Compare the shown key with the remembered one.
                match known.get(host) {
                    Some(key) if *key != server.host_key => {
                        // A changed key is treated as a possible man-in-the-middle.
                        return Err(PlatformError::Permission(format!("host key of {host} changed")));
                    }
                    Some(_) => {}
                    None => {
                        known.insert(host.to_owned(), server.host_key.clone());
                    }
                }
            }
            // SFTP after the user approved a key: only that key passes and the remembered one is not asked.
            HostKeyCheck::Approved(approved) => {
                // Another key than the approved one is refused before any login.
                if approved != server.host_key {
                    return Err(PlatformError::Permission(format!("host key of {host} changed")));
                }
            }
        }
        // The key check comes first, as in a real SSH handshake.
        if server.password != password {
            // Wrong password is a permission failure, not an I/O one.
            return Err(PlatformError::Permission("login failed".into()));
        }
        Ok(Box::new(FakeRemoteSession {
            host: host.to_owned(),
            servers: Arc::clone(&self.servers),
            closed: false,
        }))
    }
}

impl FtpClient for FakeRemoteServers {
    fn connect(&self, account: &FtpAccount, cancel: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>> {
        self.open(&account.host, &account.password, cancel, HostKeyCheck::None)
    }
}

impl SftpClient for FakeRemoteServers {
    fn connect(&self, account: &SftpAccount, cancel: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>> {
        self.open(
            &account.host,
            account.password.as_deref().unwrap_or_default(),
            cancel,
            HostKeyCheck::FirstUse,
        )
    }

    fn host_key(&self, account: &SftpAccount, cancel: &dyn Cancel) -> PlatformResult<String> {
        // A cancelled look never reaches the server.
        if cancel.is_cancelled() {
            // Stop before the key exchange.
            return Err(PlatformError::Cancelled);
        }
        // The key the server shows; the remembered key is neither read nor changed and no login is tried.
        lock(&self.servers)
            .get(&account.host)
            .map(|server| server.host_key.clone())
            .ok_or_else(|| PlatformError::Io(format!("cannot reach {}", account.host)))
    }

    fn connect_trusting(
        &self,
        account: &SftpAccount,
        trusted: &str,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Box<dyn RemoteSession>> {
        self.open(
            &account.host,
            account.password.as_deref().unwrap_or_default(),
            cancel,
            HostKeyCheck::Approved(trusted),
        )
    }
}

struct FakeRemoteSession {
    host: String,
    servers: Arc<Mutex<BTreeMap<String, Server>>>,
    closed: bool,
}

/// The parent of an absolute remote path.
fn parent_of(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(i) => path.get(..i).unwrap_or("/"),
    }
}

impl FakeRemoteSession {
    fn with<T>(&self, f: impl FnOnce(&mut Server) -> PlatformResult<T>) -> PlatformResult<T> {
        // Any use after close is a caller bug.
        if self.closed {
            // Mirror a dropped connection.
            return Err(PlatformError::Invalid("session closed".into()));
        }
        // Lock the shared tree for the duration of the closure.
        let mut servers = lock(&self.servers);
        let server = servers
            .get_mut(&self.host)
            .ok_or_else(|| PlatformError::Io("server gone".into()))?;
        f(server)
    }
}

/// Remote paths must be absolute.
fn absolute(path: &str) -> PlatformResult<()> {
    // A leading slash is what makes a remote path absolute.
    if path.starts_with('/') {
        Ok(())
    } else {
        Err(PlatformError::Invalid(format!(
            "remote path {path:?} is not absolute"
        )))
    }
}

impl RemoteSession for FakeRemoteSession {
    fn upload(
        &mut self,
        remote_path: &str,
        data: &[u8],
        progress: &mut dyn FnMut(u64),
    ) -> PlatformResult<()> {
        absolute(remote_path)?;
        self.with(|s| {
            // The folder must exist; upload never creates parents.
            if !s.dirs.contains(parent_of(remote_path)) {
                return Err(PlatformError::NotFound(parent_of(remote_path).to_owned()));
            }
            s.files.insert(remote_path.to_owned(), data.to_vec());
            Ok(())
        })?;
        // Report progress in fixed steps, ending at the total.
        let total = data.len() as u64;
        let mut sent = 0;
        // One iteration per reported step.
        while sent < total {
            sent = (sent + 4).min(total);
            progress(sent);
        }
        Ok(())
    }

    fn list(&mut self, remote_path: &str) -> PlatformResult<Vec<RemoteEntry>> {
        absolute(remote_path)?;
        self.with(|s| {
            // Listing a missing folder fails.
            if !s.dirs.contains(remote_path) {
                // Report the folder that was asked for.
                return Err(PlatformError::NotFound(remote_path.to_owned()));
            }
            let mut out = Vec::new();
            // Direct children only: a file or directory whose parent is the listed folder.
            for (name, is_directory) in s
                .files
                .keys()
                .map(|k| (k.as_str(), false))
                .chain(s.dirs.iter().map(|d| (d.as_str(), true)))
            {
                // The root is nobody's child.
                if name != "/" && parent_of(name) == remote_path {
                    out.push(RemoteEntry {
                        name: name.rsplit('/').next().unwrap_or(name).to_owned(),
                        is_directory,
                        size: s.files.get(name).map(|f| f.len() as u64),
                        modified_ms: None,
                    });
                }
            }
            Ok(out)
        })
    }

    fn mkdir(&mut self, remote_path: &str) -> PlatformResult<()> {
        absolute(remote_path)?;
        self.with(|s| {
            // A missing parent is an error; an existing folder is fine.
            if !s.dirs.contains(parent_of(remote_path)) {
                return Err(PlatformError::NotFound(parent_of(remote_path).to_owned()));
            }
            s.dirs.insert(remote_path.to_owned());
            Ok(())
        })
    }

    fn delete(&mut self, remote_path: &str) -> PlatformResult<()> {
        absolute(remote_path)?;
        self.with(|s| {
            // A file is simply removed.
            if s.files.remove(remote_path).is_some() {
                // Done: nothing else to check.
                return Ok(());
            }
            // Otherwise it must be a directory.
            if s.dirs.contains(remote_path) {
                // Only empty directories can go.
                let busy = s
                    .files
                    .keys()
                    .chain(s.dirs.iter())
                    .any(|k| k != remote_path && parent_of(k) == remote_path);
                // A non-empty folder and the root are protected.
                if busy || remote_path == "/" {
                    return Err(PlatformError::Invalid(format!("{remote_path} is not empty")));
                }
                s.dirs.remove(remote_path);
                // Directory removed.
                return Ok(());
            }
            // Neither a file nor a folder.
            Err(PlatformError::NotFound(remote_path.to_owned()))
        })
    }

    fn download(&mut self, remote_path: &str) -> PlatformResult<Vec<u8>> {
        absolute(remote_path)?;
        self.with(|s| {
            // Only files have content; anything else is not there
            s.files
                .get(remote_path)
                .cloned()
                .ok_or_else(|| PlatformError::NotFound(remote_path.to_owned()))
        })
    }

    fn rename(&mut self, from: &str, to: &str) -> PlatformResult<()> {
        absolute(from)?;
        absolute(to)?;
        self.with(|s| {
            // The target folder must exist
            if !s.dirs.contains(parent_of(to)) {
                return Err(PlatformError::NotFound(parent_of(to).to_owned()));
            }
            // A file moves with its content
            if let Some(bytes) = s.files.remove(from) {
                s.files.insert(to.to_owned(), bytes);
                return Ok(());
            }
            // A folder moves with everything below it
            if s.dirs.remove(from) {
                let prefix = format!("{from}/");
                let moved: Vec<String> = s
                    .files
                    .keys()
                    .filter(|k| k.starts_with(&prefix))
                    .cloned()
                    .collect();
                // Every file below changes its prefix
                for key in moved {
                    // A key that was listed may have gone meanwhile; only live ones move
                    if let Some(bytes) = s.files.remove(&key) {
                        s.files.insert(format!("{to}/{}", &key[prefix.len()..]), bytes);
                    }
                }
                let nested: Vec<String> = s
                    .dirs
                    .iter()
                    .filter(|d| d.starts_with(&prefix))
                    .cloned()
                    .collect();
                // Every folder below changes its prefix too
                for dir in nested {
                    s.dirs.remove(&dir);
                    s.dirs.insert(format!("{to}/{}", &dir[prefix.len()..]));
                }
                s.dirs.insert(to.to_owned());
                return Ok(()); // the whole folder is renamed
            }
            // Neither a file nor a folder
            Err(PlatformError::NotFound(from.to_owned()))
        })
    }

    fn close(&mut self) -> PlatformResult<()> {
        self.closed = true;
        Ok(())
    }
}

/// Records sent mail; wrong credentials are `Permission`.
#[derive(Clone, Default)]
pub struct FakeSmtp {
    sent: Arc<Mutex<Vec<MailMessage>>>,
    password: Arc<Mutex<Option<String>>>,
}

impl FakeSmtp {
    /// Accepts any account.
    pub fn new() -> Self {
        Self::default()
    }

    /// Requires `password` from now on.
    pub fn require_password(&self, password: &str) {
        *lock(&self.password) = Some(password.to_owned());
    }

    /// Mails sent so far.
    pub fn sent(&self) -> Vec<MailMessage> {
        lock(&self.sent).clone()
    }
}

impl SmtpClient for FakeSmtp {
    fn send(&self, mail: &MailMessage, account: &SmtpAccount, cancel: &dyn Cancel) -> PlatformResult<()> {
        // A cancelled send records nothing.
        if cancel.is_cancelled() {
            // Stop before validating.
            return Err(PlatformError::Cancelled);
        }
        // A mail needs a sender and at least one recipient.
        if mail.from.trim().is_empty() || mail.to.is_empty() {
            // Same failure a real server would give.
            return Err(PlatformError::Invalid(
                "mail needs a sender and a recipient".into(),
            ));
        }
        // Credentials are only checked when the test required a password.
        if let Some(want) = &*lock(&self.password) {
            // A different password is rejected.
            if account.password.as_ref() != Some(want) {
                // Not recorded as sent.
                return Err(PlatformError::Permission("SMTP login failed".into()));
            }
        }
        lock(&self.sent).push(mail.clone());
        Ok(())
    }
}

/// A loopback receiver whose callbacks the test delivers.
#[derive(Clone, Default)]
pub struct FakeRedirectReceiver {
    senders: Arc<Mutex<Vec<Sender<OAuthCallback>>>>,
}

impl FakeRedirectReceiver {
    /// No listener yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Delivers `callback` to the most recently started listener; false when there is none.
    pub fn deliver(&self, callback: OAuthCallback) -> bool {
        match lock(&self.senders).last() {
            Some(tx) => tx.send(callback).is_ok(),
            None => false,
        }
    }
}

struct FakeListener {
    port: u16,
    rx: Receiver<OAuthCallback>,
    closed: bool,
}

impl OAuthRedirectReceiver for FakeRedirectReceiver {
    fn start(&self) -> PlatformResult<Box<dyn RedirectListener>> {
        let (tx, rx) = channel();
        let mut senders = lock(&self.senders);
        // A distinct port per listener, as a random free port would be.
        let port = 40_000 + u16::try_from(senders.len()).unwrap_or(0);
        senders.push(tx);
        Ok(Box::new(FakeListener {
            port,
            rx,
            closed: false,
        }))
    }
}

impl RedirectListener for FakeListener {
    fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    fn wait_for_callback(&mut self, state: &str, cancel: &dyn Cancel) -> PlatformResult<OAuthCallback> {
        // Waiting on a closed listener is a caller bug.
        if self.closed {
            // The port is already released.
            return Err(PlatformError::Invalid("listener closed".into()));
        }
        // Keep polling until a callback, a cancel or a disconnect.
        loop {
            // Poll so a cancel token stops the wait.
            if cancel.is_cancelled() {
                return Err(PlatformError::Cancelled);
            }
            // Wait briefly for the test to deliver a callback.
            match self.rx.recv_timeout(Duration::from_millis(10)) {
                Ok(callback) => {
                    // A callback for another request is rejected: this is the CSRF check.
                    // Either way the wait ends here.
                    return if callback.state == state {
                        Ok(callback)
                    } else {
                        Err(PlatformError::Permission("OAuth state mismatch".into()))
                    };
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                // The sender is gone, so no callback can ever arrive.
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(PlatformError::Cancelled),
            }
        }
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Counters the test sets.
#[derive(Clone, Default)]
pub struct FakeNetworkStats {
    counters: Arc<Mutex<Vec<InterfaceCounters>>>,
}

impl FakeNetworkStats {
    /// Replaces the counters.
    pub fn set(&self, counters: Vec<InterfaceCounters>) {
        *lock(&self.counters) = counters;
    }
}

impl NetworkStats for FakeNetworkStats {
    fn counters(&self) -> PlatformResult<Vec<InterfaceCounters>> {
        Ok(lock(&self.counters).clone())
    }
}
