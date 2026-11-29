//! The remote storage browser's backend: FTP, FTPS and SFTP accounts of the uploader settings over the platform clients, and
//! Amazon S3 over the upload engine's signed requests (plan B-32).
//!
//! Original: `RemoteStorageBrowserViewModel` + the FTP/SFTP/S3 file systems. Ported from: `$TS remote-storage-service.ts`
//! (`ftpSession`, `s3Session`).

use std::sync::Arc;
use sx_feature_remote_storage::providers::providers_of;
use sx_feature_remote_storage::{ProviderInfo, RemoteBackend, RemoteItem, RemoteSession};
use sx_feature_upload::UploadServices;
use sx_platform::PlatformError;
use sx_platform::net::{RemoteEntry, RemoteSession as PlatformSession};
use sx_uploaders::destinations::cloud::amazon_s3::{self, S3Object};
use sx_uploaders::destinations::ports::RemoteAccount;
use sx_uploaders::destinations::services::ftp::{FtpAccount, ftp_uri_with};

/// Opens the sessions of the provider combo over the upload engine.
pub struct DesktopRemoteBackend {
    engine: Arc<UploadServices>,
}

impl DesktopRemoteBackend {
    /// A backend over `engine`, which holds the settings, the HTTP client and the FTP/SFTP clients.
    pub fn new(engine: Arc<UploadServices>) -> Self {
        Self { engine }
    }
}

/// The message of a platform failure.
fn text_of(error: &PlatformError) -> String {
    error.to_string()
}

impl RemoteBackend for DesktopRemoteBackend {
    fn providers(&self) -> Vec<ProviderInfo> {
        self.engine.with_env(&[], |env| providers_of(env.config))
    }

    fn open(&self, provider: &str) -> Result<Box<dyn RemoteSession>, String> {
        // `s3` signs requests on demand, so nothing connects yet
        if provider == "s3" {
            return Ok(Box::new(S3Session {
                engine: Arc::clone(&self.engine),
            }));
        }
        // Anything else is `ftp:<index>`, the account's place in the list
        let index: usize = provider
            .strip_prefix("ftp:")
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| format!("Unknown storage provider: {provider}"))?;
        let account = self
            .engine
            .with_env(&[], |env| {
                FtpAccount::parse_list(env.config.text("FTPAccountList").unwrap_or(""))
            })
            .into_iter()
            .nth(index)
            .ok_or_else(|| "The FTP account no longer exists.".to_owned())?;
        let remote = self.engine.remote().ok_or_else(|| NO_REMOTE_CLIENT.to_owned())?;
        let session = remote
            .open(&RemoteAccount {
                protocol: account.protocol.clone(),
                host: account.host.clone(),
                port: account.port,
                username: account.username.clone(),
                password: account.password.clone(),
                key_path: account.key_path.clone(),
                passphrase: account.passphrase.clone(),
                pinned: account.pinned.clone(),
            })
            .map_err(|e| text_of(&e))?;
        Ok(Box::new(FtpSession {
            engine: Arc::clone(&self.engine),
            account,
            session,
        }))
    }
}

/// The message when the platform has no FTP client.
const NO_REMOTE_CLIENT: &str = "FTP is not available on this platform.";

/// One connected FTP, FTPS or SFTP account.
struct FtpSession {
    engine: Arc<UploadServices>,
    account: FtpAccount,
    session: Box<dyn PlatformSession>,
}

/// The listed item of a platform entry inside `folder`.
fn item_of(folder: &str, entry: &RemoteEntry) -> RemoteItem {
    RemoteItem {
        name: entry.name.clone(),
        path: sx_feature_remote_storage::model::child_path(folder, &entry.name),
        is_directory: entry.is_directory,
        size: entry.size,
        modified_ms: entry.modified_ms,
    }
}

impl FtpSession {
    /// Deletes a folder's content and then the folder (servers refuse to remove a folder that is not empty).
    fn remove_tree(&mut self, path: &str) -> Result<(), PlatformError> {
        // Children go first, folders by recursion
        for entry in self.session.list(path)? {
            let child = sx_feature_remote_storage::model::child_path(path, &entry.name);
            // A folder is emptied before it is removed
            if entry.is_directory {
                self.remove_tree(&child)?;
            } else {
                self.session.delete(&child)?;
            }
        }
        self.session.delete(path)
    }
}

impl RemoteSession for FtpSession {
    fn list(&mut self, path: &str) -> Result<Vec<RemoteItem>, String> {
        let entries = self.session.list(path).map_err(|e| text_of(&e))?;
        Ok(entries.iter().map(|e| item_of(path, e)).collect())
    }

    fn download(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.session.download(path).map_err(|e| text_of(&e))
    }

    fn upload(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.session
            .upload(path, bytes, &mut |_| {})
            .map_err(|e| text_of(&e))
    }

    fn make_directory(&mut self, path: &str) -> Result<(), String> {
        self.session.mkdir(path).map_err(|e| text_of(&e))
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        self.session.rename(from, to).map_err(|e| text_of(&e))
    }

    fn remove(&mut self, path: &str, is_directory: bool) -> Result<(), String> {
        // A file is one delete, a folder goes with its content
        if is_directory {
            self.remove_tree(path).map_err(|e| text_of(&e))
        } else {
            self.session.delete(path).map_err(|e| text_of(&e))
        }
    }

    fn url(&mut self, path: &str) -> Result<String, String> {
        let folder = sx_feature_remote_storage::model::parent_folder(path);
        let name = path.rsplit('/').next().unwrap_or(path);
        // The address is the account's own scheme for a file in this folder
        Ok(self
            .engine
            .with_env(&[], |env| ftp_uri_with(&self.account, env, name, &folder)))
    }

