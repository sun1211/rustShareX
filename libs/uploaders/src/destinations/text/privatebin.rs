//! PrivateBin: the text is encrypted on this machine and the key goes only into the address's fragment, so the server
//! never sees it. Original quirk kept: AES-256-CBC with no compression (`["aes","cbc","none"]`).
//!
//! Original: `TextUploaders/PrivateBin.cs`. Ported from: `$TS destinations/private-bin.ts`.

use serde_json::{Value, json};
use sx_http_codec::HttpMethod;
use sx_http_codec::aes::aes_cbc_no_padding;
use sx_http_codec::base58;
use sx_http_codec::base64::to_base64;
use sx_http_codec::hash::hmac_sha256;

use super::pastebin::empty_result;
use crate::destinations::common::{
    basic_auth_header, combine_url, non_empty, random_bytes, setting, try_parse_json, upload_text,
};
use crate::destinations::{Env, Uploaded};
use crate::request::{CONTENT_TYPE_JSON, RequestOptions};
use crate::types::UploadResult;

/// Original: `PrivateBinConstants.Iterations`.
const ITERATIONS: u32 = 100_000;
/// Original: `PrivateBinConstants.BlockBits`.
const BLOCK_BITS: usize = 256;
/// Original: `PrivateBinConstants.TagBits`.
const TAG_BITS: usize = 128;

/// Original: the `[Description]` of `PrivateBinExpiration`.
fn expiration(code: &str) -> &'static str {
    // One word per code; a week by default
    match code {
        "M5" => "5min",
        "M10" => "10min",
        "H1" => "1hour",
        "D1" => "1day",
        "M1" => "1month",
        "Y1" => "1year",
        "N" => "never",
        _ => "1week",
    }
}

/// Original: the `[Description]` of `PrivateBinFormat`.
fn format(code: &str) -> &'static str {
    // One word per format; plain text by default
    match code {
        "SyntaxHighlighting" => "syntaxhighlighting",
        "Markdown" => "markdown",
        _ => "plaintext",
    }
}

/// PBKDF2 with HMAC-SHA-256 (RFC 8018), the key derivation of PrivateBin.
pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32, length: usize) -> Vec<u8> {
    let mut derived = Vec::with_capacity(length);
    let mut block_index: u32 = 1;
    // One 32-byte block per index until the key is long enough
    while derived.len() < length {
        let mut seed = salt.to_vec();
        seed.extend_from_slice(&block_index.to_be_bytes());
        let mut u = hmac_sha256(password, &seed);
        let mut block = u.clone();
        // U2..Uc are XORed into the block
        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            // Byte-wise XOR of the next round
            for (b, x) in block.iter_mut().zip(&u) {
                *b ^= x;
            }
        }
        derived.extend_from_slice(&block);
        block_index += 1;
    }
    derived.truncate(length);
    derived
}

/// PKCS#7 padding to whole 16-byte blocks (the page's WebCrypto AES-CBC expects it).
fn pad(data: &[u8]) -> Vec<u8> {
    let count = 16 - data.len() % 16;
    let mut out = data.to_vec();
    out.extend(std::iter::repeat_n(count as u8, count));
    out
}

/// A failed result carrying only `message`.
fn failed(env: &Env<'_>, message: &str) -> UploadResult {
    env.requester.add_error(message);
    empty_result(env)
}

/// Original: `Upload`.
pub fn upload(env: &Env<'_>, _file_name: &str, data: &[u8]) -> Uploaded {
    let text = upload_text(data);
    // Nothing to send for an empty text
    if text.is_empty() {
        return Ok(empty_result(env));
    }
    let custom_url =
        non_empty(env.config, "PrivateBinSettings.CustomUrl").unwrap_or("https://privatebin.net/");
    // 1. The key material: 32 random bytes shown to the user as Base58; a paste password is appended to what derives the key
    let secret = random_bytes(env.random, BLOCK_BITS / 8);
    let mut key_material = secret.clone();
    key_material.extend_from_slice(setting(env.config, "PrivateBinSettings.PastePassword").as_bytes());
    // 2. A 16-byte IV and an 8-byte salt
    let iv: [u8; 16] = {
        let bytes = random_bytes(env.random, TAG_BITS / 8);
        let mut iv = [0_u8; 16];
        iv.copy_from_slice(&bytes);
        iv
    };
    let salt = random_bytes(env.random, 8);
    // 3. Encrypt `{"paste": text}` with the PBKDF2-derived key
    let key = pbkdf2_sha256(&key_material, &salt, ITERATIONS, BLOCK_BITS / 8);
    let plain = pad(json!({ "paste": text }).to_string().as_bytes());
    // The derived key has the AES-256 size, so this cannot fail; it is reported instead of panicking
    let Ok(cipher) = aes_cbc_no_padding(&key, &iv, &plain, true) else {
        // The derived key has the AES-256 size, so this cannot fail; report it rather than panic
        return Ok(failed(env, "Encryption failed."));
    };
    // 4. The associated data names the cipher parameters, the format and the burn flag
    let burn =
        i32::from(setting(env.config, "PrivateBinSettings.BurnAfterReading").eq_ignore_ascii_case("true"));
    let adata = json!([
        [
            to_base64(&iv),
            to_base64(&salt),
            ITERATIONS,
            BLOCK_BITS,
            TAG_BITS,
            "aes",
            "cbc",
            "none"
        ],
        format(setting(env.config, "PrivateBinSettings.Format")),
        0,
        burn
    ]);
    let expire = expiration(non_empty(env.config, "PrivateBinSettings.Expiration").unwrap_or("W1"));
    let payload = json!({ "adata": adata, "meta": { "expire": expire }, "v": 2, "ct": to_base64(&cipher) });
    // 5. A server behind basic authentication
    let mut headers = vec![("X-Requested-With".to_owned(), "JSONHttpRequest".to_owned())];
    let (user, password) = (
        setting(env.config, "PrivateBinSettings.Username"),
        setting(env.config, "PrivateBinSettings.Password"),
    );
    // Both the user name and the password are needed
    if !user.is_empty() && !password.is_empty() {
        headers.push(basic_auth_header(user, password));
    }
    let options = RequestOptions {
        body: payload.to_string().into_bytes().into(),
        content_type: CONTENT_TYPE_JSON.to_owned(),
        headers,
        ..RequestOptions::default()
    };
    let response = env.requester.send_text(HttpMethod::Post, custom_url, &options)?;
    let mut result = UploadResult::new();
    result.is_success = response.as_deref().is_some_and(|r| !r.is_empty());
    result.response = response;
    let last = env.requester.last();
    // 6. Map the answer
    if let Some(last) = last.filter(|l| l.is_success) {
        let answer = try_parse_json(&last.response_text);
        // Status 0 is success; the key stays in the fragment
        match answer {
            Some(answer) if answer.get("status").and_then(Value::as_i64) == Some(0) => {
                let text_of = |key: &str| answer.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
                result.url = Some(format!(
                    "{}#{}",
                    combine_url(custom_url, &text_of("url")),
                    base58::encode(&secret)
                ));
                result.deletion_url = Some(format!(
                    "{custom_url}?pasteid={}&deletetoken={}",
                    text_of("id"),
                    text_of("deletetoken")
                ));
            }
            Some(answer) => env
                .requester
                .add_error(answer.get("message").and_then(Value::as_str).unwrap_or("")),
            None => {}
        }
    } else if env.requester.last().is_some_and(|l| l.status_code == 401) {
        env.requester.add_error("The server requires authorization.");
    }
    result.errors = env.requester.errors();
    Ok(result)
}
