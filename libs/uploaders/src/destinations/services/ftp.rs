//! FTP, FTPS and SFTP: the account's folder and address rules and the uploader over the host's remote session.
//!
//! Original: `FileUploaders/{FTP,FTPAccount,SFTP}.cs`. Ported from: `$TS destinations/ftp.ts`.
//! Rebuild deviation X9 (ADR 0022, S-NEW-10): the FTPS certificate and the SSH host key are pinned per account on first use
//! and the user is asked when they change; the original accepted any certificate and checked no host key.

use serde_json::{Map, Value};
use sx_http_codec::url_encoding::url_encode;

use crate::destinations::cloud::dropbox::expand_folder_pattern;
use crate::destinations::common::{combine_url, non_empty, number, setting, try_parse_json};
use crate::destinations::ports::{Asked, RemoteAccount, TrustRequest};
use crate::destinations::{Env, Uploaded};
use crate::file_types::file_name_without_extension;
use crate::types::{ConfigSource, UploadResult};

/// The member that keeps the pinned fingerprint (an unknown key, so older ShareX versions ignore it).
const FINGERPRINT_KEY: &str = "TrustedFingerprint";

/// One configured account (Original: `FTPAccount`); `raw` keeps every member so a save loses nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct FtpAccount {
    /// The display name.
    pub name: String,
    /// `FTP`, `FTPS` or `SFTP`.
    pub protocol: String,
    /// The server host.
    pub host: String,
    /// The server port.
    pub port: u16,
    /// The login name.
    pub username: String,
    /// The login password (the feature layer keeps it in the secure store).
    pub password: String,
    /// The sub-folder, a name pattern.
    pub sub_folder_path: String,
    /// The scheme of the address the file is opened at (`http` by default).
    pub browser_protocol: String,
    /// The web address of the folder, a template with name patterns.
    pub http_home_path: String,
    /// Whether the folder is part of the published address.
    pub auto_add_sub_folder: bool,
    /// Whether the published address leaves the extension out.
    pub no_extension: bool,
    /// The SSH private key file.
    pub key_path: String,
    /// The key passphrase.
    pub passphrase: String,
    /// The pinned fingerprint of the server, if any.
    pub pinned: Option<String>,
    raw: Map<String, Value>,
}

impl FtpAccount {
    /// A new account of `host` with the original's defaults (`new FTPAccount()`).
    pub fn new(host: &str) -> Self {
        Self {
            name: String::new(),
            protocol: "FTP".to_owned(),
            host: host.to_owned(),
            port: 21,
            username: String::new(),
            password: String::new(),
            sub_folder_path: String::new(),
            browser_protocol: "http".to_owned(),
            http_home_path: String::new(),
            auto_add_sub_folder: true,
            no_extension: false,
            key_path: String::new(),
            passphrase: String::new(),
            pinned: None,
            raw: Map::new(),
        }
    }

    /// The accounts of a settings text (a JSON array); anything else is an empty list.
    pub fn parse_list(text: &str) -> Vec<Self> {
        // The list is stored as JSON text in the settings
        let Some(Value::Array(items)) = try_parse_json(text) else {
            return Vec::new();
        };
        items.iter().filter_map(Self::from_json).collect()
    }

    /// One account of its JSON object (enums as a name or a number).
    fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let text = |name: &str| object.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
        let flag = |name: &str, default: bool| object.get(name).and_then(Value::as_bool).unwrap_or(default);
        let mut account = Self::new(&text("Host"));
        account.name = text("Name");
        // The protocol is stored as its name or its number
        account.protocol = match object.get("Protocol") {
            Some(Value::Number(n)) => ["FTP", "FTPS", "SFTP"]
                [usize::try_from(n.as_u64().unwrap_or(0)).unwrap_or(0).min(2)]
            .to_owned(),
            Some(Value::String(s)) if !s.is_empty() => s.to_ascii_uppercase(),
            _ => "FTP".to_owned(),
        };
        account.port = object
            .get("Port")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(21);
        account.username = text("Username");
        account.password = text("Password");
        account.sub_folder_path = text("SubFolderPath");
        // The browser protocol is stored as its name or its number
        account.browser_protocol = match object.get("BrowserProtocol") {
            Some(Value::Number(n)) => ["http", "https", "ftp", "ftps", "file", "sftp"]
                [usize::try_from(n.as_u64().unwrap_or(0)).unwrap_or(0).min(5)]
            .to_owned(),
            Some(Value::String(s)) if !s.is_empty() => s.to_ascii_lowercase(),
            _ => "http".to_owned(),
        };
        account.http_home_path = text("HttpHomePath");
        account.auto_add_sub_folder = flag("HttpHomePathAutoAddSubFolderPath", true);
        account.no_extension = flag("HttpHomePathNoExtension", false);
        account.key_path = text("Keypath");
        account.passphrase = text("Passphrase");
        account.pinned = Some(text(FINGERPRINT_KEY)).filter(|p| !p.is_empty());
        account.raw = object.clone();
        Some(account)
    }
}

