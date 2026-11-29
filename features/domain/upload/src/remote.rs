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

impl PlatformRemote {
    /// Connects to the account on the client of its protocol; the session is the platform's own (list, download, rename).
    pub fn open(&self, account: &RemoteAccount) -> Result<Box<dyn PlatformSession>, PlatformError> {
        let cancel = CancelToken::default();
        // The platform clients pin the server identity themselves (X9)
        if account.protocol.eq_ignore_ascii_case("SFTP") {
            let non_empty = |text: &str| Some(text.to_owned()).filter(|t| !t.is_empty());
            self.sftp.connect(
                &SftpAccount {
                    host: account.host.clone(),
                    port: account.port,
                    username: account.username.clone(),
                    password: non_empty(&account.password),
                    private_key_path: non_empty(&account.key_path),
                    passphrase: non_empty(&account.passphrase),
                },
                &cancel,
            )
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
}

impl RemoteConnector for PlatformRemote {
    fn connect(
        &self,
        account: &RemoteAccount,
        _trust: &dyn Fn(&str, &str) -> bool,
    ) -> Result<Box<dyn RemoteSession + '_>, PortError> {
        self.open(account)
            .map(|s| Box::new(Session(s)) as Box<dyn RemoteSession>)
            .map_err(|e| port_error(&e))
    }
}
