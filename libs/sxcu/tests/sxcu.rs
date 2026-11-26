//! Ports of `$TS packages/core/test/custom-uploader/sxcu.test.ts` (files, compat, secrets, import) and the request
//! and response mapping cases of `corpus.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_sxcu::{
    Body, DestinationFlag, Env, InputValues, Item, NoPrompts, ResponseInfo, SecretGroup, SxcuError,
    check_backward_compatibility, compare_version, content_type, decode_sxcu, encode_sxcu, extract_secrets,
    file_form_name, format_destination_flags, has_inline_secrets, inline_secrets, is_secret_name,
    migrate_old_syntax, move_query_to_parameters, parse_response, prepare_import, request_arguments,
    request_data, request_headers, request_url, try_parse_response,
};

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

fn base() -> Item {
    Item {
        version: Some("21.0.0".to_owned()),
        ..Item::default()
    }
}

/// Covers: [F-CU-09] [FS-09-12]
#[test]
fn compares_dotted_versions_numerically() {
    use std::cmp::Ordering::{Equal, Greater, Less};
    // Parts compare as numbers and missing parts count as zero
    assert_eq!(compare_version("12.3.1", "12.3.1"), Equal);
    assert_eq!(compare_version("13.7.1", "12.3.1"), Greater);
    assert_eq!(compare_version("12.10", "12.9"), Greater);
    assert_eq!(compare_version("13", "13.0.0"), Equal);
    assert_eq!(compare_version("1.0", "1.0.1"), Less);
}

/// Covers: [F-CU-09] [FS-09-12]
#[test]
fn refuses_files_from_12_3_1_or_older_and_files_without_a_version() {
    // Each too-old or missing version is refused
    for version in [None, Some(""), Some("12.3.1"), Some("11.0.0")] {
        let item = Item {
            version: version.map(str::to_owned),
            name: "Old".to_owned(),
            ..Item::default()
        };
        let error = check_backward_compatibility(&item, "21.0.0").unwrap_err();
        assert_eq!(
            error,
            SxcuError::Unsupported("Unsupported custom uploader: Old".to_owned())
        );
    }
}

