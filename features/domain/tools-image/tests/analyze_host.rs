//! Tests of the analyze image host: the picture, the options window and the finished answer.
//!
//! Ported from: `$TS apps/desktop/test/analyze-host.test.ts`.

use std::cell::RefCell;
use sx_feature_tools_image::analyze_host::{Analysis, AnalyzeEnv, AnalyzeHost};
use sx_tools_data::analyze_image::{AiOptions, AnalysisOptionsView, AnalysisResult, KeyPresence, KeyUpdates};

/// The recorded calls, shared by the fakes.
#[derive(Default)]
struct Calls(RefCell<Vec<String>>);

impl Calls {
    fn push(&self, call: String) {
        self.0.borrow_mut().push(call);
    }
    fn all(&self) -> Vec<String> {
        self.0.borrow().clone()
    }
}

/// The options view the fake analysis reports.
fn view() -> AnalysisOptionsView {
    AnalysisOptionsView {
        options: AiOptions::default(),
        keys: KeyPresence {
            openai: true,
            gemini: false,
            openrouter: false,
        },
    }
}

/// A fake analysis service.
struct FakeAnalysis<'a>(&'a Calls);

impl Analysis for FakeAnalysis<'_> {
    fn view(&self) -> AnalysisOptionsView {
        view()
    }
    fn save(&self, _options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        self.0.push(format!("save {:?}", keys.openai));
        view()
    }
    fn set_prompt(&self, prompt: &str) {
        self.0.push(format!("prompt {prompt}"));
    }
    fn analyze(&self, image: &[u8], prompt: &str) -> AnalysisResult {
        self.0.push(format!("analyze {} {prompt}", image.len()));
        AnalysisResult::Done {
            text: "answer".to_owned(),
            milliseconds: 5,
        }
    }
}

/// Fake desktop services.
struct FakeEnv<'a> {
    calls: &'a Calls,
    region: Option<Vec<u8>>,
    picked: Option<String>,
    file: Option<Vec<u8>>,
}

impl AnalyzeEnv for FakeEnv<'_> {
    fn region_png(&self) -> Option<Vec<u8>> {
        self.region.clone()
    }
    fn pick_image(&self) -> Option<String> {
        self.picked.clone()
    }
    fn read_file(&self, _path: &str) -> Option<Vec<u8>> {
        self.file.clone()
    }
    fn basename(&self, path: &str) -> String {
        path.rsplit('/').next().unwrap_or(path).to_owned()
    }
    fn open_window(&self) {
        self.calls.push("open".to_owned());
    }
    fn close_options_window(&self) {
        self.calls.push("close options".to_owned());
    }
    fn open_url(&self, url: &str) {
        self.calls.push(format!("url {url}"));
    }
    fn copy_text(&self, text: &str) {
        self.calls.push(format!("copy {text}"));
    }
    fn play_sound(&self) {
        self.calls.push("sound".to_owned());
    }
}

