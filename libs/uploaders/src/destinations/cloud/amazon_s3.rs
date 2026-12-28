//! Amazon S3 and S3-compatible stores: SigV4 signed requests, path or virtual-host style, a single PUT or a multipart
//! upload, listing, copy, delete and download for the remote-storage browser.
//!
//! Original: `FileUploaders/AmazonS3.cs`. Ported from: `$TS destinations/amazon-s3.ts`.

use sx_http_codec::HttpMethod;
use sx_http_codec::content_types::get_mime_type;
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};
use sx_http_codec::sigv4::{Scope, SignInput, canonical_query, sign_request};
use sx_http_codec::time::format_iso_utc;
use sx_http_codec::url_encoding::{percent_decode, url_encode};

use super::dropbox::expand_folder_pattern;
use crate::destinations::common::{
    combine_url, fix_url_prefix, flag, flag_or_on, non_empty, now_i64, number, setting,
};
use crate::destinations::xml::xml_text;
use crate::destinations::{Env, Uploaded};
use crate::file_types::{
    file_name_without_extension, is_image_file_name, is_text_file_name, is_video_file_name,
};
use crate::request::{Cancelled, RequestOptions};
use crate::types::{ConfigSource, ResponseInfo, UploadResult};

/// Original: `AmazonS3Endpoint`.
#[derive(Clone, Copy, Debug)]
pub struct Endpoint {
    /// Display name.
    pub name: &'static str,
    /// Host name.
    pub endpoint: &'static str,
    /// Signing region when the provider needs one.
    pub region: Option<&'static str>,
}

/// Shorthand for the preset table below.
const fn preset(name: &'static str, endpoint: &'static str, region: Option<&'static str>) -> Endpoint {
    Endpoint {
        name,
        endpoint,
        region,
    }
}

/// Original: `AmazonS3.Endpoints`: the 26 presets of the settings window.
pub const ENDPOINTS: [Endpoint; 26] = [
    preset(
        "Asia Pacific (Hong Kong)",
        "s3.ap-east-1.amazonaws.com",
        Some("ap-east-1"),
    ),
    preset(
        "Asia Pacific (Mumbai)",
        "s3.ap-south-1.amazonaws.com",
        Some("ap-south-1"),
    ),
    preset(
        "Asia Pacific (Seoul)",
        "s3.ap-northeast-2.amazonaws.com",
        Some("ap-northeast-2"),
    ),
    preset(
        "Asia Pacific (Singapore)",
        "s3.ap-southeast-1.amazonaws.com",
        Some("ap-southeast-1"),
    ),
    preset(
        "Asia Pacific (Sydney)",
        "s3.ap-southeast-2.amazonaws.com",
        Some("ap-southeast-2"),
    ),
    preset(
        "Asia Pacific (Tokyo)",
        "s3.ap-northeast-1.amazonaws.com",
        Some("ap-northeast-1"),
    ),
    preset(
        "Canada (Central)",
        "s3.ca-central-1.amazonaws.com",
        Some("ca-central-1"),
    ),
    preset(
        "China (Beijing)",
        "s3.cn-north-1.amazonaws.com.cn",
        Some("cn-north-1"),
    ),
    preset(
        "China (Ningxia)",
        "s3.cn-northwest-1.amazonaws.com.cn",
        Some("cn-northwest-1"),
    ),
    preset(
        "EU (Frankfurt)",
        "s3.eu-central-1.amazonaws.com",
        Some("eu-central-1"),
    ),
    preset("EU (Ireland)", "s3.eu-west-1.amazonaws.com", Some("eu-west-1")),
    preset("EU (London)", "s3.eu-west-2.amazonaws.com", Some("eu-west-2")),
    preset("EU (Paris)", "s3.eu-west-3.amazonaws.com", Some("eu-west-3")),
    preset(
        "EU (Stockholm)",
        "s3.eu-north-1.amazonaws.com",
        Some("eu-north-1"),
    ),
    preset(
        "Middle East (Bahrain)",
        "s3.me-south-1.amazonaws.com",
        Some("me-south-1"),
    ),
    preset(
        "South America (São Paulo)",
        "s3.sa-east-1.amazonaws.com",
        Some("sa-east-1"),
    ),
    preset("US East (N. Virginia)", "s3.amazonaws.com", Some("us-east-1")),
    preset("US East (Ohio)", "s3.us-east-2.amazonaws.com", Some("us-east-2")),
    preset(
        "US West (N. California)",
        "s3.us-west-1.amazonaws.com",
        Some("us-west-1"),
    ),
    preset(
        "US West (Oregon)",
        "s3.us-west-2.amazonaws.com",
        Some("us-west-2"),
    ),
    preset("DreamObjects", "objects-us-east-1.dream.io", None),
    preset(
        "DigitalOcean (Amsterdam)",
        "ams3.digitaloceanspaces.com",
        Some("ams3"),
    ),
    preset(
        "DigitalOcean (New York)",
        "nyc3.digitaloceanspaces.com",
        Some("nyc3"),
    ),
    preset(
        "DigitalOcean (San Francisco)",
        "sfo2.digitaloceanspaces.com",
        Some("sfo2"),
    ),
    preset(
        "DigitalOcean (Singapore)",
        "sgp1.digitaloceanspaces.com",
        Some("sgp1"),
    ),
    preset("Wasabi", "s3.wasabisys.com", None),
];

