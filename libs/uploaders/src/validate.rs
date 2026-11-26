//! Is a destination configured well enough to upload?
//!
//! Original: `UploadersConfigValidator.cs`. Ported from: `$TS uploaders/validate.ts`. The per-destination rule is the
//! destination's `check_config`; this module dispatches by id and holds the remote storage account rule.

use crate::registry::{Registry, uploader_meta};
use crate::types::ConfigSource;

/// Original: `FTPProtocol`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FtpProtocol {
    /// Plain FTP.
    #[default]
    Ftp,
    /// FTP over TLS.
    Ftps,
    /// SSH file transfer.
    Sftp,
}

/// The fields of `FTPAccount` the validity rule reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FtpAccount {
    /// The protocol.
    pub protocol: FtpProtocol,
    /// The server.
    pub host: String,
    /// The server port.
    pub port: i64,
    /// The user name.
    pub username: String,
    /// The password.
    pub password: String,
    /// The private key file (SFTP).
    pub keypath: String,
}

impl Default for FtpAccount {
    fn default() -> Self {
        // The same defaults as the settings class: FTP on port 21
        Self {
            protocol: FtpProtocol::Ftp,
            host: String::new(),
            port: 21,
            username: String::new(),
            password: String::new(),
            keypath: String::new(),
        }
    }
}

/// Original: `Validate`: the FileUploader redirects are always valid; a destination without an implementation is not.
pub fn validate_destination(registry: &Registry, id: &str, config: &dyn ConfigSource) -> bool {
    // Not a destination at all
    let Some(meta) = uploader_meta(id) else {
        return false;
    };
    // Redirects to the file destination need no settings of their own
    if meta.redirect {
        return true;
    }
    registry
        .get(id)
        .is_some_and(|destination| destination.check_config(config))
}

/// Original: `IsValidRemoteStorageAccount`: FTP and FTPS need a host and a port; SFTP needs a user and a password or key file.
pub fn is_valid_remote_storage_account(account: Option<&FtpAccount>) -> bool {
    // No account, or no host
    let Some(account) = account.filter(|a| !a.host.trim().is_empty()) else {
        return false;
    };
    // FTP and FTPS: the port decides; SFTP: a user and a credential
    match account.protocol {
        FtpProtocol::Ftp | FtpProtocol::Ftps => account.port > 0,
        FtpProtocol::Sftp => {
            !account.username.trim().is_empty()
                && (!account.password.trim().is_empty() || !account.keypath.trim().is_empty())
        }
    }
}