/// Original: `FTPAccount.FTPAddress`: `protocol://host:port`.
pub fn ftp_address(account: &FtpAccount) -> String {
    // Without a host there is no address
    if account.host.is_empty() {
        return String::new();
    }
    // The scheme follows the account protocol
    let scheme = match account.protocol.as_str() {
        "FTPS" => "ftps://",
        "SFTP" => "sftp://",
        _ => "ftp://",
    };
    format!("{scheme}{}:{}", account.host, account.port)
}

/// A pattern with `%host` and the date codes expanded at the env's clock.
fn expand(account: &FtpAccount, env: &Env<'_>, pattern: &str) -> String {
    expand_folder_pattern(
        &pattern.replace("%host", &account.host),
        i64::try_from(env.now_ms).unwrap_or(0),
    )
}

/// Original: `GetSubFolderPath`: the sub-folder as a name pattern.
pub fn ftp_sub_folder_path(account: &FtpAccount, env: &Env<'_>) -> String {
    expand(account, env, &account.sub_folder_path)
}

/// Original: `GetFtpPath`: the preview of where the file goes on the server.
pub fn ftp_path(account: &FtpAccount, env: &Env<'_>, file_name: &str) -> String {
    let address = ftp_address(account);
    // Without an address there is no path
    if address.is_empty() {
        return String::new();
    }
    combine_url(
        &address,
        &combine_url(&ftp_sub_folder_path(account, env), file_name),
    )
}

/// Percent-escapes a path the way `UriBuilder` does: existing `%XX` stay, everything unsafe is escaped.
fn escape_path(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = String::with_capacity(path.len());
    let mut i = 0;
    // Walk the bytes so multi-byte characters are escaped per byte
    while i < bytes.len() {
        let b = bytes[i];
        let escaped_already = b == b'%'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit);
        // Unreserved and reserved characters and valid escapes pass; the rest becomes %XX
        if escaped_already || b.is_ascii_alphanumeric() || b";,/?:@&=+$-_.!~*'()#".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
        i += 1;
    }
    out
}

/// Original: `GetUriPath`: the address the uploaded file can be opened at.
pub fn ftp_uri_path(account: &FtpAccount, env: &Env<'_>, file_name: &str) -> String {
    ftp_uri_with(account, env, file_name, &ftp_sub_folder_path(account, env))
}

/// [`ftp_uri_path`] with the sub-folder already worked out.
pub fn ftp_uri_with(account: &FtpAccount, env: &Env<'_>, file_name: &str, sub_folder: &str) -> String {
    // Without a host there is no address
    if account.host.is_empty() {
        return String::new();
    }
    let name = url_encode(
        // The file name with or without its extension
        &if account.no_extension {
            file_name_without_extension(file_name)
        } else {
            file_name.to_owned()
        },
        false,
    );
    let home = expand(account, env, &account.http_home_path);
    let (host, port, path, query);
    // 1. No web home: the FTP host without a leading "ftp.", plus the folder and the file
    if home.is_empty() {
        let mut url = account
            .host
            .strip_prefix("ftp.")
            .unwrap_or(&account.host)
            .to_owned();
        // The folder is part of the address unless the account says otherwise
        if account.auto_add_sub_folder {
            url = combine_url(&url, sub_folder);
        }
        url = combine_url(&url, &name);
        let (authority, rest) = url.split_once('/').map_or((url.as_str(), ""), |(a, r)| (a, r));
        let (rest_path, rest_query) = rest.split_once('?').map_or((rest, ""), |(p, q)| (p, q));
        host = authority.to_ascii_lowercase();
        port = String::new();
        path = format!("/{rest_path}");
        query = rest_query.to_owned();
    } else {
        // 2. A web home: host[:port]/path?query, with the folder and file appended to the path or the query
        let (home_host, rest) = home.split_once('/').map_or((home.as_str(), ""), |(h, r)| (h, r));
        let (name_part, port_part) = home_host
            .rsplit_once(':')
            .map_or((home_host, ""), |(h, p)| (h, p));
        host = name_part.to_owned();
        // A port only counts when it is a number
        port = if !port_part.is_empty() && port_part.bytes().all(|b| b.is_ascii_digit()) {
            port_part.to_owned()
        } else {
            String::new()
        };
        let (dir, mut q) = rest
            .rsplit_once('?')
            .map_or((rest, String::new()), |(d, q)| (d, q.to_owned()));
        let mut p = format!("/{dir}");
        // A query that ends with "=" takes the file name as its value; otherwise the path grows
        if q.ends_with('=') {
            q = if account.auto_add_sub_folder {
                combine_url(&q, &combine_url(sub_folder, &name))
            } else {
                format!("{q}{name}")
            };
        } else {
            // The folder only joins the address when the account publishes it
            if account.auto_add_sub_folder {
                p = combine_url(&p, sub_folder);
            }
            p = combine_url(&p, &name);
        }
        path = p;
        query = q;
    }
    // The path always starts with a slash
    let path = if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    };
    // The default port is left out of the address
    let port = if port.is_empty() {
        String::new()
    } else {
        format!(":{port}")
    };
    // An empty query adds no question mark
    let query = if query.is_empty() {
        String::new()
    } else {
        format!("?{query}")
    };
    format!(
        "{}://{host}{port}{}{query}",
        account.browser_protocol,
        escape_path(&path)
    )
}