/// The region providers without one are signed with.
const DEFAULT_REGION: &str = "us-east-1";
/// Marker of a payload that is not hashed.
const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";
/// One mebibyte.
const MIB: u64 = 1024 * 1024;
/// The part size when the file is small enough.
const DEFAULT_PART_SIZE: u64 = 100 * MIB;
/// The most parts one upload may have.
const MAXIMUM_PART_COUNT: u64 = 10_000;
/// The largest part S3 accepts.
const MAXIMUM_PART_SIZE: u64 = 5 * 1024 * MIB;

/// The settings of an S3 destination (`UploadersConfig.AmazonS3Settings`).
#[derive(Clone, Debug, Default)]
pub struct Settings {
    /// Access key id.
    pub access_key_id: String,
    /// Secret access key (comes from the secret store).
    pub secret_access_key: String,
    /// Endpoint host, with or without a scheme.
    pub endpoint: String,
    /// Signing region; empty to derive it from the endpoint.
    pub region: String,
    /// Bucket name.
    pub bucket: String,
    /// Object prefix (a name pattern).
    pub object_prefix: String,
    /// Bucket in the path instead of the host.
    pub use_path_style: bool,
    /// Result addresses use `custom_domain`.
    pub use_custom_cname: bool,
    /// The custom domain of result addresses.
    pub custom_domain: String,
    /// Storage class header.
    pub storage_class: String,
    /// Sends the public-read ACL.
    pub set_public_acl: bool,
    /// Hashes the payload instead of leaving it unsigned.
    pub signed_payload: bool,
    /// Uses multipart uploads.
    pub use_multipart_upload: bool,
    /// Parts in flight at once (the port sends them one after another over its single requester).
    pub multipart_concurrency: i64,
    /// Drops the extension of image files in the object name.
    pub remove_extension_image: bool,
    /// Drops the extension of text files.
    pub remove_extension_text: bool,
    /// Drops the extension of video files.
    pub remove_extension_video: bool,
}

