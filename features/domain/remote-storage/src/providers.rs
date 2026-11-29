//! The provider combo: the valid FTP, FTPS and SFTP accounts, then Amazon S3 once it is configured.
//!
//! Ported from: `$TS remote-storage-service.ts` (`providers`). Original: `IsValidRemoteStorageAccount`.

use crate::service::ProviderInfo;
use sx_uploaders::destinations::cloud::amazon_s3;
use sx_uploaders::destinations::services::ftp::FtpAccount;
use sx_uploaders::types::ConfigSource;
use sx_uploaders::validate::{self, FtpProtocol};

/// The providers the uploader settings offer.
pub fn providers_of(config: &dyn ConfigSource) -> Vec<ProviderInfo> {
    let accounts = FtpAccount::parse_list(config.text("FTPAccountList").unwrap_or(""));
    let mut found: Vec<ProviderInfo> = Vec::new();
    // The index is the account's place in the list, valid or not
    for (index, account) in accounts.iter().enumerate() {
        let checked = validate::FtpAccount {
            // The settings keep the protocol as its name
            protocol: match account.protocol.as_str() {
                "FTPS" => FtpProtocol::Ftps,
                "SFTP" => FtpProtocol::Sftp,
                _ => FtpProtocol::Ftp,
            },
            host: account.host.clone(),
            port: i64::from(account.port),
            username: account.username.clone(),
            password: account.password.clone(),
            keypath: account.key_path.clone(),
        };
        // Accounts that could not connect are not offered
        if !validate::is_valid_remote_storage_account(Some(&checked)) {
            continue;
        }
        // An unnamed account shows its host
        let shown = if account.name.is_empty() {
            &account.host
        } else {
            &account.name
        };
        found.push(ProviderInfo {
            id: format!("ftp:{index}"),
            label: format!("{}: {shown}", account.protocol),
            // Browsing starts in the account's sub folder, else at the server root
            root: if account.sub_folder_path.is_empty() {
                "/".to_owned()
            } else {
                account.sub_folder_path.clone()
            },
        });
    }
    // S3 is offered once its account settings are complete
    if amazon_s3::check_config(config) {
        found.push(ProviderInfo {
            id: "s3".to_owned(),
            label: "Amazon S3".to_owned(),
            root: String::new(),
        });
    }
    found
}
