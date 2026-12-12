//! The options of the upload family (`upload`, `shorten`, `share`, `sxcu test`) that the ported `$TS` cases never reach:
//! the grammar of `--answer`, the YouTube privacy, the lists of valid hosts, empty secrets variables, terminal-less
//! prompts, the user agent, flag combinations and the names the uploaded items carry.
//!
//! Not ported from a `$TS` test: every expectation is read from the `$TS` sources named on each case (a mutation run of
//! the Rust program found these behaviours untested).

use crate::support::{Cli, EXIT_FAILED, EXIT_OK, body_of, calls_of, json_reply, mock, png, typed_reply};
use serde_json::json;

/// A custom uploader whose request path is `<region>/<letter>`: two `{select}` prompts answered by occurrence.
fn two_selects_sxcu(base: &str, destination_type: &str) -> String {
    json!({
        "Version": "17.0.0", "Name": "Two", "DestinationType": destination_type, "RequestMethod": "POST",
        // The doubled braces are the literal braces of the two {select} functions
        "RequestURL": format!("{base}/{{select:eu|us}}/{{select:a|b}}"),
        "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"
    })
    .to_string()
}

/// Covers: [FS-09-09]
/// Spec: `$TS` packages/core/test/custom-uploader/answers.test.ts:7,15,19-22 (the grammar of an answer),
/// apps/cli/src/destinations.ts:22-24 (a malformed answer is a usage error naming it).
#[test]
fn a_signed_or_zero_occurrence_is_refused_and_each_select_takes_the_answer_of_its_own_occurrence() {
    let host = mock();
    // Only the path "select 1 = us, select 2 = b" is served
    host.reply("POST /us/b", json_reply(r#"{"link":"https://cdn.example/ok"}"#));
    let cli = Cli::new();
    cli.write("two.sxcu", two_selects_sxcu(&host.url(), "FileUploader"));
    cli.write("a.bin", "X");
    // "+1" is not made of digits and 0 is below the first occurrence: neither is an answer (exit 2, the flag named)
    for bad in ["select:+1=us", "select:0=us"] {
        cli.run(&["upload", "a.bin", "--uploader", "two.sxcu", "--answer", bad])
            .usage_error("upload")
            .stderr_has(&format!("Invalid --answer \"{bad}\""));
    }
    // A refused answer is caught before anything is sent
    assert_eq!(calls_of(&host), Vec::<String>::new());
    // Two prompts, two answers: occurrence 1 picks the region, occurrence 2 the letter
    cli.run(&[
        "upload",
        "a.bin",
        "--uploader",
        "two.sxcu",
        "-a",
        "select:1=us",
        "-a",
        "select:2=b",
    ])
    .exits(EXIT_OK)
    .stdout_is("https://cdn.example/ok\n");
    assert_eq!(calls_of(&host), ["POST /us/b"]);
}

/// Covers: [F-DST-048]
/// Spec: `$TS` apps/cli/src/destinations.ts:43 (`parseYouTubePrivacy`: Public, Unlisted or Private, any case, trimmed).
#[test]
fn a_youtube_privacy_in_any_letter_case_is_accepted_and_an_unknown_one_is_a_usage_error() {
    let cli = Cli::new();
    cli.write("a.png", png(1, 1, 255, 0, 0));
    // A valid privacy passes the check; with no YouTube account set up the upload then stops at its configuration
    // check before anything is sent: exit 1, not the usage code 2
    for privacy in ["Public", "public", "UNLISTED", "unListed", "Private", " private "] {
        cli.run(&[
            "upload",
            "a.png",
            "--destination",
            "YouTube",
            "--privacy",
            privacy,
        ])
        .exits(EXIT_FAILED)
        .stderr_has("YouTube configuration is invalid or missing")
        .stderr_lacks("Invalid --privacy");
    }
    // Any other word is a mistake of the command line, named in the message
    cli.run(&[
        "upload",
        "a.png",
        "--destination",
        "YouTube",
        "--privacy",
        "secret",
    ])
    .usage_error("upload")
    .stderr_has("Invalid --privacy \"secret\": use Public, Unlisted or Private.");
}

/// Covers: [F-SET-03][F-UP-17][F-UP-18]
/// Spec: `$TS` apps/cli/src/destinations.ts:84 (`destinationOfKind`), :96-98 (`uploadDestinationOf`): the valid names,
/// in the registry's order (`packages/core/src/features/uploaders/registry.ts`).
#[test]
fn an_unknown_host_service_or_shortener_lists_every_valid_name_of_its_kind() {
    let cli = Cli::new();
    cli.write("a.png", png(1, 1, 255, 0, 0));
    // An image goes to the image hosts (not the "FileUploader" redirect) and then to every file host
    let image = "Unknown image destination \"Nowhere\". Use one of: Imgur, ImageShack, Flickr, Photobucket, Chevereto, \
        Vgyme, CustomImageUploader, Dropbox, FTP, OneDrive, GoogleDrive, Puush, Box, Mega, AmazonS3, \
        GoogleCloudStorage, AzureStorage, BackblazeB2, OwnCloud, Immich, MediaFire, Pushbullet, SendSpace, \
        Localhostr, Lambda, ImgFish, Pomf, Uguu, Seafile, Streamable, Sul, Lithiio, Transfersh, Plik, YouTube, \
        SharedFolder, Email, CustomFileUploader.";
    let shortener = "Unknown shortener destination \"Nowhere\". Use one of: BITLY, ISGD, VGD, TINYURL, TURL, YOURLS, QRnet, \
        VURL, TwoGP, Polr, FirebaseDynamicLinks, Kutt, ZeroWidthShortener, CustomURLShortener.";
    let sharing = "Unknown sharing destination \"Nowhere\". Use one of: Email, Facebook, Reddit, Pinterest, Tumblr, \
        LinkedIn, StumbleUpon, Delicious, VK, Pushbullet, GoogleImageSearch, BingVisualSearch, \
        CustomURLSharingService.";
    let cases: [(&[&str], &str, &str); 3] = [
        (&["upload", "a.png", "--destination", "Nowhere"], "upload", image),
        (
            &["shorten", "https://example.com/", "--service", "Nowhere"],
            "shorten",
            shortener,
        ),
        (
            &["share", "https://example.com/", "--service", "Nowhere"],
            "share",
            sharing,
        ),
    ];
    // Each message is the first text of the error, followed by the blank line and the command's usage
    for (args, command, message) in cases {
        let run = cli.run(args);
        run.usage_error(command);
        assert!(
            run.stderr
                .starts_with(&format!("{message}\n\nUsage: sharex {command}")),
            "{}",
            run.describe()
        );
    }
}

/// Covers: [F-SET-03]
/// Spec: `$TS` apps/cli/src/destinations.ts:92-94 (a file host is a destination of every data type).
#[test]
fn a_file_host_is_accepted_for_an_image_and_for_a_text_and_fails_only_on_its_configuration() {
    let cli = Cli::new();
    cli.write("a.png", png(1, 1, 255, 0, 0));
    // An image and a text sent to Dropbox, which has no token: the host is known (exit 1, not the usage code 2)
    for args in [
        ["upload", "a.png", "--destination", "Dropbox"].as_slice(),
        ["upload", "some text", "--text", "--destination", "Dropbox"].as_slice(),
    ] {
        cli.run(args)
            .exits(EXIT_FAILED)
            .stderr_has("Dropbox configuration is invalid or missing")
            .stderr_lacks("Unknown");
    }
}

/// Covers: [F-SET-03]
/// Spec: `$TS` apps/cli/src/secrets.ts:31-36 (a named file must exist, an empty name is no file), :40-42 (an empty
/// `SHAREX_SECRETS` is no secrets).
#[test]
fn an_empty_secrets_variable_means_no_secrets_and_a_named_file_that_is_missing_fails() {
    // An empty variable names nothing: the upload goes on to the host, which has no token (a configuration failure)
    for variable in ["SHAREX_SECRETS_FILE", "SHAREX_SECRETS"] {
        let cli = Cli::with_env(&[(variable, "")]);
        cli.write("a.png", png(1, 1, 255, 0, 0));
        cli.run(&["upload", "a.png", "--destination", "Dropbox"])
            .exits(EXIT_FAILED)
            .stderr_has("Dropbox configuration is invalid or missing")
            .stderr_lacks("SHAREX_SECRETS");
    }
    // A name is a file that must be there: the message names the variable and stops before the host is looked at
    let named = Cli::with_env(&[("SHAREX_SECRETS_FILE", "absent.json")]);
    named.write("a.png", png(1, 1, 255, 0, 0));
    named
        .run(&["upload", "a.png", "--destination", "Dropbox"])
        .exits(EXIT_FAILED)
        .stderr_is_exactly("SHAREX_SECRETS_FILE names a file that does not exist.\n");
}

/// Covers: [FS-09-09]
/// Spec: `$TS` apps/cli/src/main.ts:31-32 (only a terminal can answer a question; a pipe or a job fails fast).
#[test]
fn without_a_terminal_a_missing_answer_prints_only_the_failure_line_and_never_reads_the_pipe() {
    let host = mock();
    let cli = Cli::new();
    cli.write("two.sxcu", two_selects_sxcu(&host.url(), "FileUploader"));
    cli.write("a.bin", "X");
    // Standard input is empty, then a pipe that holds what would be valid answers: neither is a terminal
    for input in [None, Some(b"us\nb\n".as_slice())] {
        // No input is a closed standard input; the other run pipes the bytes in
        let run = match input {
            None => cli.run(&["upload", "a.bin", "--uploader", "two.sxcu"]),
            Some(bytes) => cli.run_stdin(&["upload", "a.bin", "--uploader", "two.sxcu"], bytes),
        };
        run.exits(EXIT_FAILED).stdout_is("");
        // One line on standard error, the failure: no question text (the numbered choices) before it
        assert_eq!(run.stderr.lines().count(), 1, "{}", run.describe());
        assert!(
            run.stderr
                .trim_end()
                .ends_with("custom uploader needs an answer for {select} #1 (use --answer)"),
            "{}",
            run.describe()
        );
        run.stderr_lacks("1) eu");
    }
    // The pipe was never taken for answers: nothing was sent
    assert_eq!(calls_of(&host), Vec::<String>::new());
}

/// Covers: [FS-09-09]
/// Spec: `$TS` apps/cli/src/services.ts:122 (`createNodeHttpClient({ userAgent: "ShareX" })`: downloads and uploads).
#[test]
fn the_download_and_the_upload_of_a_url_both_carry_the_user_agent_sharex() {
    let host = mock();
    host.reply("GET /files/*", typed_reply("text/plain", "downloaded bytes"));
    host.reply("POST /us/b", json_reply(r#"{"link":"https://cdn.example/ok"}"#));
    let cli = Cli::new();
    cli.write("two.sxcu", two_selects_sxcu(&host.url(), "FileUploader"));
    cli.run(&[
        "upload",
        &format!("{}/files/x", host.url()),
        "--uploader",
        "two.sxcu",
        "-a",
        "select:1=us",
        "-a",
        "select:2=b",
    ])
    .exits(EXIT_OK);
    // The download (1) and the upload (2) each sent the header, exactly
    let requests = host.received();
    assert_eq!(requests.len(), 2, "{requests:?}");
    // Every request must carry it
    for request in &requests {
        assert_eq!(
            request.headers.get("user-agent").map(String::as_str),
            Some("ShareX"),
            "{} {}: {:?}",
            request.method,
            request.url,
            request.headers
        );
    }
}

/// Covers: [F-UP-17][F-UP-18]
/// Spec: `$TS` apps/cli/src/commands/shorten.ts:27 and share.ts:33 (`--uploader` replaces the settings' choices).
#[test]
fn uploader_cannot_be_combined_with_service_or_workflow_for_shorten_and_share() {
    let cli = Cli::new();
    // The check comes before the file is read: a .sxcu that does not exist is still a usage error, not a missing input
    for command in ["shorten", "share"] {
        for flag in ["--service", "--workflow"] {
            cli.run(&[
                command,
                "https://example.com/",
                "--uploader",
                "absent.sxcu",
                flag,
                "x",
            ])
            .usage_error(command)
            .stderr_has("--uploader cannot be combined with --service or --workflow.");
        }
    }
}

/// Covers: [F-CU-18]
/// Spec: `$TS` apps/cli/src/commands/sxcu.ts:67 (the item is named after the file's base name, `stdin` for `-`).
#[test]
fn a_tested_item_is_named_after_the_files_base_name_and_stdin_for_a_pipe() {
    let host = mock();
    host.reply("POST /up", json_reply(r#"{"link":"https://cdn.example/1"}"#));
    let cli = Cli::new();
    cli.write(
        "mock.sxcu",
        json!({
            "Version": "17.0.0", "Name": "Mock", "DestinationType": "ImageUploader, FileUploader",
            "RequestMethod": "POST", "RequestURL": format!("{}/up", host.url()), "Body": "MultipartFormData",
            "FileFormName": "file", "URL": "{json:link}"
        })
        .to_string(),
    );
    cli.write("pics/mine.bin", "BYTES-OF-FILE");
    // A file in a folder: the form part is named by the last path segment only
    cli.run(&["sxcu", "test", "mock.sxcu", "pics/mine.bin", "--type", "file"])
        .exits(EXIT_OK);
    let named = body_of(&host, 0);
    assert!(named.contains("filename=\"mine.bin\""), "{named}");
    assert!(named.contains("BYTES-OF-FILE"), "{named}");
    // The piped bytes: there is no file name, the part is named stdin (also for an image test)
    cli.run_stdin(
        &["sxcu", "test", "mock.sxcu", "-", "--type", "image"],
        b"PIPED-BYTES",
    )
    .exits(EXIT_OK);
    let piped = body_of(&host, 1);
    assert!(piped.contains("filename=\"stdin\""), "{piped}");
    assert!(piped.contains("PIPED-BYTES"), "{piped}");
}

/// Covers: [FS-09-09]
/// Spec: `$TS` apps/cli/src/commands/upload.ts:83-84 (`-`, with or without `--text`, uploads the piped text as `text.txt`).
#[test]
fn a_dash_uploads_what_standard_input_holds_as_text_with_or_without_the_text_flag() {
    let host = mock();
    host.reply("POST /us/b", json_reply(r#"{"link":"https://cdn.example/ok"}"#));
    let cli = Cli::new();
    cli.write(
        "two.sxcu",
        two_selects_sxcu(&host.url(), "ImageUploader, TextUploader, FileUploader"),
    );
    // `--text -` and `-` alone: both read the piped text instead of sending a text that is a dash
    for flags in [["--text"].as_slice(), [].as_slice()] {
        let mut args = vec!["upload", "-"];
        args.extend_from_slice(flags);
        args.extend(["--uploader", "two.sxcu", "-a", "select:1=us", "-a", "select:2=b"]);
        cli.run_stdin(&args, b"text from the pipe").exits(EXIT_OK);
    }
    // Both requests carry the piped text under the text file name
    for index in 0..2 {
        let body = body_of(&host, index);
        assert!(body.contains("text from the pipe"), "request {index}: {body}");
        assert!(body.contains("filename=\"text.txt\""), "request {index}: {body}");
    }
    assert_eq!(calls_of(&host), ["POST /us/b", "POST /us/b"]);
}