/// Reads the settings; the defaults of `createAmazonS3Settings` apply to absent keys.
pub fn settings(config: &dyn ConfigSource) -> Settings {
    let key = |name: &str| format!("AmazonS3Settings.{name}");
    let text = |name: &str| setting(config, &key(name)).to_owned();
    // A missing storage class is the standard one
    let storage_class = non_empty(config, &key("StorageClass"))
        .unwrap_or("STANDARD")
        .to_owned();
    Settings {
        access_key_id: text("AccessKeyID"),
        secret_access_key: text("SecretAccessKey"),
        endpoint: text("Endpoint"),
        region: text("Region"),
        bucket: text("Bucket"),
        object_prefix: text("ObjectPrefix"),
        use_path_style: flag(config, &key("UsePathStyle")),
        use_custom_cname: flag(config, &key("UseCustomCNAME")),
        custom_domain: text("CustomDomain"),
        storage_class,
        set_public_acl: flag_or_on(config, &key("SetPublicACL")),
        signed_payload: flag(config, &key("SignedPayload")),
        use_multipart_upload: flag(config, &key("UseMultipartUpload")),
        multipart_concurrency: number(config, &key("MultipartConcurrency"), 4),
        remove_extension_image: flag(config, &key("RemoveExtensionImage")),
        remove_extension_text: flag(config, &key("RemoveExtensionText")),
        remove_extension_video: flag(config, &key("RemoveExtensionVideo")),
    }
}

/// Original: `CheckConfig`: key, secret, endpoint and bucket.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    let s = settings(config);
    [&s.access_key_id, &s.secret_access_key, &s.endpoint, &s.bucket]
        .iter()
        .all(|value| !value.is_empty())
}

/// Original: `GetMultipartPartSize`: at least the default, large enough for 10 000 parts, whole MiB; 0 when even
/// 5 GiB parts would not fit (and for an empty file).
pub fn multipart_part_size(stream_length: u64) -> u64 {
    // An empty file has no parts
    if stream_length == 0 {
        return 0;
    }
    let required = stream_length.div_ceil(MAXIMUM_PART_COUNT);
    let mut size = DEFAULT_PART_SIZE.max(required);
    let remainder = size % MIB;
    // Round up to a whole MiB
    if remainder != 0 {
        size += MIB - remainder;
    }
    // Beyond the largest part the file cannot go
    if size <= MAXIMUM_PART_SIZE { size } else { 0 }
}

/// Original: `GetRegion`: the setting, else the region inside an `*.amazonaws.com` endpoint, else `us-east-1`.
pub fn region(s: &Settings) -> String {
    // An explicit region wins
    if !s.region.is_empty() {
        return s.region.clone();
    }
    let without_scheme = s
        .endpoint
        .split_once("//")
        .map_or(s.endpoint.as_str(), |(_, rest)| rest);
    let host = without_scheme.strip_suffix('/').unwrap_or(without_scheme);
    // Other providers sign with the default region
    let Some(aws) = host.find(".amazonaws.com") else {
        return DEFAULT_REGION.to_owned();
    };
    let mut service_and_region = host.get(..aws).unwrap_or("").to_owned();
    // The old `s3-region` host form becomes `s3.region`
    if let Some(rest) = service_and_region.strip_prefix("s3-") {
        service_and_region = format!("s3.{rest}");
    }
    // The text after the last dot is the region; no dot means the default
    match service_and_region.rfind('.') {
        Some(dot) => service_and_region
            .get(dot + 1..)
            .unwrap_or(DEFAULT_REGION)
            .to_owned(),
        None => DEFAULT_REGION.to_owned(),
    }
}

/// Original: `NormalizeObjectKey`: forward slashes, no leading slash.
pub fn normalize_object_key(key: &str) -> String {
    key.replace('\\', "/").trim_start_matches('/').to_owned()
}

/// An object listed by the remote-storage browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct S3Object {
    /// Decoded key.
    pub key: String,
    /// A common prefix (a folder).
    pub is_folder: bool,
    /// Size in bytes (files).
    pub size: Option<u64>,
    /// Last-modified text as the store sent it.
    pub last_modified: Option<String>,
}

/// Where a request goes: scheme (maybe empty) and host, and the unencoded path that is signed.
struct Target {
    scheme: String,
    host: String,
    path: String,
}

