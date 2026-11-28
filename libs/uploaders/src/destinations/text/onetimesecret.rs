//! OneTimeSecret: a secret shared once, anonymously or with an account.
//!
//! Original: `TextUploaders/OneTimeSecret.cs`. Ported from: `$TS destinations/text-hosts.ts` (OneTimeSecret).

use serde_json::Value;
use sx_http_codec::HttpMethod;

use super::pastebin::empty_result;
use crate::destinations::common::{
    basic_auth_header, combine_url, setting, text_result, try_parse_json, upload_text,
};
use crate::destinations::{Env, Uploaded};

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    let user = setting(env.config, "OneTimeSecretAPIUsername");
    let key = setting(env.config, "OneTimeSecretAPIKey");
    // An account signs in with basic authentication; without one the secret is anonymous
    let header = (!user.is_empty() && !key.is_empty()).then(|| basic_auth_header(user, key));
    let headers: Vec<(&str, &str)> = header.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let response = env.requester.send_multipart(
        "https://onetimesecret.com/api/v1/share",
        &[("secret", text.as_str())],
        &headers,
        HttpMethod::Post,
    )?;
    let mut result = text_result(env.requester, response.clone());
    let secret = response
        .as_deref()
        .and_then(try_parse_json)
        .and_then(|v| v.get("secret_key").and_then(Value::as_str).map(str::to_owned));
    // A parsed answer names the secret
    if let Some(secret) = secret {
        result.url = Some(combine_url("https://onetimesecret.com/secret/", &secret));
    }
    Ok(result)
}
