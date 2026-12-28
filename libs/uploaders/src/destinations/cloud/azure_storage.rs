//! Azure Blob Storage: one `Put Blob` request signed with the account's SharedKey.
//!
//! Original: `FileUploaders/AzureStorage.cs`. Ported from: `$TS destinations/azure-storage.ts`.

use sx_http_codec::HttpMethod;
use sx_http_codec::base64::{base64_to_bytes, to_base64};
use sx_http_codec::content_types::get_mime_type;
use sx_http_codec::hash::hmac_sha256;
use sx_http_codec::time::format_iso_utc;

use super::dropbox::expand_folder_pattern;
use crate::destinations::common::{combine_url, fix_url_prefix, non_empty, now_i64, setting};
use crate::destinations::{Env, Uploaded};
use crate::request::RequestOptions;
use crate::types::{ConfigSource, UploadResult};

/// Original: `APIVersion`.
const API_VERSION: &str = "2016-05-31";

/// What an upload needs.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Storage account name.
    pub account_name: String,
    /// Base64 account key (comes from the secret store).
    pub access_key: String,
    /// Container name.
    pub container: String,
    /// Empty means `blob.core.windows.net`.
    pub environment: String,
    /// A custom domain for result addresses.
    pub custom_domain: String,
    /// Folder (a name pattern).
    pub upload_path: String,
    /// Cache-control header of the blob.
    pub cache_control: String,
}

/// Reads the options from the settings.
pub fn options(config: &dyn ConfigSource) -> Options {
    let text = |name: &str| setting(config, &format!("AzureStorage{name}")).to_owned();
    Options {
        account_name: text("AccountName"),
        access_key: text("AccountAccessKey"),
        container: text("Container"),
        environment: text("Environment"),
        custom_domain: text("CustomDomain"),
        upload_path: text("UploadPath"),
        cache_control: text("CacheControl"),
    }
}

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    ["AccountName", "AccountAccessKey", "Container"]
        .iter()
        .all(|name| non_empty(config, &format!("AzureStorage{name}")).is_some())
}

/// Original: `Uri.EscapeDataString`: every byte but the unreserved ones is escaped, `/` too.
fn escape_data_string(text: &str) -> String {
    // Same set as the URL encoder without the path exception
    sx_http_codec::url_encoding::url_encode(text, false)
}

/// Original: `GetUploadPath`: the folder as a name pattern joined with the file name, then escaped as a whole.
pub fn blob_path(options: &Options, file_name: &str, now_ms: i64) -> String {
    // Without a folder the file name alone is the blob name
    if options.upload_path.is_empty() {
        return escape_data_string(file_name);
    }
    let folder = expand_folder_pattern(options.upload_path.trim_matches('/'), now_ms);
    escape_data_string(&combine_url(&folder, file_name))
}

/// Original: `GenerateURL`: the request goes to the account; the result may use a custom domain or the `$root` container.
pub fn blob_url(options: &Options, path: &str, is_request: bool) -> String {
    // An empty environment is the public cloud
    let environment = if options.environment.is_empty() {
        "blob.core.windows.net"
    } else {
        options.environment.as_str()
    };
    // A custom domain replaces the account address in the result
    if !is_request && !options.custom_domain.is_empty() {
        return fix_url_prefix(&combine_url(&options.custom_domain, path));
    }
    // The `$root` container has no folder in the address
    if !is_request && options.container == "$root" {
        return format!("https://{}.{environment}/{path}", options.account_name);
    }
    format!(
        "https://{}.{environment}/{}/{path}",
        options.account_name, options.container
    )
}

/// The RFC 1123 form of a time (`Tue, 14 Nov 2023 22:13:20 GMT`).
fn http_date(ms: i64) -> String {
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let iso = format_iso_utc(ms);
    let number = |from: usize, to: usize| {
        iso.get(from..to)
            .and_then(|t| t.parse::<usize>().ok())
            .unwrap_or(0)
    };
    // 1970-01-01 was a Thursday
    let weekday = DAYS
        .get((ms.div_euclid(86_400_000) + 4).rem_euclid(7) as usize)
        .copied()
        .unwrap_or("Sun");
    let month = MONTHS
        .get(number(5, 7).saturating_sub(1))
        .copied()
        .unwrap_or("Jan");
    format!(
        "{weekday}, {:02} {month} {} {} GMT",
        number(8, 10),
        iso.get(..4).unwrap_or(""),
        iso.get(11..19).unwrap_or("")
    )
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let requester = env.requester;
    let options = options(env.config);
    let mut result = UploadResult::new();
    // 1. All three settings are needed; every missing one is reported
    if options.account_name.is_empty() {
        requester.add_error("'Account name' must not be empty.");
    }
    // The key is reported separately from the account
    if options.access_key.is_empty() {
        requester.add_error("'Access key' must not be empty.");
    }
    // The container is reported last
    if options.container.is_empty() {
        requester.add_error("'Container' must not be empty.");
    }
    // Any missing setting stops the upload
    if requester.errors().count() > 0 {
        result.errors = requester.errors();
        return Ok(result);
    }
    // 2. The request time in RFC 1123 form
    let date = http_date(now_i64(env));
    let path = blob_path(&options, file_name, now_i64(env));
    let result_url = blob_url(&options, &path, false);
    // The address is known before the upload ends
    if let Some(early) = env.on_early_url {
        early(&result_url);
    }
    let content_type = get_mime_type(file_name);
    // 3. The signed headers: the canonical form lists them sorted, the cache-control one first
    let mut headers = vec![
        ("x-ms-date".to_owned(), date.clone()),
        ("x-ms-version".to_owned(), API_VERSION.to_owned()),
        ("x-ms-blob-type".to_owned(), "BlockBlob".to_owned()),
    ];
    let mut canonicalized =
        format!("x-ms-blob-type:BlockBlob\nx-ms-date:{date}\nx-ms-version:{API_VERSION}\n");
    // A cache-control header is signed too
    if !options.cache_control.is_empty() {
        headers.push((
            "x-ms-blob-cache-control".to_owned(),
            options.cache_control.clone(),
        ));
        canonicalized = format!(
            "x-ms-blob-cache-control:{}\n{canonicalized}",
            options.cache_control
        );
    }
    // The account key is base64; anything else cannot sign
    let Ok(key) = base64_to_bytes(&options.access_key) else {
        requester.add_error("'Access key' is not valid base64.");
        result.errors = requester.errors();
        // The key is unusable, so nothing is sent
        return Ok(result);
    };
    let resource = format!("/{}/{}/{path}", options.account_name, options.container);
    let to_sign = format!(
        "PUT\n\n\n{}\n\n{content_type}\n\n\n\n\n\n\n{canonicalized}{resource}",
        data.len()
    );
    let signature = to_base64(&hmac_sha256(&key, to_sign.as_bytes()));
    headers.push((
        "Authorization".to_owned(),
        format!("SharedKey {}:{signature}", options.account_name),
    ));
    // 4. Put Blob
    let request = RequestOptions {
        body: data.to_vec().into(),
        content_type: content_type.to_owned(),
        headers,
        ..RequestOptions::default()
    };
    let info = requester.send(HttpMethod::Put, &blob_url(&options, &path, true), &request)?;
    // A rejected request already reported why; the original adds its own line
    if info.is_none() {
        requester.add_error("Upload failed.");
    } else {
        result.is_success = true;
        result.url = Some(result_url);
    }
    result.errors = requester.errors();
    Ok(result)
}
