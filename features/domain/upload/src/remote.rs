//! FTP, FTPS and SFTP for the upload destinations, over the platform's remote clients.
//!
//! Original: `FTP.cs` / `SFTP.cs` connection handling. Ported from: `$TS` `ftp-connector` (a connector per protocol).

use std::sync::Arc;
use sx_contracts::cancel::CancelToken;
use sx_platform::PlatformError;
use sx_platform::net::{
    FtpAccount, FtpClient, FtpSecurity, RemoteSession as PlatformSession, SftpAccount, SftpClient,
};
use sx_uploaders::destinations::ports::{PortError, RemoteAccount, RemoteConnector, RemoteSession};

/// Opens sessions on the platform's FTP and SFTP clients.
pub struct PlatformRemote {
    ftp: Arc<dyn FtpClient>,
    sftp: Arc<dyn SftpClient>,
}

impl PlatformRemote {
    /// A connector over the two clients.
    pub fn new(ftp: Arc<dyn FtpClient>, sftp: Arc<dyn SftpClient>) -> Self {
        Self { ftp, sftp }
    }
}

/// An upload session wrapping one platform session.
struct Session(Box<dyn PlatformSession>);

/// The upload error of a platform failure; a missing path asks for the folders to be created.
fn port_error(error: &PlatformError) -> PortError {
    // A missing folder is repaired by the destination, anything else is shown
    match error {
        PlatformError::NotFound(text) => PortError::path_missing(text),
        PlatformError::Unsupported(_)
        | PlatformError::Permission(_)
        | PlatformError::AlreadyExists(_)
        | PlatformError::Io(_)
        | PlatformError::Invalid(_)
        | PlatformError::Cancelled
        | PlatformError::TimedOut => PortError::new(&error.to_string()),
    }
}

impl RemoteSession for Session {
    fn upload(&mut self, path: &str, data: &[u8], progress: &dyn Fn(u64)) -> Result<(), PortError> {
        self.0
            .upload(path, data, &mut |sent| progress(sent))
            .map_err(|e| port_error(&e))
    }

    fn make_directory(&mut self, path: &str) -> Result<(), PortError> {
        self.0.mkdir(path).map_err(|e| port_error(&e))
    }

    fn close(&mut self) {
        // A failed close leaves nothing to repair
        let _ = self.0.close();
    }
}

/// The platform's SFTP account of an upload account; an empty secret is no secret.
fn sftp_account(account: &RemoteAccount) -> SftpAccount {
    let non_empty = |text: &str| Some(text.to_owned()).filter(|t| !t.is_empty());
    SftpAccount {
        host: account.host.clone(),
        port: account.port,
        username: account.username.clone(),
        password: non_empty(&account.password),
        private_key_path: non_empty(&account.key_path),
        passphrase: non_empty(&account.passphrase),
    }
}

impl PlatformRemote {
    /// Connects to the account on the client of its protocol; the session is the platform's own (list, download, rename).
    pub fn open(&self, account: &RemoteAccount) -> Result<Box<dyn PlatformSession>, PlatformError> {
        let cancel = CancelToken::default();
        // The platform clients pin the server identity themselves (X9)
        if account.protocol.eq_ignore_ascii_case("SFTP") {
            self.sftp.connect(&sftp_account(account), &cancel)
        } else {
            // FTPS is explicit TLS; plain FTP has none
            let secure = if account.protocol.eq_ignore_ascii_case("FTPS") {
                FtpSecurity::Explicit
            } else {
                FtpSecurity::None
            };
            self.ftp.connect(
                &FtpAccount {
                    host: account.host.clone(),
                    port: account.port,
                    username: account.username.clone(),
                    password: account.password.clone(),
                    secure,
                    passive: true,
                },
                &cancel,
            )
        }
    }

    /// Connects to an SFTP account the way an upload does: the server's host key is shown to `trust` before any login, and
    /// only the key it accepts is connected to (Original: none, rebuild deviation X9; `$TS` `sftp-client.ts` `hostVerifier`).
    fn open_trusted(
        &self,
        account: &RemoteAccount,
        trust: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Box<dyn PlatformSession>, PortError> {
        let cancel = CancelToken::default();
        let sftp = sftp_account(account);
        // 1. The key exchange alone: nothing but the host key is learnt, and no credential is sent
        let fingerprint = self.sftp.host_key(&sftp, &cancel).map_err(|e| port_error(&e))?;
        // 2. The account decides: a pinned key passes, a new or changed one is put to the user
        if !trust("ssh-host-key", &fingerprint) {
            // Original text of `$TS` `trust-rejected`; the upload fails and the file stays
            return Err(PortError::new("The SSH host key was not trusted."));
        }
        // 3. Only that key is connected to, so a key swapped in between the question and the login is refused
        self.sftp
            .connect_trusting(&sftp, &fingerprint, &cancel)
            .map_err(|e| port_error(&e))
    }
}

impl RemoteConnector for PlatformRemote {
    fn connect(
        &self,
        account: &RemoteAccount,
        trust: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Box<dyn RemoteSession + '_>, PortError> {
        // SFTP asks about the host key first; FTP and FTPS keep the platform client's own certificate pinning
        let session = if account.protocol.eq_ignore_ascii_case("SFTP") {
            self.open_trusted(account, trust)?
        } else {
            self.open(account).map_err(|e| port_error(&e))?
        };
        Ok(Box::new(Session(session)))
    }
}