/// Original: `CreateRequestData`.
fn target_of(s: &Settings, object_key: &str) -> Target {
    // Path style puts the bucket in the path; a dotted bucket cannot be a host label
    let path_style = s.use_path_style || s.bucket.contains('.');
    let lower = s.endpoint.to_lowercase();
    // The scheme the endpoint was written with, if any
    let scheme = if lower.starts_with("https://") {
        "https://"
    } else if lower.starts_with("http://") {
        "http://"
    } else {
        ""
    };
    let endpoint = s.endpoint.get(scheme.len()..).unwrap_or("").trim_end_matches('/');
    // Path style keeps the bucket out of the host
    let host = if path_style {
        endpoint.to_owned()
    } else {
        format!("{}.{endpoint}", s.bucket)
    };
    // Path style prefixes the key with the bucket
    let path = if path_style {
        combine_url(&s.bucket, object_key)
    } else {
        object_key.to_owned()
    };
    Target {
        scheme: scheme.to_owned(),
        host,
        // The signed path always starts with a slash
        path: if path.starts_with('/') {
            path
        } else {
            format!("/{path}")
        },
    }
}

/// Original: `GetRequestURL`.
fn request_url(target: &Target, query: &str) -> String {
    let url = fix_url_prefix(&combine_url(
        &format!("{}{}", target.scheme, target.host),
        &url_encode(&target.path, true),
    ));
    // Without a query the address is complete
    if query.is_empty() {
        return url;
    }
    format!("{url}?{query}")
}

/// Original: `CreateObjectHeaders`: storage class and the public-read ACL.
fn object_headers(s: &Settings) -> Vec<(String, String)> {
    let mut headers = vec![("x-amz-storage-class".to_owned(), s.storage_class.clone())];
    // The ACL makes the object readable by everyone
    if s.set_public_acl {
        headers.push(("x-amz-acl".to_owned(), "public-read".to_owned()));
    }
    headers
}

/// Original: `GetPayloadHash`.
fn payload_hash(s: &Settings, data: &[u8]) -> String {
    // An unsigned payload skips the hashing
    if s.signed_payload {
        digest_hex(DigestAlgorithm::Sha256, data)
    } else {
        UNSIGNED_PAYLOAD.to_owned()
    }
}

/// One signed request with an optional body; the answer (`None` on failure, with the errors collected).
struct Call<'a> {
    method: HttpMethod,
    target: &'a Target,
    query: &'a [(&'a str, &'a str)],
    body: &'a [u8],
    hash: String,
    content_type: &'a str,
    extra: Vec<(String, String)>,
}

/// Original: `CreateSignedRequestHeaders`: SigV4 over the headers; Host and Content-Type are signed but travel as part
/// of the request itself, so they are not in the returned list.
fn signed_headers_of(env: &Env<'_>, s: &Settings, call: &Call<'_>) -> Vec<(String, String)> {
    // The basic ISO form 20231114T221320Z
    let iso = format_iso_utc(now_i64(env));
    let amz_date: String = format!("{}Z", iso.get(..19).unwrap_or("").replace(['-', ':'], ""));
    let region = region(s);
    let mut headers: Vec<(&str, &str)> = call.extra.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    // The content type is signed when there is one
    if !call.content_type.is_empty() {
        headers.push(("Content-Type", call.content_type));
    }
    let signed = sign_request(
        &Scope {
            access_key: &s.access_key_id,
            secret_key: &s.secret_access_key,
            region: &region,
            service: "s3",
            amz_date: &amz_date,
        },
        &SignInput {
            method: call.method.as_str(),
            host: &call.target.host,
            path: &call.target.path,
            query: call.query,
            headers: &headers,
            payload_hash: &call.hash,
        },
    );
    // Host and Content-Type are not sent as plain headers
    let mut sent: Vec<(String, String)> = signed
        .headers
        .into_iter()
        .filter(|(name, _)| name != "host" && name != "content-type")
        .collect();
    sent.push(("Authorization".to_owned(), signed.authorization));
    sent
}

