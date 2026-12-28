//! Backblaze B2: authorize, find the bucket, ask for an upload URL, POST the file with its SHA-1; up to five attempts
//! with exponential back-off, a new upload URL or the same one depending on the status.
//!
//! Original: `FileUploaders/BackblazeB2.cs`. Ported from: `$TS destinations/backblaze-b2.ts`.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::base64::to_base64;
use sx_http_codec::content_types::get_mime_type;
use sx_http_codec::hash::{DigestAlgorithm, digest_hex};
use sx_http_codec::url_encoding::url_encode;

use super::dropbox::expand_folder_pattern;
use crate::destinations::common::{
    combine_url, fix_url_prefix, flag, last_segment_of, now_i64, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{Cancelled, RequestOptions};
use crate::types::{ConfigSource, ResponseInfo, UploadResult};

/// Original: the authorize endpoint.
const AUTHORIZE_URL: &str = "https://api.backblazeb2.com/b2api/v1/b2_authorize_account";
/// Path of `b2_get_upload_url` below the API address.
const GET_UPLOAD_URL_PATH: &str = "/b2api/v1/b2_get_upload_url";
/// Path of `b2_list_buckets` below the API address.
const LIST_BUCKETS_PATH: &str = "/b2api/v1/b2_list_buckets";
/// Content type of the JSON requests.
const JSON_TYPE: &str = "application/json; charset=utf-8";
/// Original: `maxTries`.
pub const MAX_TRIES: u32 = 5;

/// A value or the text that explains why there is none (Original: `B2ApiResult`).
type B2Result<T> = Result<T, String>;

/// The text of a member of a JSON object ("" when absent or not text).
fn text_of(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or("").to_owned()
}

/// Original: `StringifyB2Error`: the API's own error object, or just the status.
fn describe_error(response: &ResponseInfo) -> String {
    // Not an error object: only the status is known
    let Some(error) = try_parse_json(&response.response_text).filter(Value::is_object) else {
        return format!("Status {}, unknown error.", response.status_description);
    };
    let message = text_of(&error, "message");
    // A blank message gets no colon
    let separator = if message.trim().is_empty() { "" } else { ": " };
    let status = error.get("status").map(|s| s.to_string()).unwrap_or_default();
    format!(
        "Got status {status} ({}){separator}{message}",
        text_of(&error, "code")
    )
}

/// One JSON API call; the parsed answer, or the reason it failed.
fn call(
    env: &Env<'_>,
    method: HttpMethod,
    url: &str,
    options: &RequestOptions,
) -> Result<B2Result<Value>, Cancelled> {
    let info = env.requester.send(method, url, options)?;
    // No answer at all
    let Some(info) = info else {
        return Ok(Err("Connection failed.".to_owned()));
    };
    // Any status but 200 is described by the API's error object
    if info.status_code != 200 {
        return Ok(Err(describe_error(&info)));
    }
    Ok(Ok(
        try_parse_json(&info.response_text).unwrap_or_else(|| json!({}))
    ))
}

/// A POST of a JSON body authorized by the account token.
fn post_json(env: &Env<'_>, auth: &Value, path: &str, body: &Value) -> Result<B2Result<Value>, Cancelled> {
    let options = RequestOptions {
        body: body.to_string().into_bytes().into(),
        content_type: JSON_TYPE.to_owned(),
        headers: vec![("Authorization".to_owned(), text_of(auth, "authorizationToken"))],
        allow_non_2xx: true,
        ..RequestOptions::default()
    };
    call(
        env,
        HttpMethod::Post,
        &format!("{}{path}", text_of(auth, "apiUrl")),
        &options,
    )
}

/// Original: `B2ApiGetBucketIdAsync`: an account key has no bucket; its id is found by name.
fn find_bucket_id(env: &Env<'_>, auth: &Value, bucket_name: &str) -> Result<B2Result<String>, Cancelled> {
    let body = json!({ "accountId": text_of(auth, "accountId"), "bucketName": bucket_name });
    // The list answer or the reason it failed
    let list = match post_json(env, auth, LIST_BUCKETS_PATH, &body)? {
        Ok(list) => list,
        // A failed call hands its reason up
        Err(reason) => return Ok(Err(reason)),
    };
    // The bucket with the wanted name
    let found = list
        .get("buckets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|b| text_of(b, "bucketName") == bucket_name)
        .map(|b| text_of(b, "bucketId"))
        .unwrap_or_default();
    // A blank id means the bucket does not exist
    if found.trim().is_empty() {
        return Ok(Err(format!(
            "B2 upload failed: Couldn't find bucket {bucket_name}."
        )));
    }
    Ok(Ok(found))
}

/// Original: `IsAuthorizedForUpload`: the key's own limits checked before any upload attempt.
pub fn upload_problem(allowed: &Value, bucket_id: &str, destination_path: &str) -> Option<String> {
    // JSON null means "no restriction", the same as a missing field
    let limit = |key: &str| allowed.get(key).filter(|v| !v.is_null());
    // A key tied to another bucket
    if limit("bucketId")
        .and_then(Value::as_str)
        .is_some_and(|bucket| bucket != bucket_id)
    {
        // The key is tied to another bucket
        return Some(
            "No permission to upload to this bucket. Are you using the right application key?".to_owned(),
        );
    }
    // A key limited to a name prefix the path does not start with
    if limit("namePrefix")
        .and_then(Value::as_str)
        .is_some_and(|prefix| !destination_path.starts_with(prefix))
    {
        // The path lies outside the key's prefix
        return Some("Your upload path conflicts with the key's name prefix setting.".to_owned());
    }
    // A key without the write capability
    if limit("capabilities")
        .and_then(Value::as_array)
        .is_some_and(|caps| !caps.iter().any(|c| c.as_str() == Some("writeFiles")))
    {
        // The key lacks the write capability
        return Some("Your key does not allow uploading to this bucket.".to_owned());
    }
    None
}

/// The Content-Disposition value: `inline; filename=…`, quoted when the name needs it.
fn content_disposition_of(file_name: &str) -> String {
    // Plain names need no quotes
    if !file_name.is_empty()
        && file_name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        // A plain name needs no quoting
        return format!("inline; filename={file_name}");
    }
    format!("inline; filename=\"{}\"", file_name.replace('"', "\\\""))
}

/// Original: `CheckConfig`.
pub fn check_config(config: &dyn ConfigSource) -> bool {
    !setting(config, "B2ApplicationKeyId").trim().is_empty()
        && !setting(config, "B2ApplicationKey").trim().is_empty()
}

/// Records a failure line and returns the failed result.
fn failed(env: &Env<'_>, line: &str) -> Uploaded {
    env.requester.add_error(line);
    let mut result = UploadResult::new();
    result.errors = env.requester.errors();
    Ok(result)
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let config = env.config;
    let bucket_name = setting(config, "B2BucketName");
    let folder = expand_folder_pattern(setting(config, "B2UploadPath"), now_i64(env));
    let destination_path = combine_url(&folder, file_name);
    // 1. Authorize: a token, the API address and the download address
    let credentials = to_base64(
        format!(
            "{}:{}",
            setting(config, "B2ApplicationKeyId"),
            setting(config, "B2ApplicationKey")
        )
        .as_bytes(),
    );
    let authorize = RequestOptions {
        headers: vec![("Authorization".to_owned(), format!("Basic {credentials}"))],
        allow_non_2xx: true,
        ..RequestOptions::default()
    };
    // The token and addresses, or the refused login
    let auth = match call(env, HttpMethod::Get, AUTHORIZE_URL, &authorize)? {
        Ok(auth) => auth,
        // A refused login ends the upload
        Err(reason) => return failed(env, &format!("Could not authenticate with B2: {reason}")),
    };
    let allowed = auth.get("allowed").cloned().unwrap_or_else(|| json!({}));
    let mut bucket_id = allowed.get("bucketId").and_then(Value::as_str).map(str::to_owned);
    // 2. An account key has no bucket id of its own, so it is looked up by name
    if bucket_id.is_none() {
        // The bucket id, or why it is unknown
        match find_bucket_id(env, &auth, bucket_name)? {
            Ok(found) => bucket_id = Some(found),
            // No bucket, no upload
            Err(reason) => return failed(env, &format!("B2 upload failed: {reason}")),
        }
    }
    let bucket_id = bucket_id.unwrap_or_default();
    // 3. The key's limits, checked here instead of by a failed request
    if let Some(problem) = upload_problem(&allowed, &bucket_id, &destination_path) {
        return failed(env, &format!("B2 upload failed: {problem}"));
    }
    // 4. The attempts: a new upload URL after a dropped connection, an expired token or a busy service; the same one
    // after a timeout or rate limit
    let mut url: Option<Value> = None;
    // One attempt per pass
    for tries in 1..=MAX_TRIES {
        // Back off exponentially between attempts (2 s, 4 s, 8 s, 16 s)
        if tries > 1 {
            (env.sleep)(2_u64.pow(tries - 1) * 1000);
        }
        // A fresh upload URL when the last one was dropped
        if url.is_none() {
            // A fresh URL, or the reason there is none
            match post_json(env, &auth, GET_UPLOAD_URL_PATH, &json!({ "bucketId": bucket_id }))? {
                Ok(next) => url = Some(next),
                // Getting the URL failing is not worth retrying
                Err(reason) => return failed(env, &format!("Could not get B2 upload URL: {reason}")),
            }
        }
        let upload_url = url.clone().unwrap_or_default();
        // 5. The upload with the file's SHA-1 and its display name
        let request = RequestOptions {
            body: data.to_vec().into(),
            content_type: get_mime_type(&destination_path).to_owned(),
            allow_non_2xx: true,
            headers: vec![
                (
                    "Authorization".to_owned(),
                    text_of(&upload_url, "authorizationToken"),
                ),
                ("X-Bz-File-Name".to_owned(), url_encode(&destination_path, false)),
                (
                    "X-Bz-Content-Sha1".to_owned(),
                    digest_hex(DigestAlgorithm::Sha1, data),
                ),
                (
                    "X-Bz-Info-src_last_modified_millis".to_owned(),
                    env.now_ms.to_string(),
                ),
                (
                    "X-Bz-Info-b2-content-disposition".to_owned(),
                    url_encode(
                        &content_disposition_of(&last_segment_of(&destination_path)),
                        false,
                    ),
                ),
            ],
            ..RequestOptions::default()
        };
        let response = env
            .requester
            .send(HttpMethod::Post, &text_of(&upload_url, "uploadUrl"), &request)?;
        // The connection failed (also when upload caps are exceeded): try again with a new URL
        let Some(response) = response else {
            url = None;
            continue;
        };
        let code = try_parse_json(&response.response_text)
            .map(|e| text_of(&e, "code"))
            .unwrap_or_default();
        let status = response.status_code;
        // Our upload token expired: a new URL has a new token
        if status == 401 && (code == "expired_auth_token" || code == "bad_auth_token") {
            url = None;
            continue;
        }
        // Timeouts and rate limits retry on the same URL
        if status == 408 || status == 429 {
            continue;
        }
        // A busy service gets a new URL
        if status == 503 {
            url = None;
            continue;
        }
        // Anything else that is not a success stops here
        if status != 200 {
            return failed(
                env,
                "B2 uploader: An unknown error occurred while calling b2_upload_file().",
            );
        }
        // 6. Success: the download host's file address, or the custom one
        let stored = try_parse_json(&response.response_text)
            .map(|v| text_of(&v, "fileName"))
            .unwrap_or_default();
        let encoded = url_encode(&stored, true);
        let mut location = combine_url(
            &combine_url(
                &combine_url(&text_of(&auth, "downloadUrl"), "file"),
                &url_encode(bucket_name, false),
            ),
            &encoded,
        );
        // A custom URL replaces the download host and bucket
        if flag(config, "B2UseCustomUrl") {
            location = fix_url_prefix(&combine_url(setting(config, "B2CustomUrl"), &encoded));
        }
        let mut result = UploadResult::new();
        result.is_success = true;
        result.url = Some(location);
        result.errors = env.requester.errors();
        // Every attempt failed
        return Ok(result);
    }
    // Out of attempts
    failed(
        env,
        &format!("B2 upload failed: Could not upload the file after {MAX_TRIES} attempts."),
    )
}