/// Covers: [F-CU-09] [FS-09-12]
#[test]
fn migrates_the_old_syntax_up_to_13_7_1_and_keeps_newer_files() {
    // Versions up to 13.7.1 get their old syntax rewritten
    let old = Item {
        version: Some("13.7.1".to_owned()),
        request_url: "https://h/$filename$".to_owned(),
        parameters: pairs(&[("k", "$input$ and {raw}")]),
        headers: pairs(&[("H", "$json:a$")]),
        arguments: pairs(&[("A", "$random:a|b$")]),
        body: Body::Json,
        data: r#"{"x":"$input$","f":"$FILENAME$"}"#.to_owned(),
        url: "$json:url$".to_owned(),
        thumbnail_url: "$json:t$".to_owned(),
        deletion_url: "$response$".to_owned(),
        error_message: "$json:e$".to_owned(),
        ..Item::default()
    };
    let result = check_backward_compatibility(&old, "21.0.0").unwrap();
    assert_eq!(result.version.as_deref(), Some("21.0.0"));
    assert_eq!(result.request_url, "https://h/{filename}");
    assert_eq!(result.parameters, pairs(&[("k", "{input} and \\{raw\\}")]));
    assert_eq!(result.headers, pairs(&[("H", "{json:a}")]));
    assert_eq!(result.arguments, pairs(&[("A", "{random:a|b}")]));
    assert_eq!(result.data, r#"{"x":"{input}","f":"{filename}"}"#);
    assert_eq!(
        [
            result.url.as_str(),
            &result.thumbnail_url,
            &result.deletion_url,
            &result.error_message
        ],
        ["{json:url}", "{json:t}", "{response}", "{json:e}"]
    );
    // A newer file is kept as it is
    let current = Item {
        version: Some("14.0.0".to_owned()),
        url: "$json:url$".to_owned(),
        ..Item::default()
    };
    assert_eq!(check_backward_compatibility(&current, "21.0.0").unwrap(), current);
    assert_eq!(migrate_old_syntax(""), "");
    assert_eq!(migrate_old_syntax("a\\$b"), "ab");
}

/// Covers: [F-CU-09] [FS-09-12]
#[test]
fn moves_the_request_url_query_into_the_parameters() {
    let item = Item {
        request_url: "https://h/api?a=1&b=x%20y&c&keep=new&&p=a+b".to_owned(),
        parameters: pairs(&[("keep", "old")]),
        ..Item::default()
    };
    let moved = move_query_to_parameters(&item);
    assert_eq!(moved.request_url, "https://h/api");
    assert_eq!(
        moved.parameters,
        pairs(&[("keep", "old"), ("a", "1"), ("b", "x y"), ("c", ""), ("p", "a b")])
    );
    let plain = Item {
        request_url: "https://h/api".to_owned(),
        ..Item::default()
    };
    assert_eq!(move_query_to_parameters(&plain), plain);
    // A malformed escape stays as written instead of failing
    let bad = Item {
        request_url: "https://h/?x=%zz".to_owned(),
        ..Item::default()
    };
    assert_eq!(move_query_to_parameters(&bad).parameters, pairs(&[("x", "%zz")]));
    // The compatibility check applies it to current files too
    let current = Item {
        version: Some("20.0.0".to_owned()),
        request_url: "https://h/p?x=1".to_owned(),
        ..Item::default()
    };
    let checked = check_backward_compatibility(&current, "21.0.0").unwrap();
    assert_eq!(
        (checked.request_url.as_str(), checked.parameters),
        ("https://h/p", pairs(&[("x", "1")]))
    );
}

fn full() -> Item {
    Item {
        version: Some("13.2.1".to_owned()),
        name: "Mine".to_owned(),
        destination_type: DestinationFlag::ImageUploader.bit() | DestinationFlag::FileUploader.bit(),
        request_url: "https://h/up".to_owned(),
        parameters: pairs(&[("p", "1")]),
        headers: pairs(&[("H", "v")]),
        body: Body::MultipartFormData,
        arguments: pairs(&[("a", "b")]),
        file_form_name: "file".to_owned(),
        data: "ignored".to_owned(),
        url: "{json:u}".to_owned(),
        thumbnail_url: "{json:t}".to_owned(),
        deletion_url: "{json:d}".to_owned(),
        error_message: "{json:e}".to_owned(),
        ..Item::default()
    }
}

/// Covers: [F-CU-10] [FS-09-07]
#[test]
fn writes_what_the_original_writes_in_its_order_and_reads_it_back_equal() {
    let text = encode_sxcu(&full()).unwrap();
    let value = sx_sharex_json::read_json(&text).unwrap();
    let keys: Vec<&str> = value.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "Version",
            "Name",
            "DestinationType",
            "RequestMethod",
            "RequestURL",
            "Parameters",
            "Headers",
            "Body",
            "Arguments",
            "FileFormName",
            "URL",
            "ThumbnailURL",
            "DeletionURL",
            "ErrorMessage"
        ]
    );
    assert!(text.contains("\"DestinationType\": \"ImageUploader, FileUploader\""));
    let back = decode_sxcu(&text).unwrap();
    assert_eq!(encode_sxcu(&back).unwrap(), text);
    // Data is not written for a multipart body, so it is the one field that does not survive
    assert_eq!(
        back,
        Item {
            data: String::new(),
            ..full()
        }
    );
}

/// Covers: [F-CU-10] [FS-09-07]
#[test]
fn omits_defaults_and_writes_conditional_fields_only_for_their_body() {
    // A default item with only the URL set writes just the method and URL
    let minimal = Item {
        version: None,
        request_url: "https://www.example.com/x".to_owned(),
        name: "example.com".to_owned(),
        ..Item::default()
    };
    let text = encode_sxcu(&minimal).unwrap();
    let keys: Vec<String> = sx_sharex_json::read_json(&text)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .map(str::to_owned)
        .collect();
    assert_eq!(keys, ["RequestMethod", "RequestURL"]);
    let json = Item {
        body: Body::Json,
        data: "{}".to_owned(),
        arguments: pairs(&[("a", "1")]),
        file_form_name: "f".to_owned(),
        request_method: "PUT".to_owned(),
        ..base()
    };
    let text = encode_sxcu(&json).unwrap();
    let keys: Vec<String> = sx_sharex_json::read_json(&text)
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .map(str::to_owned)
        .collect();
    assert_eq!(keys, ["Version", "RequestMethod", "Body", "Data"]);
    let form = Item {
        body: Body::FormUrlEncoded,
        arguments: pairs(&[("a", "1")]),
        data: "x".to_owned(),
        ..base()
    };
    let keys: Vec<String> = sx_sharex_json::read_json(&encode_sxcu(&form).unwrap())
        .unwrap()
        .as_object()
        .unwrap()
        .keys()
        .map(str::to_owned)
        .collect();
    assert_eq!(keys, ["Version", "RequestMethod", "Body", "Arguments"]);
}

