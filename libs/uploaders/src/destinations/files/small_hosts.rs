//! The small file hosts: Pomf, Uguu, transfer.sh, s-ul, Lambda, img.fish and LobFile.
//!
//! Original: `FileUploaders/{Pomf,Uguu,Transfersh,Sul,Lambda,ImgFish,LobFile}.cs`. Ported from: `$TS destinations/file-hosts.ts`.

use serde_json::Value;

use crate::destinations::common::{
    combine_url, fix_url_prefix, has_url_prefix, non_empty, number, setting, try_parse_json,
};
use crate::destinations::{Env, Uploaded};
use crate::request::FileOptions;
use sx_http_codec::HttpMethod;

/// The text member `name` of a JSON object, empty when absent or not text.
fn text_of(answer: Option<&Value>, name: &str) -> String {
    answer
        .and_then(|a| a.get(name))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

/// Original: `Pomf.CheckConfig`.
pub fn pomf_check(config: &dyn crate::types::ConfigSource) -> bool {
    non_empty(config, "PomfUploader.UploadURL").is_some()
}

/// Original: `Pomf.Upload`: the first file of the answer; a relative address gets the host's result address.
pub fn pomf_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let upload_url = setting(env.config, "PomfUploader.UploadURL");
    let mut result =
        env.requester
            .send_file(upload_url, data, file_name, "files[]", &FileOptions::default())?;
    // Only a successful request has an answer to map
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        let files = answer
            .as_ref()
            .and_then(|a| a.get("files"))
            .and_then(Value::as_array);
        // A reported success with at least one file
        if let (Some(true), Some(first)) = (
            answer
                .as_ref()
                .and_then(|a| a.get("success"))
                .and_then(Value::as_bool),
            files.and_then(|f| f.first()),
        ) {
            let mut url = text_of(Some(first), "url");
            let result_url = setting(env.config, "PomfUploader.ResultURL");
            // A relative address is completed with the host's result address
            if !has_url_prefix(&url) && !result_url.is_empty() {
                url = combine_url(&fix_url_prefix(result_url), &url);
            }
            result.url = Some(url);
        }
    }
    Ok(result)
}

/// Original: `Uguu.Upload`: the text answer is the address.
pub fn uguu_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let mut result = env.requester.send_file(
        "https://uguu.se/upload.php?output=text",
        data,
        file_name,
        "files[]",
        &FileOptions::default(),
    )?;
    // The answer is the address itself
    if result.is_success {
        result.url = result.response.clone();
    }
    Ok(result)
}

/// Original: `Transfersh.Upload`: the answer is the address followed by a newline.
pub fn transfersh_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let mut result = env.requester.send_file(
        "https://transfer.sh",
        data,
        file_name,
        "file",
        &FileOptions::default(),
    )?;
    // The trailing newline is not part of the address
    if result.is_success {
        result.url = Some(result.response.clone().unwrap_or_default().trim().to_owned());
    }
    Ok(result)
}

/// Original: `Sul.CheckConfig`.
pub fn sul_check(config: &dyn crate::types::ConfigSource) -> bool {
    non_empty(config, "SulAPIKey").is_some()
}

/// Original: `Sul.Upload`: the answer carries the address parts or an error text.
pub fn sul_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let host = "https://s-ul.eu";
    let key = setting(env.config, "SulAPIKey");
    let options = FileOptions {
        args: vec![
            ("wizard".to_owned(), "true".to_owned()),
            ("key".to_owned(), key.to_owned()),
            ("client".to_owned(), "sharex-native".to_owned()),
        ],
        ..FileOptions::default()
    };
    let mut result = env.requester.send_file(
        &combine_url(host, "api/v1/upload"),
        data,
        file_name,
        "file",
        &options,
    )?;
    // Only a successful request has an answer to map
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        let error = text_of(answer.as_ref(), "error");
        let protocol = text_of(answer.as_ref(), "protocol");
        // An error text or a missing protocol is a failure
        if !error.is_empty() || protocol.is_empty() {
            let message = if error.is_empty() {
                "A generic error occurred. Contact support@s-ul.eu."
            } else {
                &error
            };
            env.requester.add_error(message);
            result.errors = env.requester.errors();
        } else {
            let file = text_of(answer.as_ref(), "filename");
            result.url = Some(format!(
                "{protocol}{}/{file}{}",
                text_of(answer.as_ref(), "domain"),
                text_of(answer.as_ref(), "extension")
            ));
            result.deletion_url = Some(combine_url(host, &format!("delete.php?key={key}&file={file}")));
        }
    }
    Ok(result)
}

/// Original: `Lambda.CheckConfig`.
pub fn lambda_check(config: &dyn crate::types::ConfigSource) -> bool {
    non_empty(config, "LambdaSettings.UserAPIKey").is_some()
}