/// One signed request; the answer is `None` on failure, with the errors collected.
fn send(env: &Env<'_>, s: &Settings, call: &Call<'_>) -> Result<Option<ResponseInfo>, Cancelled> {
    let options = RequestOptions {
        headers: signed_headers_of(env, s, call),
        body: call.body.to_vec().into(),
        content_type: call.content_type.to_owned(),
        ..RequestOptions::default()
    };
    env.requester.send(
        call.method,
        &request_url(call.target, &canonical_query(call.query)),
        &options,
    )
}

/// A signed call without body, content type or extra headers.
fn plain<'a>(
    s: &Settings,
    method: HttpMethod,
    target: &'a Target,
    query: &'a [(&'a str, &'a str)],
) -> Call<'a> {
    Call {
        method,
        target,
        query,
        body: &[],
        hash: payload_hash(s, &[]),
        content_type: "",
        extra: Vec::new(),
    }
}

/// Original: `IsAmazonS3ErrorResponse`: an `Error` element, or a body that is not XML.
fn is_error_response(response: &str) -> bool {
    // An empty answer is no error body
    if response.trim().is_empty() {
        return false;
    }
    // Not XML at all counts as an error, as in the original
    xml_text(response, "boolean(//*[local-name()='Error'])").is_none_or(|found| found == "true")
}

/// Original: `GetObjectBaseURL`: the custom domain, or the endpoint and bucket.
fn object_base_url(s: &Settings) -> String {
    // A custom CNAME domain wins over the endpoint
    let url = if s.use_custom_cname && !s.custom_domain.is_empty() {
        s.custom_domain.clone()
    } else {
        combine_url(&s.endpoint, &s.bucket)
    };
    fix_url_prefix(&url)
}

/// Original: `GetUploadPath`: the prefix as a name pattern, the file name with or without its extension.
fn upload_path(env: &Env<'_>, s: &Settings, file_name: &str) -> String {
    let prefix = expand_folder_pattern(s.object_prefix.trim_matches('/'), now_i64(env));
    let mut name = file_name.to_owned();
    // The settings can drop the extension per kind of file
    if (s.remove_extension_image && is_image_file_name(&name))
        || (s.remove_extension_text && is_text_file_name(&name))
        || (s.remove_extension_video && is_video_file_name(&name))
    {
        name = file_name_without_extension(&name);
    }
    combine_url(&prefix, &name)
}

/// Original: `GenerateURL`.
pub fn generate_url(s: &Settings, path: &str) -> String {
    // No endpoint or bucket, no address
    if s.endpoint.is_empty() || s.bucket.is_empty() {
        return String::new();
    }
    combine_url(&object_base_url(s), &url_encode(path, true))
}

/// The scheme (lower case), host and port (lower case) and path of an address.
fn split_url(url: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    // A scheme is letters only; anything else is no address
    if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..end)?;
    let path = rest
        .get(end..)
        .unwrap_or("")
        .split(['?', '#'])
        .next()
        .unwrap_or("");
    // An address without a host is none
    if authority.is_empty() {
        return None;
    }
    Some((scheme.to_lowercase(), authority.to_lowercase(), path.to_owned()))
}

/// Original: `TryGetObjectKey`: the key behind one of this store's addresses.
pub fn try_get_object_key(env: &Env<'_>, url: &str) -> Option<String> {
    let s = settings(env.config);
    let (scheme, host, path) = split_url(url)?;
    let (base_scheme, base_host, base_path) = split_url(&object_base_url(&s))?;
    // Another scheme, host or port is another store
    if scheme != base_scheme || host != base_host {
        return None;
    }
    let prefix = format!("{}/", base_path.trim_end_matches('/'));
    // The key lives below the base path
    let escaped = path.strip_prefix(&prefix)?;
    // Nothing after the base is no key
    if escaped.is_empty() {
        return None;
    }
    percent_decode(escaped).ok()
}