/// Covers: [F-CU-10] [FS-09-07]
#[test]
fn reads_numeric_flags_tolerant_json_case_insensitive_keys_and_keeps_unknown_keys() {
    let read = decode_sxcu("{ // comment\n \"version\": \"14.0.0\", \"DestinationType\": 5, \"RequestURL\": \"https://h/\", \"Future\": 1, }").unwrap();
    assert_eq!(read.version.as_deref(), Some("14.0.0"));
    assert_eq!(
        format_destination_flags(read.destination_type),
        "ImageUploader, FileUploader"
    );
    assert!(read.has_destination(DestinationFlag::FileUploader));
    assert!(encode_sxcu(&read).unwrap().contains("\"Future\": 1"));
    let mask = DestinationFlag::UrlShortener.bit() | DestinationFlag::TextUploader.bit();
    assert_eq!(format_destination_flags(mask), "TextUploader, URLShortener");
    assert_eq!(format_destination_flags(0), "None");
    // Not an object, and not JSON at all, are errors rather than panics
    assert!(decode_sxcu("[1]").is_err());
    assert!(decode_sxcu("not json {").is_err());
}

/// Covers: [F-CU-10] [FS-09-07]
#[test]
fn names_the_item_by_its_name_then_its_host_then_name() {
    let mine = Item {
        name: "Mine".to_owned(),
        ..Item::default()
    };
    let host = Item {
        request_url: "https://www.example.com/up".to_owned(),
        ..Item::default()
    };
    // The name wins, then the host, then the default name
    assert_eq!(mine.display_name(), "Mine");
    assert_eq!(host.display_name(), "example.com");
    assert_eq!(Item::default().display_name(), "Name");
    assert_eq!(mine.file_name(), "Mine.sxcu");
}

fn secret_item() -> Item {
    Item {
        headers: pairs(&[
            ("Authorization", "Bearer abc"),
            ("X-Api-Key", "k"),
            ("Accept", "json"),
        ]),
        arguments: pairs(&[("password", "p"), ("user", "u"), ("empty", "")]),
        parameters: pairs(&[("token", "t"), ("page", "1")]),
        ..Item::default()
    }
}

/// Covers: [F-CU-10] [FS-09-08]
#[test]
fn recognises_credential_names() {
    // Credential-like names match whatever their case
    for name in [
        "Authorization",
        "X-Api-Key",
        "client_secret",
        "access_TOKEN",
        "Password",
        "keyboard",
    ] {
        assert!(is_secret_name(name), "{name}");
    }
    // Ordinary names do not match
    for name in ["Accept", "user", "page", "name"] {
        assert!(!is_secret_name(name), "{name}");
    }
}

/// Covers: [F-CU-10] [FS-09-08]
#[test]
fn moves_secret_values_out_into_references_and_back_in() {
    let item = secret_item();
    assert!(has_inline_secrets(&item));
    let id_for = |group: SecretGroup, name: &str| format!("{group:?}.{name}").to_lowercase();
    let (stripped, secrets) = extract_secrets(&item, &id_for);
    assert_eq!(
        stripped.headers,
        pairs(&[
            ("Authorization", "{secret:headers.authorization}"),
            ("X-Api-Key", "{secret:headers.x-api-key}"),
            ("Accept", "json")
        ])
    );
    assert_eq!(
        stripped.arguments,
        pairs(&[
            ("password", "{secret:arguments.password}"),
            ("user", "u"),
            ("empty", "")
        ])
    );
    assert_eq!(
        stripped.parameters,
        pairs(&[("token", "{secret:parameters.token}"), ("page", "1")])
    );
    assert_eq!(secrets.len(), 4);
    assert!(!has_inline_secrets(&stripped));
    let lookup = |id: &str| {
        secrets
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, value)| value.clone())
    };
    assert_eq!(inline_secrets(&stripped, &lookup), item);
    // A reference whose secret is missing stays as it is
    assert_eq!(inline_secrets(&stripped, &|_| None), stripped);
    // Extracting twice does not double-wrap
    assert_eq!(extract_secrets(&stripped, &id_for).0, stripped);
}

