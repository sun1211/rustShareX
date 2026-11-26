//! Ports of `$TS packages/core/test/custom-uploader/syntax.test.ts` and `regex-budget.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_sxcu::{NoPrompts, ParserOptions, Prompts, ResponseInfo, SxcuError, parse_syntax, parse_template};

/// Prompts that answer like the `$TS` helper: `title:text` unless an answer is scripted.
#[derive(Default)]
struct Script {
    select: Option<String>,
    input_box: Option<String>,
    shown: Vec<String>,
}

impl Prompts for Script {
    fn select(&mut self, _values: &[String]) -> Option<String> {
        self.select.clone()
    }
    fn input_box(&mut self, title: &str, text: &str) -> Option<String> {
        Some(
            self.input_box
                .clone()
                .unwrap_or_else(|| format!("{title}:{text}")),
        )
    }
    fn output_box(&mut self, title: &str, text: &str) {
        self.shown.push(format!("{title}|{text}"));
    }
}

#[derive(Default)]
struct Cfg {
    file_name: String,
    input: String,
    response: Option<ResponseInfo>,
    url_encode: bool,
    name_pattern: bool,
}

fn response(text: &str) -> ResponseInfo {
    ResponseInfo {
        is_success: true,
        response_text: text.to_owned(),
        response_url: "https://x/final".to_owned(),
        headers: vec![
            ("Location".to_owned(), "https://x/loc".to_owned()),
            ("X-Id".to_owned(), "42".to_owned()),
        ],
    }
}

fn run(text: &str, cfg: &Cfg, prompts: &mut dyn Prompts) -> Result<String, SxcuError> {
    let mut counter = 0u32;
    let mut random = || {
        counter += 1;
        counter
    };
    // The test expander knows only `%y`
    let expand = |t: &str| t.replace("%y", "2026");
    // The expander is handed over only when the case asks for it
    let name_pattern: Option<&dyn Fn(&str) -> String> = if cfg.name_pattern { Some(&expand) } else { None };
    let mut options = ParserOptions {
        file_name: &cfg.file_name,
        input: &cfg.input,
        response: cfg.response.as_ref(),
        url_encode: cfg.url_encode,
        name_pattern,
        random: &mut random,
        prompts,
    };
    parse_template(text, &mut options)
}

fn parse(text: &str) -> Result<String, SxcuError> {
    run(text, &Cfg::default(), &mut NoPrompts)
}

fn parse_with(text: &str, response_text: &str) -> Result<String, SxcuError> {
    run(
        text,
        &Cfg {
            response: Some(response(response_text)),
            ..Cfg::default()
        },
        &mut NoPrompts,
    )
}

