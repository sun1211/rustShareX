//! Network traits: `HttpClient`, `FtpClient`, `SftpClient`, `SmtpClient`, `OAuthRedirectReceiver`, `NetworkStats`
//! (architect §7.11). Called from jobs only.
//!
//! Original: `HttpClient`/`WebClient` wrappers in `ShareX.UploadersLib`, `FTP`, `SFTP`, `Email`, `OAuthListener`.
//! Ported from: `$TS packages/core/src/interfaces/{network,remote-storage}.ts`. Secrets in requests and accounts never
//! reach an error message or a log line.

use crate::error::PlatformResult;
use std::sync::Arc;
use sx_contracts::cancel::Cancel;

/// An HTTP request. The body is in memory; streaming bodies arrive with the native client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpRequest {
    /// `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD` or `OPTIONS`.
    pub method: String,
    /// Absolute URL.
    pub url: String,
    /// Headers in send order.
    pub headers: Vec<(String, String)>,
    /// Request body. It is shared: cloning a request copies no bytes.
    pub body: Arc<Vec<u8>>,
    /// Timeout; `None` uses the client default.
    pub timeout_ms: Option<u64>,
    /// Follow redirects (default true in the native client).
    pub follow_redirects: bool,
}

/// An HTTP response. A 4xx or 5xx status is data, not an error.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpResponse {
    /// Status code.
    pub status: u16,
    /// Headers as received.
    pub headers: Vec<(String, String)>,
    /// Body bytes.
    pub body: Vec<u8>,
    /// Final URL after redirects.
    pub url: String,
}

/// Progress and cancellation of one request.
#[derive(Default)]
pub struct HttpOptions<'a> {
    /// Called with (bytes sent, total) while the body goes out; the last call has sent == total.
    pub on_upload_progress: Option<&'a (dyn Fn(u64, u64) + Sync)>,
    /// Called with (bytes received, total when known) while the body comes in.
    pub on_download_progress: Option<&'a (dyn Fn(u64, Option<u64>) + Sync)>,
    /// Cancels the request: the call returns `Cancelled`.
    pub cancel: Option<&'a (dyn Cancel + Sync)>,
    /// The largest slice of a body handed out per read, so progress and cancel have this grain; `None` is 64 KiB.
    /// Original: `Uploader.BufferSize` (`BufferSizePower`).
    pub chunk_size: Option<usize>,
}

/// Sends HTTP requests.
pub trait HttpClient: Send + Sync {
    /// Sends `request`; transport failures are `Io`, a set cancel token is `Cancelled`, a relative URL `Invalid`.
    fn request(&self, request: &HttpRequest, options: &HttpOptions<'_>) -> PlatformResult<HttpResponse>;
}

/// One entry of a remote directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteEntry {
    /// Name without path.
    pub name: String,
    /// True for directories.
    pub is_directory: bool,
    /// Size in bytes, when the server tells.
    pub size: Option<u64>,
    /// Last modification as epoch milliseconds, when the server tells.
    pub modified_ms: Option<u64>,
}

/// A connected FTP or SFTP session.
pub trait RemoteSession: Send {
    /// Uploads `data` to `remote_path`, creating nothing above it; calls `progress` with bytes sent so far.
    fn upload(&mut self, remote_path: &str, data: &[u8], progress: &mut dyn FnMut(u64))
    -> PlatformResult<()>;
    /// Lists a directory; `NotFound` when it does not exist.
    fn list(&mut self, remote_path: &str) -> PlatformResult<Vec<RemoteEntry>>;
    /// Creates a directory (and a missing parent is `NotFound`); an existing one is fine.
    fn mkdir(&mut self, remote_path: &str) -> PlatformResult<()>;
    /// Reads a whole file; a missing one is `NotFound`.
    fn download(&mut self, remote_path: &str) -> PlatformResult<Vec<u8>>;
    /// Renames or moves a file or directory; a missing source is `NotFound`.
    fn rename(&mut self, from: &str, to: &str) -> PlatformResult<()>;
    /// Deletes a file or empty directory; a missing one is `NotFound`.
    fn delete(&mut self, remote_path: &str) -> PlatformResult<()>;
    /// Closes the session; closing twice is fine, any other call afterwards is `Invalid`.
    fn close(&mut self) -> PlatformResult<()>;
}

/// FTP transport security.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FtpSecurity {
    /// Plain FTP.
    None,
    /// FTPS, upgrade with AUTH TLS.
    Explicit,
    /// FTPS, TLS from the first byte.
    Implicit,
}