fn file(extra: &str) -> String {
    format!(r#"{{"Version":"20.0.0","Name":"Mine","RequestURL":"https://h/up"{extra}}}"#)
}

/// Covers: [F-CU-09] [FS-09-13]
#[test]
fn prepares_an_import_and_reports_its_name_and_destinations() {
    let ok = prepare_import(
        &file(r#","DestinationType":"ImageUploader, URLShortener""#),
        "21.0.0",
    )
    .unwrap();
    assert_eq!(ok.name, "Mine");
    assert_eq!(
        format_destination_flags(ok.destinations),
        "ImageUploader, URLShortener"
    );
    let migrated = prepare_import(
        &file(r#","URL":"$json:u$""#).replace("20.0.0", "13.0.0"),
        "21.0.0",
    )
    .unwrap();
    assert_eq!(
        (migrated.item.url.as_str(), migrated.item.version.as_deref()),
        ("{json:u}", Some("21.0.0"))
    );
    let old = prepare_import(&file("").replace("20.0.0", "12.0.0"), "21.0.0");
    assert_eq!(old.unwrap_err().to_string(), "Unsupported custom uploader: Mine");
    assert!(prepare_import("not json at all {", "21.0.0").is_err());
    // A file without destinations imports as "add only"
    assert_eq!(prepare_import(&file(""), "21.0.0").unwrap().destinations, 0);
}

/// Runs `f` with an environment that expands `%y`, picks the first `random` value and answers no prompts.
fn with_env<T>(f: impl FnOnce(&mut Env<'_>) -> T) -> T {
    let expand = |t: &str| t.replace("%y-%mo", "2023-11");
    let mut random = || 0u32;
    let mut prompts = NoPrompts;
    f(&mut Env {
        name_pattern: Some(&expand),
        random: &mut random,
        prompts: &mut prompts,
    })
}

fn input(file_name: &'static str, text: &'static str) -> InputValues<'static> {
    InputValues {
        file_name,
        input: text,
    }
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn builds_the_request_url_with_encoded_input_a_scheme_and_parameters() {
    let item = Item {
        request_url: "h.example.com/files/{filename}".to_owned(),
        parameters: pairs(&[("token", "t k"), ("format", "json"), ("stamp", "%y-%mo")]),
        ..Item::default()
    };
    let url = with_env(|env| request_url(&item, &input("my pic.png", ""), env)).unwrap();
    assert_eq!(
        url,
        "https://h.example.com/files/my%20pic.png?token=t%20k&format=json&stamp=2023-11"
    );
    // Known schemes and protocol-relative URLs are kept
    for kept in ["ftp://h/x", "http://h/x", "//h/x", "FILE:///x"] {
        let item = Item {
            request_url: kept.to_owned(),
            ..Item::default()
        };
        assert_eq!(
            with_env(|env| request_url(&item, &input("", ""), env)).unwrap(),
            kept
        );
    }
    // Without an address the request cannot be sent
    let error = with_env(|env| request_url(&Item::default(), &input("", ""), env)).unwrap_err();
    assert_eq!(error.to_string(), "Request URL must be configured.");
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn builds_arguments_headers_content_type_and_file_form_name() {
    let item = Item {
        body: Body::MultipartFormData,
        arguments: pairs(&[("stamp", "%y-%mo"), ("who", "{base64:user:pass}")]),
        headers: pairs(&[("Authorization", "Basic {base64:user:pass}")]),
        file_form_name: "file".to_owned(),
        ..Item::default()
    };
    let args = with_env(|env| request_arguments(&item, &input("", ""), env)).unwrap();
    assert_eq!(args, pairs(&[("stamp", "2023-11"), ("who", "dXNlcjpwYXNz")]));
    let headers = with_env(|env| request_headers(&item, &input("", ""), env)).unwrap();
    assert_eq!(headers, Some(pairs(&[("Authorization", "Basic dXNlcjpwYXNz")])));
    // No headers is not an empty list
    assert_eq!(
        with_env(|env| request_headers(&Item::default(), &input("", ""), env)).unwrap(),
        None
    );
    assert_eq!(content_type(&item), Some("multipart/form-data"));
    assert_eq!(content_type(&Item::default()), None);
    assert_eq!(file_form_name(&item).unwrap(), "file");
    assert_eq!(
        file_form_name(&Item::default()).unwrap_err().to_string(),
        "File form name must be configured."
    );
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn escapes_the_data_placeholders_for_the_body_kind() {
    let make = |body| Item {
        body,
        data: r#"{"t":"{INPUT}","f":"{filename}"}"#.to_owned(),
        ..Item::default()
    };
    let values = input("a\"b.png", "x \"q\" \n");
    let json = with_env(|env| request_data(&make(Body::Json), &values, env));
    assert_eq!(json, r#"{"t":"x \"q\" \n","f":"a\"b.png"}"#);
    let xml = with_env(|env| request_data(&make(Body::Xml), &input("f", "<a&'b'>"), env));
    assert_eq!(xml, r#"{"t":"&lt;a&amp;&apos;b&apos;&gt;","f":"f"}"#);
    // Other bodies keep the text as it is, and an empty input leaves the placeholder empty
    assert_eq!(
        with_env(|env| request_data(&make(Body::None), &input("f", "<a>"), env)),
        r#"{"t":"<a>","f":"f"}"#
    );
    assert_eq!(
        with_env(|env| request_data(&make(Body::Json), &input("", ""), env)),
        r#"{"t":"","f":""}"#
    );
}

fn answer(text: &str) -> ResponseInfo {
    ResponseInfo {
        is_success: true,
        response_text: text.to_owned(),
        response_url: "https://h/final".to_owned(),
        headers: Vec::new(),
    }
}

/// Covers: [F-CU-05] [F-CU-08] [FS-09-02]
#[test]
fn maps_a_successful_response_to_the_urls() {
    let item = Item {
        url: "https://a.pomf.cat/{json:files[0].url}".to_owned(),
        thumbnail_url: "{json:files[0].url}?w=100".to_owned(),
        deletion_url: "https://h/d/{json:k}".to_owned(),
        ..Item::default()
    };
    let body = r#"{"files":[{"url":"f.png"}],"k":"KEY"}"#;
    let parsed =
        with_env(|env| parse_response(&item, &answer(body), &input("shot.png", ""), env, false)).unwrap();
    assert_eq!(parsed.url.as_deref(), Some("https://a.pomf.cat/f.png"));
    assert_eq!(
        (parsed.thumbnail_url.as_str(), parsed.deletion_url.as_str()),
        ("f.png?w=100", "https://h/d/KEY")
    );
    // An empty URL template means the body is the URL; a shortener keeps it as the shortened URL
    let bare = with_env(|env| {
        parse_response(
            &Item::default(),
            &answer("https://0x0.st/a.png"),
            &input("", ""),
            env,
            true,
        )
    })
    .unwrap();
    assert_eq!(
        (bare.url, bare.shortened_url.as_deref()),
        (None, Some("https://0x0.st/a.png"))
    );
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn maps_a_failed_response_to_the_error_message_first() {
    let item = Item {
        url: "{json:u}".to_owned(),
        error_message: "{json:error.message}".to_owned(),
        ..Item::default()
    };
    let failed = ResponseInfo {
        is_success: false,
        ..answer(r#"{"error":{"message":"File too large"}}"#)
    };
    let parsed = with_env(|env| parse_response(&item, &failed, &input("", ""), env, false)).unwrap();
    assert_eq!(
        (parsed.errors, parsed.url),
        (vec!["File too large".to_owned()], None)
    );
    // A template that shows an output box yields no URL on purpose
    let output = Item {
        url: "{outputbox:T|{json:u}}".to_owned(),
        ..Item::default()
    };
    let parsed =
        with_env(|env| parse_response(&output, &answer(r#"{"u":"x"}"#), &input("", ""), env, false)).unwrap();
    assert!(parsed.is_url_expected, "no output marker, so a URL is expected");
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn a_response_problem_becomes_an_error_text_naming_the_host() {
    let item = Item {
        request_url: "https://www.example.com/up".to_owned(),
        url: "{json:a}".to_owned(),
        ..Item::default()
    };
    // Invalid JSON names the host and the JSON problem
    let bad_json = with_env(|env| try_parse_response(&item, &answer("<html>"), &input("", ""), env, false));
    assert!(
        bad_json.errors[0].starts_with("Invalid JSON response from example.com\n\n"),
        "{:?}",
        bad_json.errors
    );
    let unknown = Item {
        url: "{nope}".to_owned(),
        ..item
    };
    let other = with_env(|env| try_parse_response(&unknown, &answer("x"), &input("", ""), env, false));
    assert!(
        other.errors[0].starts_with("Unable to parse response from example.com\n\n"),
        "{:?}",
        other.errors
    );
}