/// Original: `UploadSingleRequestAsync`.
fn upload_single(
    env: &Env<'_>,
    s: &Settings,
    data: &[u8],
    content_type: &str,
    target: &Target,
) -> Result<bool, Cancelled> {
    let call = Call {
        method: HttpMethod::Put,
        target,
        query: &[],
        body: data,
        hash: payload_hash(s, data),
        content_type,
        extra: object_headers(s),
    };
    Ok(send(env, s, &call)?.is_some())
}

/// Original: `AbortMultipartUploadAsync`: best effort; the failure is not reported.
fn abort_multipart(env: &Env<'_>, s: &Settings, target: &Target, upload_id: &str) -> Result<(), Cancelled> {
    let query = [("uploadId", upload_id)];
    send(env, s, &plain(s, HttpMethod::Delete, target, &query))?;
    Ok(())
}

/// The value of a response header, whatever the case of its name.
fn header_of(info: &ResponseInfo, name: &str) -> Option<String> {
    info.headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_owned())
}

/// Escapes the XML specials of an ETag.
fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The parts and the completion of a started multipart upload; `false` when anything failed.
fn upload_parts(
    env: &Env<'_>,
    s: &Settings,
    data: &[u8],
    content_type: &str,
    target: &Target,
    upload_id: &str,
    part_size: usize,
) -> Result<bool, Cancelled> {
    let mut etags: Vec<String> = Vec::new();
    // Parts go one after another; the completion lists them in part order
    for (index, part) in data.chunks(part_size).enumerate() {
        let number = (index + 1).to_string();
        let query = [("partNumber", number.as_str()), ("uploadId", upload_id)];
        let call = Call {
            method: HttpMethod::Put,
            target,
            query: &query,
            body: part,
            hash: payload_hash(s, part),
            content_type,
            extra: Vec::new(),
        };
        let etag = send(env, s, &call)?.and_then(|info| header_of(&info, "etag"));
        // A part without an ETag cannot be completed
        let Some(etag) = etag.filter(|e| !e.is_empty()) else {
            return Ok(false);
        };
        etags.push(etag);
    }
    let parts: String = etags
        .iter()
        .enumerate()
        .map(|(i, etag)| {
            format!(
                "<Part><PartNumber>{}</PartNumber><ETag>{}</ETag></Part>",
                i + 1,
                escape_xml(etag)
            )
        })
        .collect();
    let xml = format!("<CompleteMultipartUpload>{parts}</CompleteMultipartUpload>");
    let query = [("uploadId", upload_id)];
    let done = send(
        env,
        s,
        &Call {
            method: HttpMethod::Post,
            target,
            query: &query,
            body: xml.as_bytes(),
            hash: payload_hash(s, xml.as_bytes()),
            content_type: "application/xml",
            extra: Vec::new(),
        },
    )?;
    // The answer must be a success without an Error element
    Ok(done.is_some_and(|info| !is_error_response(&info.response_text)))
}

/// Original: `UploadMultipartAsync`: start, parts, complete; aborted when anything goes wrong after the start.
fn upload_multipart(
    env: &Env<'_>,
    s: &Settings,
    data: &[u8],
    content_type: &str,
    target: &Target,
    part_size: Option<u64>,
) -> Result<bool, Cancelled> {
    let size = part_size.unwrap_or_else(|| multipart_part_size(data.len() as u64));
    // A file too large for 10 000 parts of 5 GiB cannot go
    if size == 0 {
        return Ok(false);
    }
    let query = [("uploads", "")];
    let start = Call {
        method: HttpMethod::Post,
        target,
        query: &query,
        body: &[],
        hash: payload_hash(s, &[]),
        content_type,
        extra: object_headers(s),
    };
    let started = send(env, s, &start)?;
    let upload_id = started
        .and_then(|info| xml_text(&info.response_text, "//*[local-name()='UploadId']"))
        .map(|id| id.trim().to_owned())
        .unwrap_or_default();
    // No upload id, no upload
    if upload_id.is_empty() {
        return Ok(false);
    }
    let completed = upload_parts(
        env,
        s,
        data,
        content_type,
        target,
        &upload_id,
        usize::try_from(size).unwrap_or(usize::MAX),
    )?;
    // Free the parts already stored when the upload did not complete
    if !completed {
        abort_multipart(env, s, target, &upload_id)?;
    }
    Ok(completed)
}