/// Original: `URLHelpers.GetPaths`: every parent path of a path, shortest first.
pub fn ftp_parent_paths(path: &str) -> Vec<String> {
    let chars: Vec<char> = path.chars().collect();
    let mut paths = Vec::new();
    // Each slash ends one parent; the whole path is the last one
    for (i, c) in chars.iter().enumerate() {
        // Each slash ends one parent folder
        if *c == '/' {
            let current: String = chars[..i].iter().collect();
            // The empty prefix of an absolute path is no folder
            if !current.is_empty() {
                paths.push(current);
            }
        } else if i == chars.len() - 1 {
            paths.push(path.to_owned());
        }
    }
    paths
}

/// Original: `URLHelpers.GetDirectoryPath`.
pub fn ftp_directory_of(path: &str) -> String {
    // A path without a slash is returned as it is
    path.rsplit_once('/')
        .map_or_else(|| path.to_owned(), |(d, _)| d.to_owned())
}

/// X9: trust on first use, ask when the server's fingerprint changes; a decision pins the new fingerprint.
pub fn account_trust<'a>(
    env: &'a Env<'a>,
    index: usize,
    account: &'a FtpAccount,
) -> impl Fn(&str, &str) -> bool + 'a {
    move |kind: &str, fingerprint: &str| {
        // Pins `fingerprint` on the account at `index`, leaving every other member as it is
        let pin = |fingerprint: &str| {
            // A malformed account list cannot hold the pin, so nothing is saved
            let mut list = match try_parse_json(setting(env.config, "FTPAccountList")) {
                Some(Value::Array(items)) => items,
                // Not a list: nothing to pin
                _ => return,
            };
            // Only an account that exists can be pinned
            if let Some(object) = list.get_mut(index).and_then(Value::as_object_mut) {
                object.insert(FINGERPRINT_KEY.to_owned(), Value::String(fingerprint.to_owned()));
                (env.save)("FTPAccountList", &Value::Array(list).to_string());
            }
        };
        // A missing pin means this is the first sight of the server
        let Some(pinned) = account.pinned.as_deref() else {
            // First use: remember what we saw
            pin(fingerprint);
            // First sight is trusted
            return true;
        };
        // The same server as last time
        if pinned == fingerprint {
            return true;
        }
        let asked = env.ports.prompts.map(|prompts| {
            // 1. A change: the user decides in the server trust prompt when the host has one
            let request = TrustRequest {
                kind: kind.to_owned(),
                host: account.host.clone(),
                port: account.port,
                fingerprint: fingerprint.to_owned(),
                pinned: pinned.to_owned(),
            };
            // Ask the user when the fingerprint differs from the pin
            match prompts.trust_server(&request) {
                Asked::Unavailable => {
                    // 2. Otherwise a yes / no question; without any way to ask the answer is no
                    let what = if kind == "ftps-certificate" { "certificate" } else { "host key" };
                    prompts.confirm(
                        "Server identity changed",
                        &format!(
                            "The {what} of {} changed.\nSaved: {pinned}\nNow: {fingerprint}\nContinue and trust the new {what}?",
                            account.host
                        ),
                    )
                }
                decided @ (Asked::Closed | Asked::Given(_)) => decided,
            }
        });
        let accepted = matches!(asked, Some(Asked::Given(true)));
        // A yes replaces the pin
        if accepted {
            pin(fingerprint);
        }
        accepted
    }
}