    fn close(&mut self) {
        // A failed close leaves nothing to repair
        let _ = self.session.close();
    }
}

/// Amazon S3 over the signed requests of the upload engine.
struct S3Session {
    engine: Arc<UploadServices>,
}

/// The failure text of an S3 call that gave no more.
const S3_FAILED: &str = "The Amazon S3 request failed.";

/// Epoch milliseconds of an ISO 8601 UTC text such as `2024-01-02T03:04:05.000Z`.
fn parse_iso_ms(text: &str) -> Option<u64> {
    // The listing's time is ISO text: date and time parts are read by position
    let (date, time) = text.trim_end_matches('Z').split_once('T')?;
    let mut d = date.split('-').map(|n| n.parse::<i64>().ok());
    let (year, month, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let hours: i64 = t.next()?.parse().ok()?;
    let minutes: i64 = t.next()?.parse().ok()?;
    let seconds: f64 = t.next()?.parse().ok()?;
    // Days since 1970-01-01 of a proleptic Gregorian date (Hinnant's civil-from-days, inverted)
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    // Days since 1970 from the civil date, with March as the first month of the year
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let ms = ((days * 24 + hours) * 60 + minutes) * 60_000 + (seconds * 1000.0).round() as i64;
    u64::try_from(ms).ok()
}

/// A folder's listing prefix: its key with one trailing slash, empty at the bucket root.
fn prefix_of(path: &str) -> String {
    let key = path.trim_matches('/');
    // The root has no prefix
    if key.is_empty() {
        String::new()
    } else {
        format!("{key}/")
    }
}

impl S3Session {
    /// Every key below a folder, folders markers included.
    fn keys_below(&self, path: &str) -> Result<Vec<S3Object>, String> {
        let prefix = prefix_of(path);
        self.engine
            .with_env(&[], |env| amazon_s3::list_objects(env, &prefix, "", None))
            .map_err(|_| S3_FAILED.to_owned())?
            .ok_or_else(|| S3_FAILED.to_owned())
    }

    /// Turns an S3 call's answer into a result.
    fn done(answer: Result<bool, sx_uploaders::request::Cancelled>) -> Result<(), String> {
        match answer {
            Ok(true) => Ok(()),
            Ok(false) | Err(_) => Err(S3_FAILED.to_owned()),
        }
    }
}

impl RemoteSession for S3Session {
    fn list(&mut self, path: &str) -> Result<Vec<RemoteItem>, String> {
        let prefix = prefix_of(path);
        let objects = self
            .engine
            .with_env(&[], |env| amazon_s3::list_objects(env, &prefix, "/", None))
            .map_err(|_| S3_FAILED.to_owned())?
            .ok_or_else(|| S3_FAILED.to_owned())?;
        let mut items = Vec::new();
        // One entry per key directly below the folder
        for object in objects {
            let key = object.key.trim_end_matches('/').to_owned();
            // The folder's own marker is not a child
            if object.key == prefix || key.is_empty() {
                continue;
            }
            items.push(RemoteItem {
                name: key.rsplit('/').next().unwrap_or(&key).to_owned(),
                path: key,
                is_directory: object.is_folder,
                size: object.size,
                modified_ms: object.last_modified.as_deref().and_then(parse_iso_ms),
            });
        }
        Ok(items)
    }

    fn download(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.engine
            .with_env(&[], |env| amazon_s3::download_object(env, path))
            .map_err(|_| S3_FAILED.to_owned())?
            .ok_or_else(|| S3_FAILED.to_owned())
    }

    fn upload(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        Self::done(
            self.engine
                .with_env(&[], |env| amazon_s3::put_object(env, bytes, path)),
        )
    }

    fn make_directory(&mut self, path: &str) -> Result<(), String> {
        // A folder is a zero byte key ending in a slash
        let key = prefix_of(path);
        Self::done(
            self.engine
                .with_env(&[], |env| amazon_s3::put_object(env, &[], &key)),
        )
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        // Everything below a folder moves with it; a file is its own key
        let source = prefix_of(from);
        let mut moves: Vec<(String, String)> = Vec::new();
        // Every key below the old name is copied to its new name
        for object in self.keys_below(from)? {
            moves.push((
                object.key.clone(),
                format!(
                    "{}{}",
                    prefix_of(to),
                    &object.key[source.len().min(object.key.len())..]
                ),
            ));
        }
        // A single file has no children, so it moves as itself
        if moves.is_empty() {
            moves.push((
                from.trim_start_matches('/').to_owned(),
                to.trim_start_matches('/').to_owned(),
            ));
        }
        // The old keys go once all copies exist
        for (old, new) in moves {
            Self::done(
                self.engine
                    .with_env(&[], |env| amazon_s3::copy_object(env, &old, &new)),
            )?;
            Self::done(
                self.engine
                    .with_env(&[], |env| amazon_s3::delete_object(env, &old)),
            )?;
        }
        Ok(())
    }

    fn remove(&mut self, path: &str, is_directory: bool) -> Result<(), String> {
        let mut keys: Vec<String> = Vec::new();
        // A folder takes every key below it and its marker
        if is_directory {
            keys.extend(self.keys_below(path)?.into_iter().map(|o| o.key));
            keys.push(prefix_of(path));
        } else {
            keys.push(path.trim_start_matches('/').to_owned());
        }
        // Every key below the folder is deleted
        for key in keys {
            Self::done(
                self.engine
                    .with_env(&[], |env| amazon_s3::delete_object(env, &key)),
            )?;
        }
        Ok(())
    }

    fn url(&mut self, path: &str) -> Result<String, String> {
        Ok(self.engine.with_env(&[], |env| {
            amazon_s3::generate_url(&amazon_s3::settings(env.config), path.trim_start_matches('/'))
        }))
    }

    fn close(&mut self) {}
}