/// An environment with the default file of three bytes.
fn env<'a>(
    calls: &'a Calls,
    region: Option<Vec<u8>>,
    picked: Option<&str>,
    file: Option<Vec<u8>>,
) -> FakeEnv<'a> {
    FakeEnv {
        calls,
        region,
        picked: picked.map(str::to_owned),
        file,
    }
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn starting_opens_the_window_with_the_picture_and_its_file_name() {
    // Scenario: from a file, from a captured picture
    let calls = Calls::default();
    let analysis = FakeAnalysis(&calls);
    let environment = env(&calls, None, None, Some(vec![1, 2, 3]));
    let host = AnalyzeHost::new(&analysis, &environment);
    host.start_from_file("/p/shot.png");
    assert_eq!(calls.all(), ["open"]);
    let session = host.session();
    assert_eq!(
        (session.png, session.name.as_deref()),
        (Some(vec![1, 2, 3]), Some("shot.png"))
    );
    assert!(session.options.keys.openai);
    host.start(Some(vec![9]), None);
    let session = host.session();
    assert_eq!((session.png, session.name), (Some(vec![9]), None));
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn an_unreadable_file_opens_the_window_empty() {
    // Scenario: the file cannot be read
    let calls = Calls::default();
    let analysis = FakeAnalysis(&calls);
    let environment = env(&calls, None, None, None);
    let host = AnalyzeHost::new(&analysis, &environment);
    host.start_from_file("/p/x.png");
    assert_eq!(host.session().png, None);
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn only_a_real_selection_replaces_the_picture_and_its_name() {
    // Scenario: region, image, cancels, unreadable
    let calls = Calls::default();
    let analysis = FakeAnalysis(&calls);
    let environment = env(&calls, Some(vec![5]), Some("/p/new.jpg"), Some(vec![1, 2, 3]));
    let host = AnalyzeHost::new(&analysis, &environment);
    host.start(Some(vec![1]), Some("old.png"));
    assert_eq!(host.select_region(), Some(vec![5]));
    assert_eq!(host.session().name, None);
    assert_eq!(host.select_image(), Some(vec![1, 2, 3]));
    assert_eq!(host.session().name.as_deref(), Some("new.jpg"));
    // Cancelled dialogs keep the picture
    let none = env(&calls, None, None, Some(vec![1, 2, 3]));
    let keep = AnalyzeHost::new(&analysis, &none);
    keep.start(Some(vec![1]), Some("keep.png"));
    assert_eq!((keep.select_region(), keep.select_image()), (None, None));
    assert_eq!(keep.session().name.as_deref(), Some("keep.png"));
    // A picked file that cannot be read keeps it too
    let unreadable = env(&calls, None, Some("/p/x"), None);
    let host = AnalyzeHost::new(&analysis, &unreadable);
    host.start(Some(vec![1]), Some("keep.png"));
    assert_eq!(host.select_image(), None);
    assert_eq!(host.session().name.as_deref(), Some("keep.png"));
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn analyze_remembers_the_prompt_and_needs_a_picture() {
    // Scenario: no picture, then a picture
    let calls = Calls::default();
    let analysis = FakeAnalysis(&calls);
    let environment = env(&calls, None, None, None);
    let host = AnalyzeHost::new(&analysis, &environment);
    assert_eq!(
        host.analyze("Q"),
        AnalysisResult::Failed {
            message: "Select or drop an image first.".to_owned()
        }
    );
    host.start(Some(vec![1, 2]), None);
    assert_eq!(
        host.analyze("Describe"),
        AnalysisResult::Done {
            text: "answer".to_owned(),
            milliseconds: 5
        }
    );
    let all = calls.all();
    assert!(all.contains(&"prompt Describe".to_owned()));
    assert!(all.contains(&"analyze 2 Describe".to_owned()));
}

/// Covers: [F-T-07] [FS-15-07] [S-TOOL-13]
#[test]
fn done_copies_only_when_asked_and_key_pages_and_saves_go_through() {
    // Scenario: copy on and off, key page per provider, save closes the options window
    let calls = Calls::default();
    let analysis = FakeAnalysis(&calls);
    let environment = env(&calls, None, None, None);
    let host = AnalyzeHost::new(&analysis, &environment);
    // Copy on with text, copy on without text, copy off: the sound always plays
    host.done("text", true);
    host.done("", true);
    host.done("text", false);
    assert_eq!(calls.all(), ["copy text", "sound", "sound", "sound"]);
    host.open_key_page("Gemini");
    host.open_key_page("Unknown");
    let all = calls.all();
    assert_eq!(
        all[all.len() - 2..],
        [
            "url https://aistudio.google.com/app/apikey",
            "url https://platform.openai.com/api-keys"
        ]
    );
    // Saving goes to the service, then the options window closes
    host.save_options(
        AiOptions::default(),
        &KeyUpdates {
            openai: Some("k".to_owned()),
            ..KeyUpdates::default()
        },
    );
    let all = calls.all();
    assert_eq!(all[all.len() - 2..], ["save Some(\"k\")", "close options"]);
}
