//! `sharex upload` with a custom uploader: `--answer`, fail fast, `{outputbox}` to standard output.
//!
//! Ported from: `$TS` `apps/cli/test/upload.test.ts` (6 cases). The mock host serves a download under `/files/` and
//! answers an upload with a numbered JSON link.

use crate::support::{Cli, EXIT_FAILED, EXIT_OK, body_of, calls_of, json_reply, mock, typed_reply, url_of};
use serde_json::{Value, json};
use sx_e2e_client::mock_http::{MockReply, MockServer};

/// The JSON link the host answers for the request that arrived `n`-th (the download counts as one).
fn link(n: u32) -> MockReply {
    json_reply(&format!(r#"{{"link":"https://cdn.example/{n}"}}"#))
}

/// A mock host that answers `route` with the numbered link, and serves a named download under `/files/`.
fn upload_host(route: &str, n: u32) -> MockServer {
    let host = mock();
    // A file to download, named by the server
    host.reply(
        "GET /files/*",
        MockReply {
            headers: vec![
                ("Content-Type".to_owned(), "text/plain".to_owned()),
                (
                    "Content-Disposition".to_owned(),
                    "attachment; filename=\"served.txt\"".to_owned(),
                ),
            ],
            ..typed_reply("text/plain", "downloaded bytes")
        },
    );
    // The upload records itself and answers a link
    host.reply(route, link(n));
    host
}

/// A `.sxcu` whose request path is chosen by `{select}` and whose URL is shown in an `{outputbox}` before it is returned.
fn sxcu(base: &str, over: &Value) -> String {
    let mut document = json!({
        "Version": "17.0.0", "Name": "Mock", "DestinationType": "ImageUploader, TextUploader, FileUploader",
        "RequestMethod": "POST", "RequestURL": format!("{base}/{{select:eu|us}}/upload"),
        "Body": "MultipartFormData", "FileFormName": "file", "Arguments": { "note": "{inputbox:Note|n}" },
        "URL": "{outputbox:Uploaded|{json:link}}{json:link}"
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

/// Covers: [FS-09-09]
/// Ported: $TS apps/cli/test/upload.test.ts:52
/// "[FS-09-09] a file upload takes {select} and {inputbox} from --answer and prints the output box and the URL"
#[test]
fn a_file_upload_takes_select_and_inputbox_from_answer_and_prints_the_output_box_and_the_url() {
    let host = upload_host("POST /us/upload", 1);
    let cli = Cli::new();
    // Setup: the uploader and a text file to upload
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    cli.write("a.bin", "FILE-BYTES");
    let result = cli.run(&[
        "upload",
        "a.bin",
        "--uploader",
        "mock.sxcu",
        "--answer",
        "select:1=us",
        "--answer",
        "inputbox=hello",
    ]);
    result.exits(EXIT_OK);
    // The select answer chose the path; the inputbox answer filled the argument; the file is the form part
    assert_eq!(url_of(&host, 0), "/us/upload");
    assert!(body_of(&host, 0).contains("hello"));
    assert!(body_of(&host, 0).contains("FILE-BYTES"));
    // stdout: the output box text, then the URL
    result.stdout_is("https://cdn.example/1\nhttps://cdn.example/1\n");
}

/// Covers: [FS-09-09]
/// Ported: $TS apps/cli/test/upload.test.ts:69
/// "[FS-09-09] a missing answer fails fast: exit code 1, the message names the flag, nothing is sent"
#[test]
fn a_missing_answer_fails_fast_names_the_flag_and_sends_nothing() {
    let host = upload_host("POST /us/upload", 1);
    let cli = Cli::new();
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    cli.write("a.bin", "X");
    // No --answer and no terminal (the run has no terminal on standard input)
    let result = cli.run(&["upload", "a.bin", "--uploader", "mock.sxcu"]);
    result
        .exits(EXIT_FAILED)
        .stderr_has("custom uploader needs an answer for {select} #1 (use --answer)")
        .stdout_is("");
    // Nothing reached the host
    assert_eq!(calls_of(&host), Vec::<String>::new());
}

/// Covers: [FS-09-09]
/// Ported: $TS apps/cli/test/upload.test.ts:83
/// "[FS-09-09] --text uploads the argument as text; the `prompt` alias and a select position answer"
#[test]
fn text_uploads_the_argument_as_text_with_the_prompt_alias_and_a_select_position_answer() {
    let host = upload_host("POST /eu/upload", 1);
    let cli = Cli::new();
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    let result = cli.run(&[
        "upload",
        "some text",
        "--text",
        "--uploader",
        "mock.sxcu",
        "-a",
        "select=1",
        "-a",
        "prompt:1=typed",
    ]);
    result.exits(EXIT_OK);
    // Position 1 is "eu"; the text is the form part
    assert_eq!(url_of(&host, 0), "/eu/upload");
    assert!(body_of(&host, 0).contains("some text"));
    assert!(body_of(&host, 0).contains("typed"));
}

/// Covers: [FS-09-09]
/// Ported: $TS apps/cli/test/upload.test.ts:96
/// "[FS-09-09] a URL is downloaded (server name kept) and the file uploaded; --json holds the output boxes"
#[test]
fn a_url_is_downloaded_with_the_server_name_and_uploaded_and_json_holds_the_output_boxes() {
    // The download is request 1, the upload request 2: the host numbers the link by arrival
    let host = upload_host("POST /eu/upload", 2);
    let cli = Cli::new();
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    let result = cli.run(&[
        "upload",
        &format!("{}/files/x", host.url()),
        "--uploader",
        "mock.sxcu",
        "-a",
        "select:1=eu",
        "-a",
        "inputbox:1=n",
        "--json",
    ]);
    result.exits(EXIT_OK);
    // 1. The download, 2. the upload with the downloaded bytes under the server's name
    assert_eq!(calls_of(&host), ["GET /files/x", "POST /eu/upload"]);
    assert!(body_of(&host, 1).contains("filename=\"served.txt\""));
    assert!(body_of(&host, 1).contains("downloaded bytes"));
    // JSON: one document with the URL and the output box
    result.json_matches(&json!({
        "ok": true, "url": "https://cdn.example/2",
        "outputs": [{ "title": "Uploaded", "text": "https://cdn.example/2" }]
    }));
}

/// Covers: [FS-09-09]
/// Ported: $TS apps/cli/test/upload.test.ts:111
/// "[FS-09-09] a malformed --answer or a missing input is a usage error (exit 2)"
#[test]
fn a_malformed_answer_or_a_missing_input_is_a_usage_error() {
    let host = upload_host("POST /us/upload", 1);
    let cli = Cli::new();
    cli.write("mock.sxcu", sxcu(&host.url(), &json!({})));
    // `outputbox` is not an answerable function
    cli.run(&[
        "upload",
        "x",
        "--text",
        "--uploader",
        "mock.sxcu",
        "--answer",
        "outputbox:1=x",
    ])
    .usage_error("upload");
    // Nothing to upload
    cli.run(&["upload", "--text"]).usage_error("upload");
    // Nothing was sent for either mistake
    assert_eq!(calls_of(&host), Vec::<String>::new());
}

/// Covers: [FS-09-09]
/// Ported: $TS apps/cli/test/upload.test.ts:119
/// "[FS-09-09] a failed upload prints the uploader's errors and exits 1"
#[test]
fn a_failed_upload_prints_the_uploaders_errors_and_exits_1() {
    let host = upload_host("POST /plain", 1);
    let cli = Cli::new();
    // The URL template reads a field the response does not have: no URL comes back
    cli.write(
        "mock.sxcu",
        sxcu(
            &host.url(),
            &json!({ "RequestURL": format!("{}/plain", host.url()), "Arguments": {}, "URL": "{json:missing}" }),
        ),
    );
    let result = cli.run(&["upload", "t", "--text", "--uploader", "mock.sxcu"]);
    result.exits(EXIT_FAILED).stdout_is("");
    assert_ne!(result.stderr, "", "{}", result.describe());
}
