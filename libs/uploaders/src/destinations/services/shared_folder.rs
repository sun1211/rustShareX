//! Shared folder: the file is copied into a local or network folder, optionally published under a web address.
//!
//! Original: `FileUploaders/SharedFolderUploader.cs`, `LocalhostAccount.cs`. Ported from: `$TS destinations/shared-folder.ts`.

use serde_json::Value;
use sx_http_codec::url_encoding::url_encode;

use crate::destinations::cloud::dropbox::expand_folder_pattern;
use crate::destinations::common::{combine_url, number, setting, try_parse_json};
use crate::destinations::{Env, Uploaded};
use crate::file_types::file_name_without_extension;
use crate::types::{ConfigSource, UploadResult};

/// One configured account (Original: `LocalhostAccount`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalhostAccount {
    /// The display name.
    pub name: String,
    /// The folder files are written to.
    pub root: String,
    /// The server port.
    pub port: u16,
    /// The sub-folder, a name pattern.
    pub sub_folder_path: String,
    /// The web address of the folder, a template with name patterns.
    pub http_home_path: String,
    /// Whether the folder is part of the published address.
    pub auto_add_sub_folder: bool,
    /// Whether the published address leaves the extension out.
    pub no_extension: bool,
    /// The scheme of the published address (`http` by default).
    pub remote_protocol: String,
}

impl LocalhostAccount {
    /// A new account rooted at `root` with the original's defaults.
    pub fn new(root: &str) -> Self {
        Self {
            name: String::new(),
            root: root.to_owned(),
            port: 80,
            sub_folder_path: String::new(),
            http_home_path: String::new(),
            auto_add_sub_folder: true,
            no_extension: false,
            remote_protocol: "http".to_owned(),
        }
    }

    /// The accounts of a settings text (a JSON array); anything else is an empty list.
    pub fn parse_list(text: &str) -> Vec<Self> {
        // The list is stored as JSON text in the settings
        let Some(Value::Array(items)) = try_parse_json(text) else {
            return Vec::new();
        };
        items
            .iter()
            .filter_map(Value::as_object)
            .map(|object| {
                let text = |name: &str| object.get(name).and_then(Value::as_str).unwrap_or("").to_owned();
                let flag =
                    |name: &str, default: bool| object.get(name).and_then(Value::as_bool).unwrap_or(default);
                let mut account = Self::new(&text("LocalhostRoot"));
                account.name = text("Name");
                account.port = object
                    .get("Port")
                    .and_then(Value::as_u64)
                    .and_then(|p| u16::try_from(p).ok())
                    .unwrap_or(80);
                account.sub_folder_path = text("SubFolderPath");
                account.http_home_path = text("HttpHomePath");
                account.auto_add_sub_folder = flag("HttpHomePathAutoAddSubFolderPath", true);
                account.no_extension = flag("HttpHomePathNoExtension", false);
                // The protocol is stored as its name or its number
                account.remote_protocol = match object.get("RemoteProtocol") {
                    Some(Value::Number(n)) => ["http", "https"]
                        [usize::try_from(n.as_u64().unwrap_or(0)).unwrap_or(0).min(1)]
                    .to_owned(),
                    Some(Value::String(s)) if !s.is_empty() => s.to_ascii_lowercase(),
                    _ => "http".to_owned(),
                };
                account
            })
            .collect()
    }
}

/// Original: `Uri.AbsoluteUri` of a file path: drive, UNC and POSIX paths.
pub fn file_uri(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let mut escaped = String::with_capacity(slashed.len());
    // Escape per byte so multi-byte characters become %XX sequences
    for b in slashed.bytes() {
        // Characters the URI form keeps unescaped
        if b.is_ascii_alphanumeric() || b"-_.~/:!$&'()*+,;=@".contains(&b) {
            escaped.push(char::from(b));
        } else {
            escaped.push_str(&format!("%{b:02X}"));
        }
    }
    // A UNC path keeps its server as the authority
    if let Some(unc) = escaped.strip_prefix("//") {
        return format!("file://{unc}");
    }
    // A POSIX path starts with a slash; a drive path gets one
    if escaped.starts_with('/') {
        format!("file://{escaped}")
    } else {
        format!("file:///{escaped}")
    }
}

/// A pattern with the date codes expanded at the env's clock.
fn expand(env: &Env<'_>, pattern: &str) -> String {
    expand_folder_pattern(pattern, i64::try_from(env.now_ms).unwrap_or(0))
}

