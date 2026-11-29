//! Native network clients (card R7-01, ADR 0007, ADR 0017): the blocking HTTP client on `ureq` + rustls, FTP/FTPS on
//! `suppaftp`, SFTP on `russh`, SMTP on `lettre`, the OAuth loopback receiver on `tiny_http`, interface counters on
//! `sysinfo` and the e2e base-URL rewrite hook.
//!
//! Original: `WebClient`/`HttpClient`, `FTP`, `SFTP`, `Email`, `OAuthListener` in `ShareX.UploadersLib`.
//! Ported from: `$TS packages/node/src/{node-http-client,ftp-client,sftp-client,smtp-client,loopback-oauth-receiver}.ts`
//! and `apps/desktop/src/main/e2e-http.ts`.

mod e2e;
mod ftp;
mod http;
mod oauth;
mod remote;
mod sftp;
mod smtp;
mod stats;
mod transfer;
mod trust;
mod watch;

#[cfg(all(test, feature = "native-tests"))]
mod test_remote;
#[cfg(all(test, feature = "native-tests"))]
mod test_server;
#[cfg(all(test, feature = "native-tests"))]
mod tests;
#[cfg(all(test, feature = "native-tests"))]
mod tests_clients;

pub use e2e::{E2E_UPLOAD_SERVER_VAR, MockHostHttpClient, mock_host_from_env, mock_url_of};
pub use ftp::{NativeFtpClient, NativeFtpConfig};
pub use http::{MAX_RESPONSE_BYTES, NativeHttpClient, NativeHttpConfig};
pub use oauth::{NativeOAuthConfig, NativeOAuthReceiver};
pub use remote::SharedCancel;
pub use sftp::{NativeSftpClient, NativeSftpConfig};
pub use smtp::{NativeSmtpClient, NativeSmtpConfig};
pub use stats::NativeNetworkStats;
pub use trust::{FileTrustStore, MemoryTrustStore, TrustStore};