/// An FTP account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FtpAccount {
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// User name.
    pub username: String,
    /// Password (kept out of `Debug`-based logs by callers; never logged).
    pub password: String,
    /// Transport security.
    pub secure: FtpSecurity,
    /// Passive mode.
    pub passive: bool,
}

/// Connects to FTP servers.
pub trait FtpClient: Send + Sync {
    /// Connects and logs in; a wrong password is `Permission`, an unreachable host `Io`.
    fn connect(&self, account: &FtpAccount, cancel: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>>;
}

/// An SFTP account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SftpAccount {
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// User name.
    pub username: String,
    /// Password, when used.
    pub password: Option<String>,
    /// Private key file, when used.
    pub private_key_path: Option<String>,
    /// Key passphrase.
    pub passphrase: Option<String>,
}

/// Connects to SFTP servers; host keys are trusted on first use (X9).
pub trait SftpClient: Send + Sync {
    /// Connects; a host whose key differs from the remembered one is `Permission`.
    fn connect(&self, account: &SftpAccount, cancel: &dyn Cancel) -> PlatformResult<Box<dyn RemoteSession>>;

    /// The fingerprint of the host key the server shows (`SHA256:` and the unpadded base64, as `ssh-keygen -l` prints it),
    /// from the key exchange alone: the connection is refused before any login, so no credential is sent. An unreachable
    /// host is `Io`; the host and port are checked first (`Invalid`).
    fn host_key(&self, account: &SftpAccount, cancel: &dyn Cancel) -> PlatformResult<String>;

    /// Connects accepting exactly the host key `trusted` (a fingerprint the user approved, as [`Self::host_key`] returns it)
    /// and not the client's own remembered key; a server that shows another key is `Permission` before any login.
    fn connect_trusting(
        &self,
        account: &SftpAccount,
        trusted: &str,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Box<dyn RemoteSession>>;
}

/// A file attached to a mail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MailAttachment {
    /// Name shown to the reader.
    pub file_name: String,
    /// Content.
    pub data: Vec<u8>,
}

/// One mail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailMessage {
    /// Sender address.
    pub from: String,
    /// Recipient addresses; at least one.
    pub to: Vec<String>,
    /// Subject line.
    pub subject: String,
    /// Plain text body.
    pub text: String,
    /// Attachments.
    pub attachments: Vec<MailAttachment>,
}

/// SMTP transport security.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmtpSecurity {
    /// No encryption.
    None,
    /// Upgrade with STARTTLS.
    StartTls,
    /// TLS from the first byte.
    Tls,
}

/// An SMTP account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmtpAccount {
    /// Host name.
    pub host: String,
    /// Port.
    pub port: u16,
    /// User name, when the server needs one.
    pub username: Option<String>,
    /// Password.
    pub password: Option<String>,
    /// Transport security.
    pub secure: SmtpSecurity,
}

/// Sends mail.
pub trait SmtpClient: Send + Sync {
    /// Sends `mail`; no recipient or no sender is `Invalid`.
    fn send(&self, mail: &MailMessage, account: &SmtpAccount, cancel: &dyn Cancel) -> PlatformResult<()>;
}

/// What the browser sent back to the loopback listener.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OAuthCallback {
    /// The authorisation code.
    pub code: Option<String>,
    /// The state value that was sent out.
    pub state: String,
    /// The provider's error, when it refused.
    pub error: Option<String>,
    /// Every query parameter.
    pub params: Vec<(String, String)>,
}

/// A loopback listener on 127.0.0.1 waiting for one redirect.
pub trait RedirectListener: Send {
    /// The address to register with the provider, `http://127.0.0.1:<port>/…`.
    fn redirect_uri(&self) -> String;
    /// Blocks until the redirect arrives; a callback whose state differs from `state` is `Permission`.
    fn wait_for_callback(&mut self, state: &str, cancel: &dyn Cancel) -> PlatformResult<OAuthCallback>;
    /// Stops listening; closing twice is fine.
    fn close(&mut self);
}

/// Starts loopback listeners.
pub trait OAuthRedirectReceiver: Send + Sync {
    /// Listens on a random free port of 127.0.0.1.
    fn start(&self) -> PlatformResult<Box<dyn RedirectListener>>;
}

/// Counters of one network interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterfaceCounters {
    /// Interface name.
    pub name: String,
    /// Bytes received since boot.
    pub bytes_received: u64,
    /// Bytes sent since boot.
    pub bytes_sent: u64,
}

/// Interface counters for the network monitor.
pub trait NetworkStats: Send + Sync {
    /// Current counters of every interface.
    fn counters(&self) -> PlatformResult<Vec<InterfaceCounters>>;
}
