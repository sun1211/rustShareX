//! Ports of `$TS custom-uploader-service.test.ts`: the custom uploader library, import and export, the opened-file import, the
//! test panel and the URL syntax test.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use sx_feature_upload::MemoryStore;
use sx_feature_upload::custom::{
    Answer, CustomUploaderService, EngineResult, Question, SxcuFile, TestInput, TestStatus, UploadEngine,
    UploadRequest,
};
use sx_platform::fake::SeededRandom;
use sx_sharex_json::{Value, read_json};
use sx_sxcu::DestinationFlag;

/// An engine that records what it was asked to run and answers like the `$TS` stand-in.
#[derive(Default)]
struct Engine {
    runs: Mutex<Vec<String>>,
}

/// `override:index:image destination:file destination` of task settings, as the `$TS` test describes them.
fn describe(settings: &Value) -> String {
    let o = settings.as_object().unwrap();
    // One arm per case
    let text = |k: &str| match o.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.text().to_owned(),
        _ => String::new(),
    };
    format!(
        "{}:{}:{}:{}",
        text("OverrideCustomUploader"),
        text("CustomUploaderIndex"),
        text("ImageDestination"),
        text("FileDestination")
    )
}

impl UploadEngine for Engine {
    fn upload(&self, request: &UploadRequest<'_>) -> Result<EngineResult, String> {
        self.runs.lock().unwrap().push(format!(
            "upload {} {} {} {}",
            request.data_type,
            request.file_name,
            request.bytes.len(),
            describe(request.settings)
        ));
        Ok(EngineResult {
            url: "https://host/x.png".into(),
            ..EngineResult::default()
        })
    }
    fn shorten(&self, url: &str, settings: &Value) -> Result<EngineResult, String> {
        self.runs
            .lock()
            .unwrap()
            .push(format!("shorten {url} {}", describe(settings)));
        Ok(EngineResult {
            url: "https://s/1".into(),
            ..EngineResult::default()
        })
    }
    fn share(&self, url: &str, settings: &Value) -> Result<EngineResult, String> {
        self.runs
            .lock()
            .unwrap()
            .push(format!("share {url} {}", describe(settings)));
        Ok(EngineResult {
            errors: vec!["sharing failed".into()],
            ..EngineResult::default()
        })
    }
}

/// The service over a default uploaders document, the store and the engine it runs through.
fn setup() -> (CustomUploaderService, Arc<MemoryStore>, Arc<Engine>) {
    let store = Arc::new(MemoryStore::new(
        sx_config::default_value("UploadersConfig").unwrap(),
    ));
    let engine = Arc::new(Engine::default());
    let service = CustomUploaderService::new(
        store.clone(),
        engine.clone(),
        Arc::new(SeededRandom::new(1)),
        "21.0.0",
    );
    (service, store, engine)
}

/// The default task settings the test panel overrides.
fn base() -> Value {
    sx_config::default_value("TaskSettings").unwrap()
}

/// A patch object from JSON text.
fn patch(json: &str) -> Value {
    read_json(json).unwrap()
}