/// Original: `FTPFileUploaderService`: the account comes from the workflow override, else the one selected for the kind of data.
pub fn account_index(
    config: &dyn ConfigSource,
    data_type: Option<&str>,
    override_index: Option<i64>,
) -> usize {
    let count = i64::try_from(FtpAccount::parse_list(setting(config, "FTPAccountList")).len()).unwrap_or(0);
    // A workflow override is clamped into the list
    if let Some(index) = override_index {
        return usize::try_from(index)
            .ok()
            .filter(|i| i64::try_from(*i).is_ok_and(|i| i < count))
            .unwrap_or(0);
    }
    // Images, text and other files each use their own selected account
    let key = match data_type {
        Some("image") => "FTPSelectedImage",
        Some("text") => "FTPSelectedText",
        _ => "FTPSelectedFile",
    };
    usize::try_from(number(config, key, 0)).unwrap_or(0)
}

/// Original: the check of the FTP service: the selected file account exists.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    let list = FtpAccount::parse_list(setting(config, "FTPAccountList"));
    account_index(config, Some("file"), None) < list.len()
}

/// The result of a failed operation: the text as the only error.
fn failed(env: &Env<'_>, text: &str) -> UploadResult {
    env.requester.add_error(text);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result
}

/// Original: `FTP.Upload` with the account at `index`.
pub fn upload_to(env: &Env<'_>, index: usize, file_name: &str, data: &[u8]) -> Uploaded {
    let accounts = FtpAccount::parse_list(setting(env.config, "FTPAccountList"));
    // 1. The chosen account must exist
    let Some(account) = accounts.get(index) else {
        return Ok(failed(env, "The FTP account is not configured."));
    };
    // 2. This platform needs a connector
    let Some(connector) = env.ports.remote else {
        return Ok(failed(env, "FTP is not available on this platform."));
    };
    let sub_folder = ftp_sub_folder_path(account, env);
    let path = combine_url(&sub_folder, file_name);
    let url = ftp_uri_with(account, env, file_name, &sub_folder);
    // The address is known before the upload ends
    if let Some(early) = env.on_early_url {
        early(&url);
    }
    let trust = account_trust(env, index, account);
    let remote = RemoteAccount {
        protocol: account.protocol.clone(),
        host: account.host.clone(),
        port: account.port,
        username: account.username.clone(),
        password: account.password.clone(),
        key_path: account.key_path.clone(),
        passphrase: account.passphrase.clone(),
        pinned: account.pinned.clone(),
    };
    // A failed connection ends the upload with the connector message
    let mut session = match connector.connect(&remote, &trust) {
        Ok(session) => session,
        // A refused connection is reported
        Err(error) => return Ok(failed(env, &error.message)),
    };
    let total = data.len() as u64;
    let progress = |sent: u64| {
        // The pipeline shows the bytes sent so far
        if let Some(report) = env.on_progress {
            report(sent, total);
        }
    };
    // 3. Write the file; a missing folder is created parent by parent and the write repeated
    let mut outcome = session.upload(&path, data, &progress);
    // Only a missing folder is repaired here
    if outcome.as_ref().is_err_and(|e| e.path_missing) {
        // Create every missing parent folder, outermost first
        for directory in ftp_parent_paths(&ftp_directory_of(&path)) {
            // A folder that exists or cannot be made is left to the upload to report
            let _ = session.make_directory(&directory);
        }
        outcome = session.upload(&path, data, &progress);
    }
    // The connection is always closed
    session.close();
    // Map the transfer outcome onto the upload result
    Ok(match outcome {
        Ok(()) => {
            let mut result = UploadResult::new();
            result.errors = env.requester.errors();
            result.is_success = true;
            result.url = Some(url);
            result
        }
        Err(error) => failed(env, &error.message),
    })
}

/// Original: `FTPFileUploaderService.CreateUploader`: the account of a workflow that overrides it (`OverrideFTP`, `FTPIndex`),
/// else the one selected for files. The host sets `FTPIndex` in the run's settings only for a task with `OverrideFTP` (as it
/// sets `CustomUploaderIndex` for a custom uploader), so a number there is the override.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    // The workflow's own account; `account_index` clamps it into the list
    let override_index = non_empty(env.config, "FTPIndex").and_then(|text| text.trim().parse::<i64>().ok());
    upload_to(
        env,
        account_index(env.config, Some("file"), override_index),
        file_name,
        data,
    )
}