/// Original: `LocalhostAccount.GetLocalhostPath`: root + sub-folder + file; empty without a root.
pub fn localhost_path(account: &LocalhostAccount, env: &Env<'_>, file_name: &str) -> String {
    // Without a root there is nowhere to write
    if account.root.is_empty() {
        return String::new();
    }
    let root = account.root.trim_end_matches(['/', '\\']);
    let folder = expand(env, &account.sub_folder_path);
    let folder = folder.trim_matches('/');
    // An empty folder adds nothing between the root and the file
    if folder.is_empty() {
        format!("{root}/{file_name}")
    } else {
        format!("{root}/{folder}/{file_name}")
    }
}

/// Original: `GetHttpHomePath`: the web home (a deprecated leading `@` turns the folder append off).
pub fn localhost_http_home(account: &LocalhostAccount, env: &Env<'_>) -> (String, bool) {
    let home = expand(env, &account.http_home_path);
    // The deprecated marker
    match home.strip_prefix('@') {
        Some(rest) => (rest.to_owned(), false),
        None => (home, account.auto_add_sub_folder),
    }
}

/// Original: `GetLocalhostUri`: the address the file can be opened at; empty without a root.
pub fn localhost_uri_path(account: &LocalhostAccount, env: &Env<'_>, file_name: &str) -> String {
    // Without a root there is no address
    if account.root.is_empty() {
        return String::new();
    }
    let (home, auto_folder) = localhost_http_home(account, env);
    // The file name with or without its extension
    let shown = if account.no_extension {
        file_name_without_extension(file_name)
    } else {
        file_name.to_owned()
    };
    // No web home: the address is the file's own
    if home.is_empty() {
        return file_uri(&localhost_path(account, env, &shown));
    }
    // The scheme of the home is replaced by the account's protocol
    let bare = ["https://", "http://", "ftps://", "ftp://", "file://", "//"]
        .iter()
        .find(|prefix| home.to_ascii_lowercase().starts_with(**prefix))
        .map_or(home.as_str(), |prefix| &home[prefix.len()..]);
    // The default web port is left out of the address
    let port = if account.port == 80 {
        String::new()
    } else {
        format!(":{}", account.port)
    };
    let mut url = format!(
        "{}://{}{port}",
        account.remote_protocol,
        bare.trim_end_matches('/')
    );
    // The folder is part of the address unless the account says otherwise
    if auto_folder {
        url = combine_url(&url, &expand(env, &account.sub_folder_path));
    }
    combine_url(&url, &url_encode(&shown, false))
}

/// The account of the kind of data (or the workflow's override, clamped into the list).
pub fn account_index(
    config: &dyn ConfigSource,
    data_type: Option<&str>,
    override_index: Option<i64>,
) -> usize {
    let count = LocalhostAccount::parse_list(setting(config, "LocalhostAccountList")).len();
    // A workflow override is clamped into the list
    if let Some(index) = override_index {
        return usize::try_from(index).ok().filter(|i| *i < count).unwrap_or(0);
    }
    // Images, text and other files each use their own selected account
    let key = match data_type {
        Some("image") => "LocalhostSelectedImages",
        Some("text") => "LocalhostSelectedText",
        _ => "LocalhostSelectedFiles",
    };
    usize::try_from(number(config, key, 0)).unwrap_or(0)
}

/// The destination needs the selected file account.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    account_index(config, Some("file"), None)
        < LocalhostAccount::parse_list(setting(config, "LocalhostAccountList")).len()
}

/// A result carrying only an error.
fn failed(env: &Env<'_>, text: &str) -> UploadResult {
    env.requester.add_error(text);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result
}

/// Original: `SharedFolderUploader.Upload` with the account at `index`.
pub fn upload_to(env: &Env<'_>, index: usize, file_name: &str, data: &[u8]) -> Uploaded {
    let accounts = LocalhostAccount::parse_list(setting(env.config, "LocalhostAccountList"));
    // The chosen account must exist
    let Some(account) = accounts.get(index) else {
        return Ok(failed(env, "The shared folder account is not configured."));
    };
    // This platform needs a file system
    let Some(files) = env.ports.files else {
        return Ok(failed(env, "Shared folders are not available on this platform."));
    };
    let path = localhost_path(account, env, file_name);
    // An existing file is replaced
    if let Err(error) = files.write_file(&path, data) {
        return Ok(failed(env, &error.message));
    }
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    result.is_success = true;
    result.url = Some(localhost_uri_path(account, env, file_name));
    Ok(result)
}

/// The registry's file upload: the account selected for files.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_to(
        env,
        account_index(env.config, Some("file"), None),
        file_name,
        data,
    )
}
