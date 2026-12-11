//! `sharex sxcu test`: a custom uploader (`.sxcu`) tested like the window's test button.
//!
//! Ported from: `$TS` `apps/cli/test/sxcu.test.ts` (3 cases). The mock host answers `/up` with a JSON link and `/fail`
//! with a server error.

use crate::support::{Cli, EXIT_FAILED, EXIT_NOT_FOUND, EXIT_OK, body_of, json_reply, mock, typed_reply};
use serde_json::{Value, json};
use sx_e2e_client::mock_http::{MockReply, MockServer};

/// The JSON link the host answers for upload number `n` (1-based, in the order the requests arrive).
fn link(n: u32) -> MockReply {
    json_reply(&format!(r#"{{"link":"https://cdn.example/{n}"}}"#))
}

/// The mock host: `/up` answers a numbered JSON link per request, `/fail` answers 500.
fn sxcu_host() -> MockServer {
    let host = mock();
    // A server error for the failing uploader
    host.reply(
        "POST /fail",
        MockReply {
            status: 500,
            ..typed_reply("text/plain", "broken")
        },
    );
    // Each upload gets the next number; the last one repeats
    host.reply_sequence("POST /up*", vec![link(1), link(2), link(3), link(4)]);
    host
}

/// A `.sxcu` for every destination type, posting the file or the input to the mock; `over` replaces keys.
fn sxcu(base: &str, over: &Value) -> String {
    let mut document = json!({
        "Version": "17.0.0", "Name": "Mock",
        "DestinationType": "ImageUploader, TextUploader, FileUploader, URLShortener, URLSharingService",
        "RequestMethod": "POST", "RequestURL": format!("{base}/up"), "Body": "MultipartFormData",
        "FileFormName": "file", "Arguments": { "input": "{input}" }, "URL": "{json:link}"
    });
    // The overrides replace the defaults key by key
    if let (Some(target), Some(changes)) = (document.as_object_mut(), over.as_object()) {
        // Each override key replaces the default of the same name
        for (key, value) in changes {
            target.insert(key.clone(), value.clone());
        }
    }
    document.to_string()
}

/// Covers: [F-CU-18][FS-09-09]
/// Ported: $TS apps/cli/test/sxcu.test.ts:51
/// "[F-CU-18] tests the first declared destination with the sample picture, or the given file; --json has the raw response"
#[test]
fn tests_the_first_declared_destination_with_the_sample_picture_or_the_given_file() {
    let host = sxcu_host();
    let cli = Cli::new();
    // Setup: the uploader and a file of our own
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    cli.write("mine.bin", "MY-BYTES");
    // No input: the image test uploads the 1x1 sample picture named Test.png
    cli.run(&["sxcu", "test", "mock.sxcu"])
        .exits(EXIT_OK)
        .stdout_is("https://cdn.example/1\n");
    assert!(body_of(&host, 0).contains("filename=\"Test.png\""));
    // The file test with our file; JSON carries the kind, status and the raw response
    let file = cli.run(&[
        "sxcu",
        "test",
        "mock.sxcu",
        "mine.bin",
        "--type",
        "file",
        "--json",
    ]);
    assert!(body_of(&host, 1).contains("MY-BYTES"));
    file.json_matches(&json!({
        "ok": true, "kind": "FileUploader", "status": "completed", "url": "https://cdn.example/2",
        "errors": [], "responseText": "{\"link\":\"https://cdn.example/2\"}"
    }));
}

/// Covers: [F-CU-18]
/// Ported: $TS apps/cli/test/sxcu.test.ts:68
/// "[F-CU-18] the text test uploads the argument or standard input; URL tests send the given link"
#[test]
fn the_text_test_uploads_the_argument_or_standard_input_and_url_tests_send_the_given_link() {
    let host = sxcu_host();
    let cli = Cli::new();
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    // The text, then the piped text, then a shortener and a sharing test with our link
    cli.run(&["sxcu", "test", "mock.sxcu", "hello text", "--type", "text"])
        .exits(EXIT_OK);
    cli.run_stdin(&["sxcu", "test", "mock.sxcu", "-", "-t", "text"], b"piped text")
        .exits(EXIT_OK);
    cli.run(&[
        "sxcu",
        "test",
        "mock.sxcu",
        "https://example.com/long",
        "--type",
        "shortener",
    ])
    .stdout_is("https://cdn.example/3\n");
    cli.run(&["sxcu", "test", "mock.sxcu", "--type", "sharing"])
        .exits(EXIT_OK);
    // Each request carried its own input; the sharing test without a link sends the default one
    assert!(body_of(&host, 0).contains("hello text"));
    assert!(body_of(&host, 1).contains("piped text"));
    assert!(body_of(&host, 2).contains("https://example.com/long"));
    assert!(body_of(&host, 3).contains("https://getsharex.com"));
}

/// Covers: [F-CU-18]
/// Ported: $TS apps/cli/test/sxcu.test.ts:81
/// "[F-CU-18] a failing uploader exits 1 with its errors; usage mistakes exit 2"
#[test]
fn a_failing_uploader_exits_1_with_its_errors_and_usage_mistakes_exit_2() {
    let host = sxcu_host();
    let cli = Cli::new();
    // Setup: one uploader answering 500, one declaring no destination
    cli.write(
        "fail.sxcu",
        sxcu(
            &host.url(),
            &json!({ "RequestURL": format!("{}/fail", host.url()) }),
        ),
    );
    cli.write(
        "none.sxcu",
        sxcu(&host.url(), &json!({ "DestinationType": "None" })),
    );
    // The server error is a failed test with the JSON status
    let failed = cli.run(&["sxcu", "test", "fail.sxcu", "--json"]);
    failed.exits(EXIT_FAILED);
    failed.json_matches(&json!({ "ok": false, "status": "failed" }));
    // No sub-command, an unknown --type, a text test without text, a file without destinations
    cli.run(&["sxcu"]).usage_error("sxcu");
    cli.run(&["sxcu", "test", "fail.sxcu", "--type", "video"])
        .usage_error("sxcu");
    cli.run(&["sxcu", "test", "fail.sxcu", "--type", "text"])
        .usage_error("sxcu");
    cli.run(&["sxcu", "test", "none.sxcu"]).usage_error("sxcu");
    // A missing file is a missing input
    cli.run(&["sxcu", "test", "missing.sxcu"]).exits(EXIT_NOT_FOUND);
}
