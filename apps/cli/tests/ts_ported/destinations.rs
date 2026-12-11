//! `sharex upload --destination / --workflow`, `sharex shorten` and `sharex share` with the desktop's settings and
//! environment secrets.
//!
//! Ported from: `$TS` `apps/cli/test/destinations.test.ts` (11 cases). The mock host plays Chevereto, YOURLS and a custom
//! (`.sxcu`) endpoint; it is the only fake.

use crate::support::{Cli, EXIT_FAILED, EXIT_OK, body_of, json_reply, mock, png, typed_reply, url_of};
use serde_json::{Value, json};
use sx_e2e_client::mock_http::MockServer;

/// The mock hosts: a Chevereto API, a YOURLS API and a custom (`.sxcu`) shortener / sharing endpoint.
fn destinations_host() -> MockServer {
    let host = mock();
    // Chevereto answers JSON with the image's URL (whatever the method)
    let chevereto = json_reply(
        r#"{"image":{"url":"https://img.example/a.png","thumb":{"url":"https://img.example/t.png"}}}"#,
    );
    host.reply("POST /chevereto*", chevereto.clone());
    host.reply("GET /chevereto*", chevereto);
    // YOURLS (format=simple) answers the short URL as plain text
    let yourls = typed_reply("text/plain", "https://sho.rt/y");
    host.reply("POST /yourls*", yourls.clone());
    host.reply("GET /yourls*", yourls);
    // The custom endpoint answers a JSON `short` field
    host.reply("POST /custom", json_reply(r#"{"short":"https://sho.rt/c"}"#));
    host
}

/// `UploadersConfig` with Chevereto, YOURLS and an email account pointing at the mock host (the secrets are not in the
/// file). The SMTP port 1 is closed: nothing can be delivered.
fn uploaders_config(base: &str) -> Value {
    json!({
        "CheveretoUploader": { "UploadURL": format!("{base}/chevereto/api/1/upload") },
        "CheveretoDirectURL": true,
        "YourlsAPIURL": format!("{base}/yourls-api.php"),
        "EmailSmtpServer": "127.0.0.1",
        "EmailSmtpPort": 1,
        "EmailFrom": "me@example.com",
        "EmailRememberLastTo": false
    })
}

/// The secrets the desktop keeps in its keychain, given to the command line through the environment.
fn secrets() -> String {
    json!({
        "uploaders.CheveretoUploader.APIKey": "chev-key",
        "uploaders.YourlsSignature": "sig-123",
        "uploaders.EmailPassword": "pw"
    })
    .to_string()
}

/// A `.sxcu` URL shortener or sharing service on the mock host.
fn url_sxcu(destination_type: &str, base: &str) -> String {
    json!({
        "Version": "17.0.0", "Name": "Short", "DestinationType": destination_type, "RequestMethod": "POST",
        "RequestURL": format!("{base}/custom"), "Body": "MultipartFormData",
        "Arguments": { "link": "{input}" }, "URL": "{json:short}"
    })
    .to_string()
}

/// Covers: [F-SET-03]
/// Ported: $TS apps/cli/test/destinations.test.ts:77
/// "[F-SET-03] --destination sends to a built-in host configured in UploadersConfig with its key from SHAREX_SECRETS; nothing is written"
#[test]
fn destination_sends_to_a_built_in_host_with_its_key_from_the_secrets_and_writes_nothing() {
    let host = destinations_host();
    let secrets = secrets();
    let cli = Cli::with_env(&[("SHAREX_SECRETS", &secrets)]);
    // Setup: the desktop's uploaders settings (no key in the file) and a picture
    let personal = cli.write_personal(&[("UploadersConfig.json", uploaders_config(&host.url()))]);
    let before = std::fs::read_to_string(personal.join("UploadersConfig.json")).expect("settings");
    cli.write("a.png", png(1, 1, 255, 0, 0));
    let result = cli.run(&["upload", "a.png", "--destination", "chevereto", "--json"]);
    result.exits(EXIT_OK);
    // The key came from the environment; the picture went to Chevereto's API
    assert_eq!(url_of(&host, 0), "/chevereto/api/1/upload");
    assert!(body_of(&host, 0).contains("chev-key"));
    result.json_matches(&json!({
        "ok": true, "url": "https://img.example/a.png",
        "thumbnailUrl": "https://img.example/t.png", "destination": "image:Chevereto"
    }));
    // The settings are read only: the file is unchanged and no other file appeared
    assert_eq!(
        std::fs::read_to_string(personal.join("UploadersConfig.json")).expect("settings"),
        before
    );
    let mut names: Vec<String> = std::fs::read_dir(&personal)
        .expect("the personal folder")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["UploadersConfig.json"]);
}

/// Covers: [F-HK-13]
/// Ported: $TS apps/cli/test/destinations.test.ts:96
/// "[F-HK-13] --workflow uses the destination of the workflow with that exact description"
#[test]
fn workflow_uses_the_destination_of_the_workflow_with_that_exact_description() {
    let host = destinations_host();
    let secrets = secrets();
    let cli = Cli::with_env(&[("SHAREX_SECRETS", &secrets)]);
    // Setup: a workflow that sends images to Chevereto, while the defaults keep Imgur
    let workflow = json!({
        "HotkeyInfo": { "Hotkey": "None" },
        "TaskSettings": {
            "Description": "To Chevereto", "Job": "ClipboardUpload",
            "UseDefaultDestinations": false, "ImageDestination": "Chevereto"
        }
    });
    cli.write_personal(&[
        ("UploadersConfig.json", uploaders_config(&host.url())),
        ("HotkeysConfig.json", json!({ "Hotkeys": [workflow] })),
    ]);
    cli.write("a.png", png(1, 1, 255, 0, 0));
    cli.run(&["upload", "a.png", "--workflow", "To Chevereto"])
        .exits(EXIT_OK)
        .stdout_is("https://img.example/a.png\n");
    assert_eq!(url_of(&host, 0), "/chevereto/api/1/upload");
    // The match is exact and case-sensitive (Original: -task); an unknown workflow is a usage error
    cli.run(&["upload", "a.png", "--workflow", "to chevereto"])
        .usage_error("upload")
        .stderr_has("No workflow is named \"to chevereto\".");
}

/// Covers: [F-SET-03]
/// Ported: $TS apps/cli/test/destinations.test.ts:113
/// "[F-SET-03] a host without its secret reports the configuration error; bad destination and flag mixes are usage errors"
#[test]
fn a_host_without_its_secret_reports_the_configuration_error_and_bad_flag_mixes_are_usage_errors() {
    let host = destinations_host();
    // Setup: settings with Chevereto's URL but no SHAREX_SECRETS (the key is missing)
    let cli = Cli::new();
    cli.write_personal(&[("UploadersConfig.json", uploaders_config(&host.url()))]);
    cli.write("a.png", png(1, 1, 255, 0, 0));
    cli.write("mock.sxcu", url_sxcu("ImageUploader", &host.url()));
    cli.run(&["upload", "a.png", "--destination", "Chevereto"])
        .exits(EXIT_FAILED)
        .stderr_has("Chevereto configuration is invalid or missing");
    // An unknown host lists the valid ones
    cli.run(&["upload", "a.png", "--destination", "Nowhere"])
        .usage_error("upload")
        .stderr_has("Use one of: Imgur");
    // --uploader cannot be mixed with the settings' choices
    cli.run(&[
        "upload",
        "a.png",
        "--uploader",
        "mock.sxcu",
        "--destination",
        "Imgur",
    ])
    .usage_error("upload");
    // An invalid privacy is refused
    cli.run(&[
        "upload",
        "a.png",
        "--destination",
        "YouTube",
        "--privacy",
        "secret",
    ])
    .usage_error("upload");
}

/// Covers: [F-SET-03]
/// Ported: $TS apps/cli/test/destinations.test.ts:130
/// "[F-SET-03] SHAREX_SECRETS_FILE gives the secrets from a file; a broken secrets value fails without echoing it"
#[test]
fn secrets_file_gives_the_secrets_and_a_broken_secrets_value_fails_without_echoing_it() {
    let host = destinations_host();
    // Setup: the key in a secrets file instead of the variable (a relative path is taken from the working directory)
    let from_file = Cli::with_env(&[("SHAREX_SECRETS_FILE", "secrets.json")]);
    from_file.write_personal(&[("UploadersConfig.json", uploaders_config(&host.url()))]);
    from_file.write("a.png", png(1, 1, 255, 0, 0));
    from_file.write(
        "secrets.json",
        json!({ "uploaders.CheveretoUploader.APIKey": "file-key" }).to_string(),
    );
    from_file
        .run(&["upload", "a.png", "--destination", "Chevereto"])
        .exits(EXIT_OK);
    assert!(body_of(&host, 0).contains("file-key"));
    // Setup: SHAREX_SECRETS is not JSON
    let broken = Cli::with_env(&[("SHAREX_SECRETS", "not-json-secret")]);
    broken.write("a.png", png(1, 1, 255, 0, 0));
    let result = broken.run(&["upload", "a.png", "--destination", "Chevereto"]);
    // The variable is named, its value never printed
    result
        .exits(EXIT_FAILED)
        .stderr_has("SHAREX_SECRETS is not a JSON object of secrets.")
        .stderr_lacks("not-json-secret");
}

/// Covers: [F-UP-17][F-DST-065]
/// Ported: $TS apps/cli/test/destinations.test.ts:154
/// "[F-UP-17][F-DST-065] a .sxcu URL shortener (sandbox) prints the short URL; --json names the service"
#[test]
fn a_sxcu_url_shortener_prints_the_short_url_and_json_names_the_service() {
    let host = destinations_host();
    let cli = Cli::new();
    // Setup: the custom shortener sends the long URL as `link`
    cli.write("short.sxcu", url_sxcu("URLShortener", &host.url()));
    cli.run(&[
        "shorten",
        "https://example.com/a/very/long/path",
        "--uploader",
        "short.sxcu",
    ])
    .exits(EXIT_OK)
    .stdout_is("https://sho.rt/c\n");
    assert!(body_of(&host, 0).contains("https://example.com/a/very/long/path"));
    // --json names the service the uploader file declared
    cli.run(&["shorten", "https://example.com/x", "-u", "short.sxcu", "--json"])
        .json_matches(&json!({ "ok": true, "url": "https://sho.rt/c", "service": "CustomURLShortener" }));
}

/// Covers: [F-UP-17][F-DST-057]
/// Ported: $TS apps/cli/test/destinations.test.ts:167
/// "[F-UP-17][F-DST-057] --service YOURLS uses the desktop's YOURLS settings and the signature from the environment"
#[test]
fn service_yourls_uses_the_desktops_settings_and_the_signature_from_the_environment() {
    let host = destinations_host();
    let secrets = secrets();
    let cli = Cli::with_env(&[("SHAREX_SECRETS", &secrets)]);
    // Setup: YOURLS configured, its signature only in SHAREX_SECRETS
    cli.write_personal(&[("UploadersConfig.json", uploaders_config(&host.url()))]);
    let result = cli.run(&[
        "shorten",
        "https://example.com/long",
        "--service",
        "yourls",
        "--json",
    ]);
    result.exits(EXIT_OK);
    // The signature, the action and the URL went to the API; the plain-text answer is the short URL
    assert_eq!(url_of(&host, 0), "/yourls-api.php");
    assert!(body_of(&host, 0).contains("sig-123"));
    assert!(body_of(&host, 0).contains("shorturl"));
    result.json_matches(&json!({ "ok": true, "url": "https://sho.rt/y", "service": "YOURLS" }));
}

/// Covers: [F-UP-17]
/// Ported: $TS apps/cli/test/destinations.test.ts:182
/// "[F-UP-17] --workflow picks the workflow's shortener; a missing URL or an unknown service is a usage error"
#[test]
fn workflow_picks_the_workflows_shortener_and_bad_arguments_are_usage_errors() {
    let host = destinations_host();
    let secrets = secrets();
    let cli = Cli::with_env(&[("SHAREX_SECRETS", &secrets)]);
    // Setup: a workflow whose URL shortener is YOURLS (the defaults use bit.ly)
    let workflow = json!({
        "HotkeyInfo": {},
        "TaskSettings": {
            "Description": "Short", "Job": "ShortenURL",
            "UseDefaultDestinations": false, "URLShortenerDestination": "YOURLS"
        }
    });
    cli.write_personal(&[
        ("UploadersConfig.json", uploaders_config(&host.url())),
        ("HotkeysConfig.json", json!({ "Hotkeys": [workflow] })),
    ]);
    cli.run(&["shorten", "https://example.com/w", "--workflow", "Short"])
        .ok()
        .stdout_is("https://sho.rt/y\n");
    assert_eq!(url_of(&host, 0), "/yourls-api.php");
    // No URL, and a service the shorteners do not have, are usage errors of `shorten`
    cli.run(&["shorten"]).usage_error("shorten");
    cli.run(&["shorten", "https://x", "--service", "nope"])
        .usage_error("shorten");
}

/// Covers: [F-UP-17]
/// Ported: $TS apps/cli/test/destinations.test.ts:195
/// "[F-UP-17] an unconfigured shortener fails with the configuration message (exit 1)"
#[test]
fn an_unconfigured_shortener_fails_with_the_configuration_message() {
    let cli = Cli::new();
    // No settings at all: YOURLS has no API URL / signature
    cli.run(&["shorten", "https://example.com/z", "--service", "YOURLS"])
        .exits(EXIT_FAILED)
        .stderr_has("yourls.org configuration is invalid or missing");
}

/// Covers: [F-UP-18][F-DST-068][F-DST-067]
/// Ported: $TS apps/cli/test/destinations.test.ts:206
/// "[F-UP-18][F-DST-068][F-DST-067] a social site's share page is printed instead of opened; --json lists it"
#[test]
fn a_social_sites_share_page_is_printed_instead_of_opened_and_json_lists_it() {
    let cli = Cli::new();
    // The address is encoded into the site's share template
    cli.run(&["share", "https://example.com/p?q=1", "--service", "Reddit"])
        .exits(EXIT_OK)
        .stdout_is("https://www.reddit.com/submit?url=https%3A%2F%2Fexample.com%2Fp%3Fq%3D1\n");
    // --json names the service and lists the pages that would have opened
    cli.run(&["share", "https://example.com/", "--service", "facebook", "--json"])
        .json_matches(&json!({
            "ok": true, "service": "Facebook",
            "opened": ["https://www.facebook.com/sharer/sharer.php?u=https%3A%2F%2Fexample.com%2F"]
        }));
}

/// Covers: [F-UP-18][F-DST-066]
/// Ported: $TS apps/cli/test/destinations.test.ts:216
/// "[F-UP-18][F-DST-066] Email without --to (and nothing remembered) fails fast naming the flag; with --to it reaches the mail server"
#[test]
fn email_without_to_fails_fast_naming_the_flag_and_with_to_it_reaches_the_mail_server() {
    let host = destinations_host();
    let secrets = secrets();
    let cli = Cli::with_env(&[("SHAREX_SECRETS", &secrets)]);
    // Setup: an email account whose SMTP port is closed (nothing can be delivered)
    cli.write_personal(&[("UploadersConfig.json", uploaders_config(&host.url()))]);
    cli.run(&["share", "https://example.com/", "--service", "Email"])
        .exits(EXIT_FAILED)
        .stderr_has("Email needs --to <address> on the command line");
    // With --to the window is answered and the send is tried: the failure is the mail server's, not the window's
    let sent = cli.run(&[
        "share",
        "https://example.com/",
        "--service",
        "Email",
        "--to",
        "you@example.com",
        "--subject",
        "Look",
        "--json",
    ]);
    sent.exits(EXIT_FAILED);
    let report = sent.json();
    let errors: Vec<String> = report["errors"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|e| e.as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(!errors.join(" ").contains("--to"), "{}", sent.describe());
    assert!(!errors.is_empty(), "{}", sent.describe());
}

/// Covers: [F-UP-18]
/// Ported: $TS apps/cli/test/destinations.test.ts:232
/// "[F-UP-18] a .sxcu URL sharing service sends the URL; a missing URL is a usage error"
#[test]
fn a_sxcu_url_sharing_service_sends_the_url_and_a_missing_url_is_a_usage_error() {
    let host = destinations_host();
    let cli = Cli::new();
    // Setup: the custom sharing service posts the URL to the mock
    cli.write("share.sxcu", url_sxcu("URLSharingService", &host.url()));
    let result = cli.run(&[
        "share",
        "https://example.com/s",
        "--uploader",
        "share.sxcu",
        "--json",
    ]);
    result.exits(EXIT_OK);
    assert!(body_of(&host, 0).contains("https://example.com/s"));
    result.json_matches(&json!({ "ok": true, "service": "CustomURLSharingService" }));
    // No URL is a usage error of `share`
    cli.run(&["share"]).usage_error("share");
}