fn message(result: Result<String, SxcuError>) -> String {
    result.unwrap_err().to_string()
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn replaces_functions_nests_them_and_honours_escapes() {
    // Echoes the call so the structure is visible
    let mut call = |name: &str, params: Option<&[String]>| -> Result<Option<String>, SxcuError> {
        let tail = params.map_or(String::new(), |p| format!(":{}", p.join("|")));
        Ok(Some(format!("<{name}{tail}>")))
    };
    assert_eq!(parse_syntax("a{b}c", &mut call).unwrap(), "a<b>c");
    assert_eq!(parse_syntax("{f:x|y}", &mut call).unwrap(), "<f:x|y>");
    assert_eq!(parse_syntax("{f:{g}|{h:1}}", &mut call).unwrap(), "<f:<g>|<h:1>>");
    assert_eq!(
        parse_syntax("\\{not\\} \\| \\\\", &mut call).unwrap(),
        "{not} | \\"
    );
    assert_eq!(parse_syntax("{f:a\\|b}", &mut call).unwrap(), "<f:a|b>");
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn an_unescaped_brace_or_pipe_outside_a_function_ends_the_text() {
    let mut call =
        |_: &str, _: Option<&[String]>| -> Result<Option<String>, SxcuError> { Ok(Some("X".to_owned())) };
    // Text stops at the first bare `}` or `|`, and empty text stays empty
    assert_eq!(parse_syntax("ab}cd", &mut call).unwrap(), "ab");
    assert_eq!(parse_syntax("ab|cd", &mut call).unwrap(), "ab");
    assert_eq!(parse_syntax("", &mut call).unwrap(), "");
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn hostile_nesting_and_unclosed_functions_do_not_overflow_or_panic() {
    let deep = "{a:".repeat(5000);
    assert!(parse(&deep).is_err());
    // Unclosed and lone delimiters end cleanly
    for text in ["{", "{a", "{a:", "\\", "{a:b|", "}", "|"] {
        let _ = parse(text);
    }
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn unknown_functions_empty_names_and_missing_parameters_are_errors() {
    assert_eq!(message(parse("{nope}")), "Invalid function name: nope");
    assert_eq!(message(parse("{}")), "Function name cannot be empty.");
    assert!(message(parse("{base64}")).contains("base64 function needs at least 1 parameter(s)"));
    assert!(message(parse("{random:a}")).contains("at least 2"));
    // Names and aliases are case-insensitive
    assert_eq!(
        run("{PROMPT:T|D}", &Cfg::default(), &mut Script::default()).unwrap(),
        "T:D"
    );
    assert_eq!(
        run(
            "{FileName}",
            &Cfg {
                file_name: "a b.png".to_owned(),
                ..Cfg::default()
            },
            &mut NoPrompts
        )
        .unwrap(),
        "a b.png"
    );
}

/// Covers: [F-CU-04] [FS-09-01]
#[test]
fn url_mode_encodes_only_the_file_name_and_the_input() {
    let cfg = Cfg {
        file_name: "my file.png".to_owned(),
        input: "a&b é".to_owned(),
        url_encode: true,
        ..Cfg::default()
    };
    assert_eq!(
        run("https://h/{filename}?q={input}&x=a b", &cfg, &mut NoPrompts).unwrap(),
        "https://h/my%20file.png?q=a%26b%20%C3%A9&x=a b"
    );
    let plain = Cfg {
        file_name: "my file.png".to_owned(),
        input: "a&b".to_owned(),
        ..Cfg::default()
    };
    assert_eq!(
        run("{filename}|{input}", &plain, &mut NoPrompts).unwrap(),
        "my file.png"
    );
}

/// Covers: [F-CU-05] [F-CU-06] [FS-09-02]
#[test]
fn response_responseurl_and_header_read_the_response() {
    let text = |t: &str| parse_with(t, "BODY").unwrap();
    assert_eq!(text("{response}"), "BODY");
    assert_eq!(text("{responseurl}"), "https://x/final");
    // Header names are case-insensitive; a missing header is empty
    assert_eq!(text("{header:location}"), "https://x/loc");
    assert_eq!(text("{header:X-Id}"), "42");
    assert_eq!(text("{header:Nope}"), "");
}

const JSON: &str =
    r#"{"files":[{"url":"https://f/1","id":7,"ok":true}],"name":"n","nothing":null,"nested":{"a":"x"}}"#;

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn json_selects_converts_values_and_takes_an_explicit_input() {
    let value = |t: &str| parse_with(t, JSON).unwrap();
    assert_eq!(value("{json:files[0].url}"), "https://f/1");
    assert_eq!(value("{json:$.name}"), "n");
    assert_eq!(value("{json:files[0].id}"), "7");
    assert_eq!(value("{json:files[0].ok}"), "True");
    assert_eq!(value("{json:nothing}"), "");
    assert_eq!(value("{json:missing}"), "");
    // Braces inside a parameter must be escaped, or they start a nested function
    assert_eq!(
        parse("{json:\\{\"a\":\\{\"b\":\"deep\"\\}\\}|a.b}").unwrap(),
        "deep"
    );
    // An object cannot become text, several matches are an error, bad JSON is the invalid JSON case
    assert_eq!(
        message(parse_with("{json:nested}", JSON)),
        "Cannot cast a JSON object or array to a string."
    );
    let many = parse_with("{json:files[*].url}", r#"{"files":[{"url":"a"},{"url":"b"}]}"#);
    assert!(message(many).contains("multiple tokens"));
    assert!(matches!(
        parse_with("{json:a}", "<html>"),
        Err(SxcuError::JsonResponse(_))
    ));
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn json_paths_cover_the_newtonsoft_dialect() {
    let doc = r#"{"a":{"b":[10,20,30],"c d":"sp"},"list":[{"id":1},{"id":2}]}"#;
    let value = |t: &str| parse_with(t, doc).unwrap();
    assert_eq!(value("{json:a.b[-1]}"), "30");
    assert_eq!(value("{json:a['c d']}"), "sp");
    assert_eq!(value("{json:a.b[1:2]}"), "20");
    assert_eq!(value("{json:list[1].id}"), "2");
    // A recursive descent with two matches is the multiple tokens error
    assert!(message(parse_with("{json:$..id}", doc)).contains("multiple tokens"));
    // A filter is outside the supported dialect and says so
    assert!(message(parse_with("{json:list[?(@.id==1)]}", doc)).contains("JSONPath"));
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn xml_takes_the_first_nodes_value_an_attribute_or_an_explicit_input() {
    let xml = r#"<r><files><file id="9"><url>https://x/1</url></file><file><url>https://x/2</url></file></files></r>"#;
    assert_eq!(
        parse_with("{xml:/r/files/file[1]/url}", xml).unwrap(),
        "https://x/1"
    );
    assert_eq!(parse_with("{xml:/r/files/file[1]/@id}", xml).unwrap(), "9");
    assert_eq!(parse_with("{xml:/r/none}", xml).unwrap(), "");
    assert_eq!(
        parse(&format!("{{xml:{xml}|/r/files/file[2]/url}}")).unwrap(),
        "https://x/2"
    );
    // Invalid XML and a bad expression are empty, not a crash
    assert_eq!(parse_with("{xml:/r}", "<r>").unwrap(), "");
    assert_eq!(parse_with("{xml:///[}", xml).unwrap(), "");
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn regex_returns_the_match_a_group_or_works_on_an_explicit_input() {
    let html = r#"<a href="https://x/y">link</a>"#;
    let value = |t: &str| parse_with(t, html).unwrap();
    assert_eq!(value(r#"{regex:(?<=href=").+?(?=")}"#), "https://x/y");
    assert_eq!(value(r#"{regex:href="(.+?)"|1}"#), "https://x/y");
    assert_eq!(value(r#"{regex:href="(?<url>.+?)"|url}"#), "https://x/y");
    assert_eq!(value(r#"{regex:href="(.+?)"|9}"#), "");
    assert_eq!(value("{regex:nomatch}"), "");
    // A backslash in a parameter is the syntax escape, so a regex backslash is written twice
    assert_eq!(parse("{regex:ID=7|(?i)id=(\\\\d)|1}").unwrap(), "7");
    // .NET named groups with apostrophes
    assert_eq!(parse("{regex:ab|(?'n'a)b|n}").unwrap(), "a");
}

/// Covers: [F-CU-05] [F-CU-06] [FS-09-02]
#[test]
fn random_select_inputbox_outputbox_and_base64() {
    let mut prompts = Script {
        select: Some("two".to_owned()),
        input_box: Some("typed".to_owned()),
        shown: Vec::new(),
    };
    let cfg = Cfg::default();
    assert!(["a", "b", "c"].contains(&run("{random:a|b|c}", &cfg, &mut prompts).unwrap().as_str()));
    assert_eq!(run("{select:one||two}", &cfg, &mut prompts).unwrap(), "two");
    assert_eq!(run("{inputbox:Name|def}", &cfg, &mut prompts).unwrap(), "typed");
    assert_eq!(
        run("A{outputbox:Title|shown text}B", &cfg, &mut prompts).unwrap(),
        "AB"
    );
    assert_eq!(prompts.shown, vec!["Title|shown text".to_owned()]);
    assert_eq!(run("{outputbox:only}", &cfg, &mut prompts).unwrap(), "");
    assert_eq!(prompts.shown.last().map(String::as_str), Some("Output|only"));
    assert_eq!(parse("Basic {base64:user:pass}").unwrap(), "Basic dXNlcjpwYXNz");
    assert_eq!(parse("{base64:é}").unwrap(), "w6k=");
    // A select with only empty values asks nothing and gives nothing
    assert_eq!(run("{select:|}", &cfg, &mut prompts).unwrap(), "");
}

/// Covers: [F-CU-05] [F-CU-07] [FS-09-02]
#[test]
fn the_name_pattern_runs_first_when_asked_and_keeps_escapes_for_the_syntax() {
    let on = Cfg {
        file_name: "f".to_owned(),
        name_pattern: true,
        ..Cfg::default()
    };
    assert_eq!(run("y=%y {filename}", &on, &mut NoPrompts).unwrap(), "y=2026 f");
    assert_eq!(run("100\\%y", &on, &mut NoPrompts).unwrap(), "100%y");
    assert_eq!(parse("%y").unwrap(), "%y");
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn keeps_64_bit_integer_ids_exact() {
    assert_eq!(
        parse_with("{json:id}/{json:n}", r#"{"id":1234567890123456789,"n":5}"#).unwrap(),
        "1234567890123456789/5"
    );
}

/// Covers: [F-CU-05] [FS-09-02]
#[test]
fn refuses_a_nested_repetition_regex_and_bounds_the_searched_text() {
    let err = parse_with("{regex:(a+)+$}", "aaaa").unwrap_err().to_string();
    assert!(err.contains("nested repetition"), "{err}");
    assert!(parse_with(r"{regex:^(\\w+)\\.png$}", "a.png").is_ok());
    // Only the first million characters are searched
    let long = format!("{}needle", "x".repeat(1_500_000));
    assert_eq!(parse_with("[{regex:needle}]", &long).unwrap(), "[]");
}

/// Covers: [F-CU-01]
#[test]
fn a_runaway_pattern_is_stopped_with_an_error_instead_of_freezing() {
    // Backtracking on a pattern the nested-repetition check does not see
    let text = format!("{}!", "a".repeat(40));
    let result = parse_with("{regex:^(?:a\\|aa)*b}", &text);
    // Either the engine finishes with no match or the budget stops it; it must not hang or panic
    match result {
        Ok(value) => assert_eq!(value, ""),
        Err(error) => assert!(error.to_string().contains("stopped"), "{error}"),
    }
}

/// Covers: [F-CU-01]
#[test]
fn a_named_group_answers_the_group_parameter() {
    assert_eq!(parse_with(r"{regex:(?<id>\\d)|id}", "7").unwrap(), "7");
}
