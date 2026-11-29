//! Replays the `$TS` destination requests (`fixtures/oracle/uploaders/requests.json`, generator
//! `oracle-export-requests.test.ts`): every registered destination over one filled configuration and two scripted answers.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

mod common;

use std::collections::BTreeMap;

use common::{Harness, Sent, ok};
use serde_json::Value;
use sx_uploaders::destinations::api_keys::ApiKeys;
use sx_uploaders::destinations::{Action, entries};

const CORPUS: &str = include_str!("../../../fixtures/oracle/uploaders/requests.json");

/// Replaces the random multipart boundary (20 dashes and 32 hex digits) by a marker, like the exporter.
fn normalize(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    // Scan left to right for the boundary shape
    while i < bytes.len() {
        let dashes = bytes.get(i..i + 20).is_some_and(|w| w.iter().all(|b| *b == b'-'));
        let hex = bytes
            .get(i + 20..i + 52)
            .is_some_and(|w| w.iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b)));
        // A boundary is replaced as a whole
        if dashes && hex {
            out.push_str("BOUNDARY");
            i += 52;
        } else {
            // Any other byte is copied; the text is valid UTF-8 so copy by char
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Hides what depends on the random source (the two sides seed it differently) and ignores JSON member order.
fn canon_body(body: &str) -> String {
    // A JSON body is compared as a value, so member order does not matter
    if let Ok(mut value) = serde_json::from_str::<Value>(body) {
        // PrivateBin: salt, iv and the cipher text come from the random source
        if let Some(Value::Array(adata)) = value.get_mut("adata") {
            if let Some(Value::Array(cipher)) = adata.get_mut(0) {
                cipher[0] = Value::from("R");
                cipher[1] = Value::from("R");
            }
            value["ct"] = Value::from("R");
        }
        // The masked value is the canonical text
        return value.to_string();
    }
    // Immich: the device asset id is a random hash
    let marker = "ShareX-";
    // Every id is masked to the same text
    let mut out = String::new();
    let mut rest = body;
    // Walk every marker
    while let Some(at) = rest.find(marker) {
        let tail = &rest[at + marker.len()..];
        let hex = tail.bytes().take_while(u8::is_ascii_hexdigit).count();
        // Only a 32-digit hash counts as an id
        if hex == 32 {
            out.push_str(&rest[..at]);
            out.push_str("ShareX-RANDOM");
            rest = &tail[32..];
        } else {
            out.push_str(&rest[..at + marker.len()]);
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

/// The registrations of the corpus as `ApiKeys`.
fn keys_of(pairs: &[Value]) -> ApiKeys {
    let mut keys = ApiKeys::default();
    // One arm per registration name of the corpus
    for pair in pairs {
        let value = pair[1].as_str().unwrap().to_owned();
        // One field per registration name
        match pair[0].as_str().unwrap() {
            "imgurClientId" => keys.imgur_client_id = value,
            "imgurClientSecret" => keys.imgur_client_secret = value,
            "imageShackKey" => keys.image_shack_key = value,
            "flickrKey" => keys.flickr_key = value,
            "flickrSecret" => keys.flickr_secret = value,
            "photobucketConsumerKey" => keys.photobucket_consumer_key = value,
            "photobucketConsumerSecret" => keys.photobucket_consumer_secret = value,
            "pastebinKey" => keys.pastebin_key = value,
            "mediaFireAppId" => keys.media_fire_app_id = value,
            "mediaFireApiKey" => keys.media_fire_api_key = value,
            "sendSpaceKey" => keys.send_space_key = value,
            "pasteEeApplicationKey" => keys.paste_ee_application_key = value,
            "dropboxClientId" => keys.dropbox_client_id = value,
            "dropboxClientSecret" => keys.dropbox_client_secret = value,
            "oneDriveClientId" => keys.one_drive_client_id = value,
            "oneDriveClientSecret" => keys.one_drive_client_secret = value,
            "googleClientId" => keys.google_client_id = value,
            "googleClientSecret" => keys.google_client_secret = value,
            "boxClientId" => keys.box_client_id = value,
            "boxClientSecret" => keys.box_client_secret = value,
            "bitlyClientId" => keys.bitly_client_id = value,
            "bitlyClientSecret" => keys.bitly_client_secret = value,
            "githubClientId" => keys.github_client_id = value,
            "githubClientSecret" => keys.github_client_secret = value,
            "pushbulletClientId" => keys.pushbullet_client_id = value,
            "pushbulletClientSecret" => keys.pushbullet_client_secret = value,
            "lithiioKey" => keys.lithiio_key = value,
            "streamableKey" => keys.streamable_key = value,
            other => panic!("unknown registration {other}"),
        }
    }
    keys
}

/// The recorded request as comparable text.
fn show(method: &str, url: &str, headers: &BTreeMap<String, String>, body: &str) -> String {
    let mut headers = headers.clone();
    // Plik: the original sends its JSON metadata as application/json, `$TS` sends no type (documented difference)
    // Only the Plik metadata request is touched
    if headers.contains_key("x-pliktoken") && body.starts_with("{\"files\"") {
        headers.remove("content-type");
    }
    // Dropbox: the `arg` query is JSON whose member order differs, so it is compared as a value
    let mut url = url.to_owned();
    // Only a url with the arg query
    if let Some((head, arg)) = url.split_once("?arg=") {
        let mut raw = Vec::new();
        let bytes = arg.as_bytes();
        let mut i = 0;
        // Percent-decode the query value
        while i < bytes.len() {
            let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
            // A valid escape is decoded, anything else is kept
            if bytes[i] == b'%' && hex.is_some_and(|h| u8::from_str_radix(h, 16).is_ok()) {
                raw.push(u8::from_str_radix(hex.unwrap_or("0"), 16).unwrap_or(0));
                i += 3;
            } else {
                raw.push(bytes[i]);
                i += 1;
            }
        }
        // Only a JSON value is rewritten
        if let Ok(value) = serde_json::from_slice::<Value>(&raw) {
            url = format!("{head}?arg={value}");
        }
    }
    let url = url.as_str();
    format!("{method} {url}\n  headers {headers:?}\n  body {body:?}")
}

/// The request the destination sent.
fn show_sent(sent: &Sent) -> String {
    let headers: BTreeMap<String, String> = sent
        .headers
        .iter()
        .map(|(k, v)| (k.to_lowercase(), normalize(v)))
        .collect();
    show(
        &sent.method,
        &normalize(&sent.url),
        &headers,
        &canon_body(&normalize(&sent.body())),
    )
}

/// The request the corpus recorded.
fn show_recorded(r: &Value) -> String {
    let headers: BTreeMap<String, String> = r["headers"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    show(
        r["method"].as_str().unwrap(),
        r["url"].as_str().unwrap(),
        &headers,
        &canon_body(r["body"].as_str().unwrap()),
    )
}

/// Covers: [F-DST-001], [F-DST-052], [F-DST-021]
#[test]
fn destination_requests_match_the_recorded_ts_requests() {
    let doc: Value = serde_json::from_str(CORPUS).unwrap();
    let config_owned: Vec<(String, String)> = doc["config"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    let config: Vec<(&str, &str)> = config_owned
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let keys = keys_of(doc["keys"].as_array().unwrap());
    let all = entries();
    let mut failures: Vec<String> = Vec::new();
    let mut compared = 0;
    // Every recorded run of every destination
    for row in doc["rows"].as_array().unwrap() {
        let id = row["id"].as_str().unwrap();
        let answer = row["answer"].as_str().unwrap();
        // The scripted answer of the run
        let body = if answer == "json" {
            r#"{"link":"https://e.x/y","id":"1","url":"https://e.x/y","access_token":"T","data":{"link":"https://e.x/y","id":"1","url":"https://e.x/y"}}"#
        } else {
            "https://e.x/y"
        };
        // The destination of the row
        let Some(entry) = all.iter().find(|e| e.id == id) else {
            // Only destinations that sent something must exist in Rust
            if !row["requests"].as_array().unwrap().is_empty() {
                failures.push(format!("{id}: not registered in Rust"));
            }
            continue;
        };
        // The settings check must agree with `$TS` `checkConfig`
        let cfg = sx_uploaders::types::MapConfig::from_pairs(&config);
        let ready = (entry.check)(&cfg, &keys);
        // A disagreement is a divergence
        if ready != row["ready"].as_bool().unwrap() {
            failures.push(format!("{id}: check_config is {ready}, ts {}", row["ready"]));
        }
        // A destination that is not ready is never run by the pipeline
        if !ready {
            continue;
        }
        // Flickr: nonce and signature come from the random source, which the two sides seed differently
        if id == "image:Flickr" {
            continue;
        }
        let harness = Harness::new((0..8).map(|_| ok(body)).collect(), &config).with_keys(keys.clone());
        let name = row["input"]["name"].as_str().unwrap();
        let data = row["input"]["data"].as_str().unwrap();
        // The call by kind of destination
        match entry.action {
            Action::File(run) => {
                let _ = harness.run(|env| run(env, name, data.as_bytes()));
            }
            Action::Url(run) => {
                let _ = harness.run(|env| run(env, "https://example.com/a very/long?x=1&y=2"));
            }
        }
        let sent: Vec<String> = harness.script.sent().iter().map(show_sent).collect();
        let recorded: Vec<String> = row["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(show_recorded)
            .collect();
        compared += 1;
        // The first difference of a run is the divergence
        // Any difference is a divergence
        if sent != recorded {
            let first = sent.iter().zip(&recorded).find(|(a, b)| a != b);
            failures.push(format!(
                "{id} [{answer}] {name}: ts sent {} requests, rust {}\n   ts   {}\n   rust {}",
                recorded.len(),
                sent.len(),
                first.map_or_else(
                    || recorded.get(sent.len()).cloned().unwrap_or_default(),
                    |p| p.1.clone()
                ),
                first.map_or_else(
                    || sent.get(recorded.len()).cloned().unwrap_or_default(),
                    |p| p.0.clone()
                ),
            ));
        }
    }
    assert!(compared >= 190, "only {compared} runs compared");
    assert!(
        failures.is_empty(),
        "{} of {compared} diverge:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