/// Writes one object by the single or multipart route.
fn put(
    env: &Env<'_>,
    s: &Settings,
    data: &[u8],
    content_type: &str,
    target: &Target,
    part_size: Option<u64>,
) -> Result<bool, Cancelled> {
    // Multipart only for a file with content
    if s.use_multipart_upload && !data.is_empty() {
        upload_multipart(env, s, data, content_type, target, part_size)
    } else {
        upload_single(env, s, data, content_type, target)
    }
}

/// Original: `UploadCoreAsync`, with the part size the tests force.
pub fn upload_with(env: &Env<'_>, file_name: &str, data: &[u8], part_size: Option<u64>) -> Uploaded {
    let s = settings(env.config);
    let content_type = get_mime_type(file_name);
    let path = upload_path(env, &s, file_name);
    let url = generate_url(&s, &path);
    // The address is known before the upload ends
    if let Some(early) = env.on_early_url {
        early(&url);
    }
    let ok = put(env, &s, data, content_type, &target_of(&s, &path), part_size)?;
    let mut result = UploadResult::new();
    // A failed upload says so, after whatever the requests reported
    if !ok {
        env.requester.add_error("Upload to Amazon S3 failed.");
    } else {
        result.is_success = true;
        result.url = Some(url);
    }
    result.errors = env.requester.errors();
    Ok(result)
}

/// Original: `UploadCoreAsync`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    upload_with(env, file_name, data, None)
}

/// Writes an object under an exact key (the remote-storage browser uploads into the folder being viewed).
pub fn put_object(env: &Env<'_>, data: &[u8], object_key: &str) -> Result<bool, Cancelled> {
    let s = settings(env.config);
    let key = normalize_object_key(object_key);
    put(env, &s, data, get_mime_type(&key), &target_of(&s, &key), None)
}

/// Original: `DeleteObjectAsync`.
pub fn delete_object(env: &Env<'_>, object_key: &str) -> Result<bool, Cancelled> {
    let s = settings(env.config);
    let target = target_of(&s, object_key);
    Ok(send(env, &s, &plain(&s, HttpMethod::Delete, &target, &[]))?.is_some())
}

/// Original: `CopyObjectAsync`: inside the bucket, through `x-amz-copy-source`.
pub fn copy_object(env: &Env<'_>, source: &str, destination: &str) -> Result<bool, Cancelled> {
    let s = settings(env.config);
    let copy_source = format!(
        "/{}",
        url_encode(&combine_url(&s.bucket, &normalize_object_key(source)), true)
    );
    let target = target_of(&s, &normalize_object_key(destination));
    let mut call = plain(&s, HttpMethod::Put, &target, &[]);
    call.extra = object_headers(&s);
    call.extra.push(("x-amz-copy-source".to_owned(), copy_source));
    // The copy can answer 200 with an Error body
    Ok(send(env, &s, &call)?.is_some_and(|info| !is_error_response(&info.response_text)))
}

/// Original: `DownloadObjectAsync`.
pub fn download_object(env: &Env<'_>, object_key: &str) -> Result<Option<Vec<u8>>, Cancelled> {
    // The download is a signed GET with no body
    let s = settings(env.config);
    let target = target_of(&s, &normalize_object_key(object_key));
    let signed = signed_headers_of(env, &s, &plain(&s, HttpMethod::Get, &target, &[]));
    let options = RequestOptions {
        headers: signed,
        ..RequestOptions::default()
    };
    env.requester
        .download(HttpMethod::Get, &request_url(&target, ""), &options)
}

/// Decodes a listed key: `+` is a space, the rest percent-encoded.
fn decode_key(value: &str) -> String {
    // An empty key stays empty
    if value.is_empty() {
        return String::new();
    }
    percent_decode(&value.replace('+', "%20")).unwrap_or_else(|_| value.to_owned())
}