/// Original: `Lambda.Upload`: a `PUT` with the key; the answer's address is relative to the host.
pub fn lambda_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let options = FileOptions {
        args: vec![(
            "api_key".to_owned(),
            setting(env.config, "LambdaSettings.UserAPIKey").to_owned(),
        )],
        method: Some(HttpMethod::Put),
        ..FileOptions::default()
    };
    let mut result =
        env.requester
            .send_file("https://lbda.net/api/upload", data, file_name, "file", &options)?;
    // No answer at all: the key is the usual culprit
    let Some(response) = result.response.clone() else {
        env.requester
            .add_error("The upload failed for an unknown reason. Check your API key.");
        result.errors = env.requester.errors();
        // A failed request: the result carries the errors
        return Ok(result);
    };
    let answer = try_parse_json(&response);
    // The old λ.pw address is corrected to lbda.net; an unset address is the default host
    let configured = setting(env.config, "LambdaSettings.UploadURL");
    // The old address is replaced, an empty one falls back to the same default
    let host = if configured.is_empty() || configured == "https://λ.pw/" {
        "https://lbda.net/"
    } else {
        configured
    };
    // A good answer carries the address relative to the host
    if result.is_success {
        result.url = Some(format!("{host}{}", text_of(answer.as_ref(), "url")));
    } else {
        // The host's own error list is reported
        for message in answer
            .as_ref()
            .and_then(|a| a.get("errors"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            env.requester.add_error(message);
        }
        result.errors = env.requester.errors();
    }
    Ok(result)
}

/// Original: `ImgFish.CheckConfig`: the id length must be in range.
pub fn imgfish_check(config: &dyn crate::types::ConfigSource) -> bool {
    (8..=32).contains(&number(config, "ImgFishSettings.FileIDLength", 8))
}

/// Original: `ImgFish.Upload`.
pub fn imgfish_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let mut headers = vec![("Accept".to_owned(), "application/json".to_owned())];
    let key = setting(env.config, "ImgFishSettings.APIKey");
    // An API key identifies the account
    if !key.trim().is_empty() {
        headers.push(("x-api-key".to_owned(), key.to_owned()));
    }
    let options = FileOptions {
        args: vec![(
            "length".to_owned(),
            number(env.config, "ImgFishSettings.FileIDLength", 8).to_string(),
        )],
        headers,
        ..FileOptions::default()
    };
    let mut result = env
        .requester
        .send_file("https://img.fish/up", data, file_name, "file", &options)?;
    // Only a successful request has an answer to map
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        let error = text_of(answer.as_ref(), "error");
        let link = text_of(answer.as_ref(), "link");
        // An error text, then a missing link, each fail the upload
        if !error.is_empty() {
            env.requester.add_error(&error);
            result.is_success = false;
            result.errors = env.requester.errors();
        } else if link.is_empty() {
            env.requester.add_error("Unknown error");
            result.is_success = false;
            result.errors = env.requester.errors();
        } else {
            result.url = Some(link);
            result.deletion_url = Some(text_of(answer.as_ref(), "destroy"));
        }
    }
    Ok(result)
}

/// Original: `LobFile.CheckConfig`.
pub fn lobfile_check(config: &dyn crate::types::ConfigSource) -> bool {
    non_empty(config, "LithiioSettings.UserAPIKey").is_some()
}

/// Original: `LobFile.Upload`.
pub fn lobfile_upload(env: &Env<'_>, file_name: &str, data: &[u8]) -> Uploaded {
    let options = FileOptions {
        args: vec![(
            "api_key".to_owned(),
            setting(env.config, "LithiioSettings.UserAPIKey").to_owned(),
        )],
        ..FileOptions::default()
    };
    let mut result = env.requester.send_file(
        "https://lobfile.com/api/v3/upload",
        data,
        file_name,
        "file",
        &options,
    )?;
    // Only a successful request has an answer to map
    if result.is_success {
        let answer = result.response.as_deref().and_then(try_parse_json);
        // The answer says whether the host accepted the file
        if answer
            .as_ref()
            .and_then(|a| a.get("Success"))
            .and_then(Value::as_bool)
            == Some(true)
        {
            result.url = Some(text_of(answer.as_ref(), "URL"));
        } else {
            env.requester.add_error(&text_of(answer.as_ref(), "Error"));
            result.errors = env.requester.errors();
        }
    }
    Ok(result)
}

/// The outcome of fetching the LobFile API key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyFetch {
    /// The account's key.
    Key(String),
    /// The host refused the login with this error text.
    Refused(String),
    /// A failed request or an empty answer.
    Missing,
}

/// Original: `LobFile.FetchAPIKeyAsync`: the account's API key for an e-mail and password.
pub fn fetch_lobfile_api_key(
    env: &Env<'_>,
    email: &str,
    password: &str,
) -> Result<KeyFetch, crate::request::Cancelled> {
    let response = env.requester.send_multipart(
        "https://lobfile.com/api/v3/fetch-api-key",
        &[("email", email), ("password", password)],
        &[],
        HttpMethod::Post,
    )?;
    // A failed request or an empty answer has no key
    let Some(text) = response.filter(|t| !t.is_empty()) else {
        return Ok(KeyFetch::Missing);
    };
    let answer = try_parse_json(&text);
    // The host refused the login: its error text is the failure
    if answer
        .as_ref()
        .and_then(|a| a.get("Success"))
        .and_then(Value::as_bool)
        != Some(true)
    {
        // The host refused the key request: its error text is the outcome
        return Ok(KeyFetch::Refused(text_of(answer.as_ref(), "Error")));
    }
    let key = text_of(answer.as_ref(), "API_Key");
    // A granted login without a key counts as missing
    if key.is_empty() {
        return Ok(KeyFetch::Missing);
    }
    Ok(KeyFetch::Key(key))
}