/// A text member of an item.
fn text(item: &Value, key: &str) -> String {
    item.as_object()
        .unwrap()
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

const SXCU: &str = r#"{"Version":"13.7.1","Name":"My host","DestinationType":"ImageUploader, FileUploader","RequestMethod":"POST","RequestURL":"https://i.example.com/upload","Body":"MultipartFormData","FileFormName":"file","URL":"{json:data.link}"}"#;

/// A file of the import.
fn file(name: &str, body: &str) -> SxcuFile {
    SxcuFile {
        name: name.into(),
        text: body.into(),
    }
}

/// The titles of the library.
fn titles(s: &CustomUploaderService) -> Vec<String> {
    s.library().items.iter().map(|i| i.title.clone()).collect()
}

/// Covers: [F-CU-02][F-CU-03][S-CU-01]
/// Ported: creating adds a POST / multipart uploader at the end; titles use the name, else the request host
#[test]
fn creating_adds_a_post_multipart_uploader_at_the_end_titles_use_the_name_else_the_request_host() {
    let (s, _, _) = setup();
    // 1. A new item is POST, multipart, stamped with the running version
    let index = s.create();
    let item = s.get(index).unwrap();
    assert_eq!(text(&item, "RequestMethod"), "POST");
    assert_eq!(text(&item, "Body"), "MultipartFormData");
    assert_eq!(text(&item, "Version"), "21.0.0");
    // 2. Name it: the title is the name and the host comes from the URL
    assert!(s.update(
        index,
        &patch(r#"{"Name":"Mine","RequestURL":"https://www.example.com/up"}"#)
    ));
    let first = &s.library().items[0];
    assert_eq!(
        (first.title.as_str(), first.host.as_str()),
        ("Mine", "example.com")
    );
    assert_eq!(first.request_url, "https://www.example.com/up");
    // 3. Clear the name: the title falls back to the host
    s.update(index, &patch(r#"{"Name":""}"#));
    assert_eq!(titles(&s), ["example.com"]);
}

/// Covers: [F-CU-02][F-CU-03][S-CU-01]
/// Ported: update refuses unknown uploaders and wrong types, keeps dictionaries and the flags in file order
#[test]
fn update_refuses_unknown_uploaders_and_wrong_types_keeps_dictionaries_and_the_flags_in_file_order() {
    let (s, _, _) = setup();
    let i = s.create();
    // 1. Refusals: bad index, number for a text field, bad method, bad body
    assert!(!s.update(5, &patch(r#"{"Name":"x"}"#)));
    assert!(!s.update(i, &patch(r#"{"Name":5}"#)));
    assert!(!s.update(i, &patch(r#"{"RequestMethod":"FETCH"}"#)));
    assert!(!s.update(i, &patch(r#"{"Body":"Pictures"}"#)));
    // 2. Dictionaries, method, body and flags (re-written in file order)
    assert!(s.update(
        i,
        &patch(
            r#"{"Headers":{"X-A":"1"},"Parameters":{},"DestinationType":"FileUploader,ImageUploader","RequestMethod":"PUT","Body":"JSON"}"#
        )
    ));
    let item = s.get(i).unwrap();
    assert_eq!(text(&item, "DestinationType"), "ImageUploader, FileUploader");
    assert_eq!(text(&item, "RequestMethod"), "PUT");
    assert_eq!(text(&item, "Body"), "JSON");
    let o = item.as_object().unwrap();
    assert_eq!(
        o.get("Headers")
            .and_then(Value::as_object)
            .unwrap()
            .get("X-A")
            .and_then(Value::as_str),
        Some("1")
    );
    // An empty dictionary is stored as absent
    assert!(o.get("Parameters").is_none_or(Value::is_null));
    // 3. A dictionary needs text values
    assert!(!s.update(i, &patch(r#"{"Headers":{"X-A":1}}"#)));
}

/// Covers: [F-CU-02][F-CU-03][S-CU-01]
/// Ported: duplicate copies the selected one to the end; remove shifts the active selections as the original does
#[test]
fn duplicate_copies_the_selected_one_to_the_end_remove_shifts_the_active_selections_as_the_original_does() {
    let (s, _, _) = setup();
    // Three named uploaders
    for name in ["A", "B", "C"] {
        let i = s.create();
        s.update(i, &patch(&format!(r#"{{"Name":"{name}"}}"#)));
    }
    s.set_selected(DestinationFlag::ImageUploader, 2);
    s.set_selected(DestinationFlag::TextUploader, 1);
    // 1. Duplicate copies to the end; an unknown index copies nothing
    assert_eq!(s.duplicate(0), Some(3));
    assert_eq!(text(&s.get(3).unwrap(), "Name"), "A");
    assert_eq!(s.duplicate(9), None);
    // 2. Removing shifts the selections as `$TS` expects: image 2 → 1, text 1 resets to the last (also 1), file stays
    assert!(s.remove(3));
    assert!(s.remove(1));
    assert_eq!(titles(&s), ["A", "C"]);
    let lib = s.library();
    assert_eq!(lib.selected(DestinationFlag::ImageUploader), 1);
    assert_eq!(lib.selected(DestinationFlag::TextUploader), 1);
    assert_eq!(lib.selected(DestinationFlag::FileUploader), 0);
    // 3. An unknown index removes nothing
    assert!(!s.remove(7));
}

/// Covers: [F-CU-02][F-CU-03][S-CU-01]
/// Ported: clear removes everything and resets the selections to 0; setSelected accepts only listed uploaders
#[test]
fn clear_removes_everything_and_resets_the_selections_to_0_set_selected_accepts_only_listed_uploaders() {
    let (s, _, _) = setup();
    s.create();
    s.create();
    // 1. Only an uploader of the list can be selected
    assert!(s.set_selected(DestinationFlag::FileUploader, 1));
    assert!(!s.set_selected(DestinationFlag::FileUploader, 2));
    // 2. Clearing resets every selection
    s.clear();
    let lib = s.library();
    assert!(lib.items.is_empty());
    assert_eq!(lib.selected(DestinationFlag::FileUploader), 0);
    assert_eq!(lib.selected(DestinationFlag::ImageUploader), 0);
    // 3. Nothing to select in an empty list
    assert!(!s.set_selected(DestinationFlag::ImageUploader, 0));
}

/// Covers: [F-CU-02][F-CU-03][S-CU-01]
/// Ported: every change is saved and announced
#[test]
fn every_change_is_saved_and_announced() {
    let (s, store, _) = setup();
    let changes = Arc::new(Mutex::new(0));
    let seen = changes.clone();
    s.on_changed(Box::new(move || *seen.lock().unwrap() += 1));
    s.create();
    // One change: one announcement and one save
    assert_eq!(*changes.lock().unwrap(), 1);
    assert_eq!(store.saves(), 1);
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: imports `.sxcu` files at the end, counts them, reports refused files and ignores other extensions
#[test]
fn imports_sxcu_files_at_the_end_counts_them_reports_refused_files_and_ignores_other_extensions() {
    let (s, _, _) = setup();
    let old =
        r#"{"Version":"1.0.0","Name":"Old","DestinationType":"ImageUploader","RequestURL":"https://x"}"#;
    // One good file, one broken file, one old unsupported file, one .txt
    let report = s.import_files(&[
        file("a.sxcu", SXCU),
        file("b.sxcu", "{not json"),
        file("old.SXCU", old),
        file("notes.txt", SXCU),
    ]);
    assert_eq!(report.imported, 1);
    assert_eq!(report.errors.len(), 2);
    assert_eq!(titles(&s), ["My host"]);
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: export checks the original's three rules, then writes the `.sxcu` named after the uploader
#[test]
fn export_checks_the_originals_three_rules_then_writes_the_sxcu_named_after_the_uploader() {
    let (s, _, _) = setup();
    // 1. Unknown index
    assert_eq!(
        s.export_item(0),
        Err("Select a custom uploader to export.".to_owned())
    );
    // 2. No URL
    let i = s.create();
    assert_eq!(
        s.export_item(i),
        Err("Request URL must be configured before exporting.".to_owned())
    );
    // 3. No destination
    s.update(
        i,
        &patch(r#"{"Name":"My host","RequestURL":"https://i.example.com/upload"}"#),
    );
    assert_eq!(
        s.export_item(i),
        Err("At least one destination type must be selected before exporting.".to_owned())
    );
    // 4. A valid one round-trips through the decoder
    s.update(i, &patch(r#"{"DestinationType":"ImageUploader"}"#));
    let exported = s.export_item(i).unwrap();
    assert_eq!(exported.file_name, "My host.sxcu");
    let back = sx_sxcu::decode_sxcu(&exported.text).unwrap();
    assert_eq!(
        (
            back.name.as_str(),
            back.request_url.as_str(),
            back.destination_type
        ),
        ("My host", "https://i.example.com/upload", 1)
    );
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: export all writes one file per uploader
#[test]
fn export_all_writes_one_file_per_uploader() {
    let (s, _, _) = setup();
    s.import_files(&[file("a.sxcu", SXCU)]);
    let i = s.create();
    s.update(i, &patch(r#"{"RequestURL":"https://other.example.org/x"}"#));
    let names: Vec<String> = s.export_all().into_iter().map(|f| f.file_name).collect();
    assert_eq!(names, ["My host.sxcu", "other.example.org.sxcu"]);
}

/// A scripted answer that records the question.
fn answer(reply: Option<Answer>, asked: &mut Vec<String>) -> impl FnMut(&Question) -> Option<Answer> + '_ {
    move |q| {
        asked.push(format!("{} {}", q.buttons, q.message));
        reply
    }
}

/// Covers: [F-CU-09][FS-09-13]
/// Ported: Yes adds and activates per destination type, No only adds, Cancel and closing import nothing
#[test]
fn yes_adds_and_activates_per_destination_type_no_only_adds_cancel_and_closing_import_nothing() {
    let (s, _, _) = setup();
    let mut asked = Vec::new();
    // 1. Cancel and closing the box import nothing
    let cancelled = s.import_opened(
        &file("a.sxcu", SXCU),
        &mut answer(Some(Answer::Cancel), &mut asked),
    );
    assert_eq!(cancelled.status, "cancelled");
    let closed = s.import_opened(&file("a.sxcu", SXCU), &mut answer(None, &mut asked));
    assert_eq!(closed.status, "cancelled");
    assert!(s.library().items.is_empty());
    // The original's question names the destinations as images/files
    assert_eq!(
        asked[0],
        r#"YesNoCancel Would you like to set "My host" as the active custom uploader for images/files?"#
    );
    // 2. No adds without activating
    s.create();
    let added = s.import_opened(&file("a.sxcu", SXCU), &mut answer(Some(Answer::No), &mut asked));
    assert_eq!((added.status, added.index), ("added", Some(1)));
    assert_eq!(s.library().selected(DestinationFlag::ImageUploader), 0);
    // 3. Yes selects the new uploader for its types and offers the default destinations
    let active = s.import_opened(&file("a.sxcu", SXCU), &mut answer(Some(Answer::Yes), &mut asked));
    assert_eq!((active.status, active.index), ("activated", Some(2)));
    let lib = s.library();
    assert_eq!(
        [
            lib.selected(DestinationFlag::ImageUploader),
            lib.selected(DestinationFlag::FileUploader),
            lib.selected(DestinationFlag::TextUploader)
        ],
        [2, 2, 0]
    );
    assert_eq!(
        active.task_settings,
        [
            ("ImageDestination", "CustomImageUploader"),
            ("FileDestination", "CustomFileUploader")
        ]
    );
}

/// Covers: [F-CU-09][FS-09-13]
/// Ported: a file without destination types asks Yes / No to add it; a refused file never asks
#[test]
fn a_file_without_destination_types_asks_yes_no_to_add_it_a_refused_file_never_asks() {
    let (s, _, _) = setup();
    let mut asked = Vec::new();
    // 1. No DestinationType: the only question is whether to add it
    let bare = r#"{"Version":"20.0.0","Name":"Bare","RequestURL":"https://b.example.com/"}"#;
    let out = s.import_opened(&file("b.sxcu", bare), &mut answer(Some(Answer::Yes), &mut asked));
    assert_eq!((out.status, out.index), ("added", Some(0)));
    assert_eq!(asked, [r#"YesNo Would you like to add "Bare" custom uploader?"#]);
    // 2. A ≤12.3.1 file is refused and nothing is asked
    let old =
        r#"{"Version":"12.0.0","Name":"Old","DestinationType":"ImageUploader","RequestURL":"https://x"}"#;
    let refused = s.import_opened(&file("o.sxcu", old), &mut |_| panic!("never asked"));
    assert_eq!(
        (refused.status, refused.message.as_deref()),
        ("refused", Some("Unsupported custom uploader: Old"))
    );
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: each test kind runs the chosen uploader through the engine with the override settings
#[test]
fn each_test_kind_runs_the_chosen_uploader_through_the_engine_with_the_override_settings() {
    let (s, _, engine) = setup();
    s.import_files(&[file("a.sxcu", SXCU)]);
    let run = |kind, index, input: Option<&str>| s.test(kind, index, input, None, &base());
    // 1. Image, file, shortener, sharing (fails), text (needs input)
    let image = run(DestinationFlag::ImageUploader, 0, None);
    assert_eq!(
        (image.status, image.url.as_str()),
        (TestStatus::Completed, "https://host/x.png")
    );
    assert_eq!(
        run(DestinationFlag::FileUploader, 0, None).status,
        TestStatus::Completed
    );
    let short = run(DestinationFlag::UrlShortener, 0, None);
    assert_eq!(
        (short.status, short.url.as_str()),
        (TestStatus::Completed, "https://s/1")
    );
    let shared = run(DestinationFlag::UrlSharingService, 0, None);
    assert_eq!(
        (shared.status, shared.errors),
        (TestStatus::Failed, vec!["sharing failed".to_owned()])
    );
    assert_eq!(
        run(DestinationFlag::TextUploader, 0, None).status,
        TestStatus::Cancelled
    );
    assert_eq!(
        run(DestinationFlag::TextUploader, 0, Some("sample")).status,
        TestStatus::Completed
    );
    // 2. An unknown uploader runs nothing
    assert_eq!(
        run(DestinationFlag::ImageUploader, 4, None).status,
        TestStatus::Cancelled
    );
    let runs = engine.runs.lock().unwrap();
    // The picture upload runs with the override on and the image destination custom
    assert!(
        runs[0].starts_with("upload image Test.png 70 true:0:CustomImageUploader:"),
        "{}",
        runs[0]
    );
    // The text upload carries the six bytes of 'sample'
    assert!(
        runs.last().unwrap().starts_with("upload text Test.txt 6 true:0:"),
        "{}",
        runs.last().unwrap()
    );
    assert!(
        runs[2].contains("shorten https://getsharex.com true:0"),
        "{}",
        runs[2]
    );
}

/// Covers: [F-CU-11][F-CU-18][S-CU-01]
/// Ported: a caller's file or link replaces the sample picture and the home page (sharex sxcu test)
#[test]
fn a_callers_file_or_link_replaces_the_sample_picture_and_the_home_page() {
    let (s, _, engine) = setup();
    s.import_files(&[file("a.sxcu", SXCU)]);
    let own_file = TestInput {
        file: Some((vec![0; 3], "mine.bin".into())),
        url: None,
    };
    s.test(DestinationFlag::FileUploader, 0, None, Some(&own_file), &base());
    let own_url = TestInput {
        file: None,
        url: Some("https://example.com/long".into()),
    };
    s.test(DestinationFlag::UrlShortener, 0, None, Some(&own_url), &base());
    // The given file (3 bytes) and the given link were sent
    let runs = engine.runs.lock().unwrap();
    assert!(
        runs[0].starts_with("upload file mine.bin 3 true:0:"),
        "{}",
        runs[0]
    );
    assert!(
        runs[1].contains("shorten https://example.com/long true:0"),
        "{}",
        runs[1]
    );
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: the syntax test applies the expression to the response and shows engine errors as text
#[test]
fn the_syntax_test_applies_the_expression_to_the_response_and_shows_engine_errors_as_text() {
    let (s, _, _) = setup();
    // 1. A JSON path over the response
    assert_eq!(
        s.test_syntax(
            r#"{"status":200,"data":{"link":"https://example.com/image.png"}}"#,
            "{json:data.link}"
        ),
        "https://example.com/image.png"
    );
    // 2. A function over bad JSON shows as an error text
    assert!(
        s.test_syntax("not json", "{json:data.link}")
            .starts_with("Error\r\n")
    );
    // 3. An empty expression shows nothing
    assert_eq!(s.test_syntax("{}", ""), "");
}

/// An engine whose answers carry a link together with an error text (a warning beside a link, as Imgur's kept first refusal
/// after its own token refresh and retry), or an error without any link.
struct WarningEngine {
    /// The link of the answers.
    url: &'static str,
}

impl UploadEngine for WarningEngine {
    fn upload(&self, _request: &UploadRequest<'_>) -> Result<EngineResult, String> {
        Ok(EngineResult {
            url: self.url.into(),
            errors: vec!["token refreshed after a refusal".into()],
            response_text: "R".into(),
        })
    }
    fn shorten(&self, _url: &str, _settings: &Value) -> Result<EngineResult, String> {
        self.upload(&UploadRequest {
            data_type: "text",
            file_name: "",
            bytes: &[],
            settings: &Value::Null,
        })
    }
    fn share(&self, _url: &str, _settings: &Value) -> Result<EngineResult, String> {
        self.shorten("", &Value::Null)
    }
}

/// The service over a default uploaders document and [`WarningEngine`] with this link, with the one uploader of [`SXCU`].
fn warning_service(url: &'static str) -> CustomUploaderService {
    let store = Arc::new(MemoryStore::new(
        sx_config::default_value("UploadersConfig").unwrap(),
    ));
    let service = CustomUploaderService::new(
        store,
        Arc::new(WarningEngine { url }),
        Arc::new(SeededRandom::new(1)),
        "21.0.0",
    );
    service.import_files(&[file("a.sxcu", SXCU)]);
    service
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: `CustomUploaderSettingsViewModel.TestAsync` of the original (`result.IsError ? "Test failed." : "Test completed."`, with
/// `UploadResult.IsError` = errors and (no link expected or no link)): errors beside a link are a warning, the test completed.
/// The `$TS` `outcomeOf` (`errors.length > 0 ? "failed" : "completed"`) fails any error; the original wins (RD6).
#[test]
fn a_test_with_errors_beside_a_link_completes() {
    let outcome =
        warning_service("https://host/x.png").test(DestinationFlag::ImageUploader, 0, None, None, &base());
    // The link and the warning are both shown, and the status is the original's "Test completed."
    assert_eq!(
        (outcome.status, outcome.url.as_str(), outcome.errors),
        (
            TestStatus::Completed,
            "https://host/x.png",
            vec!["token refreshed after a refusal".to_owned()]
        )
    );
}

/// Covers: [F-CU-11][S-CU-01]
/// Ported: the same original rule, the failure branch: an error and no link back is an error, "Test failed.".
#[test]
fn a_test_with_errors_and_no_link_fails() {
    let outcome = warning_service("").test(DestinationFlag::ImageUploader, 0, None, None, &base());
    assert_eq!(
        (outcome.status, outcome.url.as_str(), outcome.errors),
        (
            TestStatus::Failed,
            "",
            vec!["token refreshed after a refusal".to_owned()]
        )
    );
}