/// Original: `ListObjectsAsync`: ListObjectsV2 with paging; `None` when a page cannot be read.
pub fn list_objects(
    env: &Env<'_>,
    prefix: &str,
    delimiter: &str,
    max_keys: Option<u32>,
) -> Result<Option<Vec<S3Object>>, Cancelled> {
    let s = settings(env.config);
    let normalized = normalize_object_key(prefix);
    let mut objects: Vec<S3Object> = Vec::new();
    let mut token = String::new();
    let max = max_keys.filter(|m| *m > 0);
    // One request per page until S3 stops truncating
    loop {
        let max_text = max.map(|m| m.to_string()).unwrap_or_default();
        let mut query: Vec<(&str, &str)> = vec![("encoding-type", "url"), ("list-type", "2")];
        // The prefix narrows the listing to a folder
        if !normalized.is_empty() {
            query.push(("prefix", &normalized));
        }
        // The delimiter groups deeper keys into folders
        if !delimiter.is_empty() {
            query.push(("delimiter", delimiter));
        }
        // A key limit per page
        if max.is_some() {
            query.push(("max-keys", &max_text));
        }
        // Later pages continue where the last one stopped
        if !token.is_empty() {
            query.push(("continuation-token", &token));
        }
        let target = target_of(&s, "");
        let info = send(env, &s, &plain(&s, HttpMethod::Get, &target, &query))?;
        // An unreadable page ends the listing
        let Some(xml) = info.map(|i| i.response_text) else {
            return Ok(None);
        };
        // Anything but a ListBucketResult document is unreadable
        if !xml_text(&xml, "name(/*)").is_some_and(|name| name.ends_with("ListBucketResult")) {
            return Ok(None);
        }
        let count = |expression: &str| {
            xml_text(&xml, &format!("count({expression})"))
                .and_then(|n| n.parse::<f64>().ok())
                .unwrap_or(0.0) as usize
        };
        // Folders first (common prefixes), then the files
        for i in 1..=count("/*/*[local-name()='CommonPrefixes']") {
            let key = decode_key(
                &xml_text(
                    &xml,
                    &format!("/*/*[local-name()='CommonPrefixes'][{i}]/*[local-name()='Prefix']"),
                )
                .unwrap_or_default(),
            );
            // An empty prefix is skipped
            if !key.is_empty() {
                objects.push(S3Object {
                    key,
                    is_folder: true,
                    size: None,
                    last_modified: None,
                });
            }
        }
        // Then the files (Contents)
        for i in 1..=count("/*/*[local-name()='Contents']") {
            let base = format!("/*/*[local-name()='Contents'][{i}]");
            let key =
                decode_key(&xml_text(&xml, &format!("{base}/*[local-name()='Key']")).unwrap_or_default());
            // An entry without a key is skipped
            if key.is_empty() {
                continue;
            }
            let size = xml_text(&xml, &format!("{base}/*[local-name()='Size']"))
                .and_then(|t| t.trim().parse::<u64>().ok());
            let last_modified = xml_text(&xml, &format!("{base}/*[local-name()='LastModified']"));
            objects.push(S3Object {
                key,
                is_folder: false,
                size,
                last_modified,
            });
        }
        // Enough keys were asked for
        if max.is_some_and(|m| objects.len() >= m as usize) {
            break;
        }
        let truncated = xml_text(&xml, "string(/*/*[local-name()='IsTruncated'])")
            .is_some_and(|t| t.eq_ignore_ascii_case("true"));
        // Only a truncated page has a next token
        token = if truncated {
            xml_text(&xml, "string(/*/*[local-name()='NextContinuationToken'])").unwrap_or_default()
        } else {
            String::new()
        };
        // A truncated page without a continuation token cannot be followed
        if truncated && token.is_empty() {
            return Ok(None);
        }
        // No token means the last page
        if token.is_empty() {
            break;
        }
    }
    Ok(Some(objects))
}
