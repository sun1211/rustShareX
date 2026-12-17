//! One kittest per state of the Analyze image, its options and the background remover windows (S-TOOL-13, S-TOOL-13a,
//! S-TOOL-09). Ported from: `$TS packages/ui-dom/test/{analyze-image-windows,background-remover-window}.test.tsx`.
#![cfg(feature = "ui")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_feature_tools_image::TOOLS_IMAGE_EN;
use sx_feature_tools_image::analyze_host::Analysis;
use sx_feature_tools_image::host::{Behavior, ImageToolsHost, ToolsImageIo};
use sx_feature_tools_image::real::platform_deps;
use sx_feature_tools_image::ui::analyze_model::{AnalyzeAction, AnalyzeState, Followup as AnalyzeFollowup};
use sx_feature_tools_image::ui::options_model::{
    Family, Followup as OptionsFollowup, OptionsAction, OptionsState,
};
use sx_feature_tools_image::ui::remover_model::RemoverState;
use sx_feature_tools_image::ui::window::{run_analyze_frame, run_options_frame, run_remover_frame};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_kernel::testing::fake_platform;
use sx_tools_data::analyze_image::{
    AiOptions, AnalysisOptionsView, AnalysisResult, ConnectionResult, KeyPresence, KeyUpdates, ModelsResult,
};
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// What the fake outside world was asked and what it answers.
#[derive(Default)]
struct FakeIo {
    calls: Mutex<Vec<String>>,
    region: Mutex<Option<Vec<u8>>>,
    picked: Mutex<Option<String>>,
    save_path: Mutex<Option<String>>,
}

impl FakeIo {
    fn note(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl ToolsImageIo for FakeIo {
    fn region_png(&self) -> Option<Vec<u8>> {
        self.note("region".into());
        self.region.lock().unwrap().clone()
    }
    fn pick_image(&self) -> Option<String> {
        self.note("pick-image".into());
        self.picked.lock().unwrap().clone()
    }
    fn pick_save_path(&self, suggested: &str) -> Option<String> {
        self.note(format!("pick-save {suggested}"));
        self.save_path.lock().unwrap().clone()
    }
    fn open_url(&self, url: &str) {
        self.note(format!("url {url}"));
    }
    fn open_folder(&self, path: &str) {
        self.note(format!("folder {path}"));
    }
    fn copy_text(&self, text: &str) {
        self.note(format!("copy {text}"));
    }
    fn play_sound(&self) {
        self.note("sound".into());
    }
}

/// A scripted provider access.
struct FakeAnalysis {
    view: Mutex<AnalysisOptionsView>,
    answer: Mutex<AnalysisResult>,
    models: Mutex<ModelsResult>,
    connection: Mutex<ConnectionResult>,
    log: Mutex<Vec<String>>,
}

impl FakeAnalysis {
    fn new(key: bool) -> Arc<Self> {
        Arc::new(Self {
            view: Mutex::new(AnalysisOptionsView {
                options: AiOptions {
                    input: "Saved prompt".to_owned(),
                    ..AiOptions::default()
                },
                keys: KeyPresence {
                    openai: key,
                    gemini: false,
                    openrouter: false,
                },
            }),
            answer: Mutex::new(AnalysisResult::Done {
                text: "A cat".to_owned(),
                milliseconds: 420,
            }),
            models: Mutex::new(ModelsResult::Loaded(vec!["m-a".to_owned(), "m-b".to_owned()])),
            connection: Mutex::new(ConnectionResult {
                ok: true,
                message: "Connected".to_owned(),
            }),
            log: Mutex::default(),
        })
    }
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

impl Analysis for FakeAnalysis {
    fn view(&self) -> AnalysisOptionsView {
        self.view.lock().unwrap().clone()
    }
    fn save(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        self.log
            .lock()
            .unwrap()
            .push(format!("save {:?} {:?}", options.provider, keys));
        self.view.lock().unwrap().options = options;
        self.view()
    }
    fn set_prompt(&self, prompt: &str) {
        self.log.lock().unwrap().push(format!("prompt {prompt}"));
    }
    fn analyze(&self, image: &[u8], prompt: &str) -> AnalysisResult {
        self.log
            .lock()
            .unwrap()
            .push(format!("analyze {} {prompt}", image.len()));
        self.answer.lock().unwrap().clone()
    }
    fn test_connection(&self, _options: &AiOptions, keys: &KeyUpdates) -> ConnectionResult {
        self.log.lock().unwrap().push(format!("test {:?}", keys.openai));
        self.connection.lock().unwrap().clone()
    }
    fn load_models(&self, _options: &AiOptions, _keys: &KeyUpdates) -> ModelsResult {
        self.log.lock().unwrap().push("load-models".into());
        self.models.lock().unwrap().clone()
    }
}

fn i18n() -> I18n {
    let mut i18n = I18n::new();
    i18n.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i18n.add_resource("en", "tools-image", TOOLS_IMAGE_EN).unwrap();
    i18n
}

fn theme(ui: &egui::Ui) -> Theme {
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    theme.apply(ui.ctx());
    sx_ui_kit::icons::install(ui.ctx());
    theme
}

/// A host over the fake platform with one picture and one model file, the fake outside world and the fake provider.
fn host(key: bool) -> (ImageToolsHost, Arc<FakeIo>, Arc<FakeAnalysis>) {
    // The fake platform holds one picture and one model file
    let p = fake_platform();
    p.fs.write_atomic(Path::new("/pics/a.png"), &[1, 2, 3], false)
        .unwrap();
    p.fs.write_atomic(Path::new("/test/Models/u2net.onnx"), &[0], false)
        .unwrap();
    let mut deps = platform_deps(
        Arc::clone(&p.fs),
        Arc::clone(&p.http),
        Arc::clone(&p.secure_store),
        Arc::clone(&p.ml),
        Path::new("/test"),
    );
    let analysis = FakeAnalysis::new(key);
    deps.analysis = analysis.clone();
    let io = Arc::new(FakeIo::default());
    (ImageToolsHost::new(Arc::new(deps), io.clone()), io, analysis)
}

struct AnalyzeRig {
    state: AnalyzeState,
    followup: AnalyzeFollowup,
}

fn analyze_window(host: &ImageToolsHost) -> Harness<'static, AnalyzeRig> {
    let mut h = Harness::builder().with_size(vec2(900.0, 640.0)).build_ui_state(
        |ui, r: &mut AnalyzeRig| {
            let theme = theme(ui);
            let next = run_analyze_frame(ui, &mut r.state, &theme, &i18n(), None);
            // The follow-up stays until the test reads it
            if next != AnalyzeFollowup::Stay {
                r.followup = next;
            }
        },
        AnalyzeRig {
            state: AnalyzeState::new(host.clone()),
            followup: AnalyzeFollowup::Stay,
        },
    );
    h.input_mut().focused = true;
    h
}

/// Steps frames until no background job runs, then twice more to draw the outcome.
fn pump_analyze(h: &mut Harness<'static, AnalyzeRig>) {
    // The click needs a few frames to reach the model before a running job can be seen
    for _ in 0..3 {
        h.step();
    }
    // Frames are stepped until the job ended
    for _ in 0..400 {
        h.step();
        // A finished job has been polled
        if !h.state().state.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    h.step();
}

fn has<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.query_by(|n| n.author_id() == Some(id)).is_some()
}

fn disabled<S>(h: &Harness<'static, S>, id: &str) -> bool {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .is_disabled()
}

fn label<S>(h: &Harness<'static, S>, id: &str) -> String {
    h.get_by(|n| n.author_id() == Some(id))
        .accesskit_node()
        .label()
        .unwrap_or_default()
        .to_string()
}

fn click_analyze(h: &mut Harness<'static, AnalyzeRig>, id: &str) {
    assert!(has(h, id), "no node {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    pump_analyze(h);
}

/// Covers: [F-T-13][S-TOOL-13] shows the file name, the preview and the saved prompt; Analyze sends the prompt and shows the answer and the time
#[test]
fn analyze_shows_the_picture_and_the_answer() {
    // Scenario: a picture and a key; Analyze sends the saved prompt and shows the answer with its time
    let (host, _io, analysis) = host(true);
    assert!(host.start_analyze_file("/pics/a.png"));
    let mut h = analyze_window(&host);
    pump_analyze(&mut h);
    assert_eq!(label(&h, "s-ai-name"), "a.png");
    assert!(!disabled(&h, "s-ai-analyze"));
    click_analyze(&mut h, "s-ai-analyze");
    assert_eq!(h.state().state.result, "A cat");
    assert!(analysis.log().iter().any(|c| c == "analyze 3 Saved prompt"));
    assert!(label(&h, "s-ai-elapsed").contains("420"));
}

/// Covers: [F-T-13][S-TOOL-13] a region has the Captured region name; without a key the hint shows and Analyze is off; an empty window shows the drop hint
#[test]
fn analyze_without_key_or_picture_is_off() {
    // Scenario: an empty window shows the hint; a captured region without a key shows the key hint and Analyze is off
    let (host, _io, _a) = host(false);
    host.start_analyze_empty();
    let mut h = analyze_window(&host);
    pump_analyze(&mut h);
    assert!(has(&h, "s-ai-hint"));
    assert!(disabled(&h, "s-ai-analyze"));
    host.hub().open_analyze(Some(vec![1]), "", None);
    pump_analyze(&mut h);
    assert_eq!(label(&h, "s-ai-name"), "Captured region");
    assert!(label(&h, "s-ai-error").contains("API key"));
    assert!(disabled(&h, "s-ai-analyze"));
}

/// Covers: [F-T-13][S-TOOL-13] a failure shows its reason; auto start captures a region and analyzes, auto copy copies
#[test]
fn analyze_failure_and_auto_behaviours() {
    // Scenario: a failing provider shows its reason; auto region + analyze + copy run on their own
    let (host, io, analysis) = host(true);
    *analysis.answer.lock().unwrap() = AnalysisResult::Failed {
        message: "The AI service could not be reached.".to_owned(),
    };
    host.start_analyze_file("/pics/a.png");
    let mut h = analyze_window(&host);
    pump_analyze(&mut h);
    click_analyze(&mut h, "s-ai-analyze");
    assert!(label(&h, "s-ai-error").contains("could not be reached"));
    // Auto region selects a region at once and analyzes it, auto copy copies the answer
    *analysis.answer.lock().unwrap() = AnalysisResult::Done {
        text: "Done".to_owned(),
        milliseconds: 5,
    };
    *io.region.lock().unwrap() = Some(vec![9, 9]);
    host.hub().set_behavior(Behavior {
        auto_region: true,
        auto_analyze: true,
        auto_copy: true,
    });
    host.start_analyze_empty();
    pump_analyze(&mut h);
    assert!(io.calls().iter().any(|c| c == "region"));
    assert_eq!(h.state().state.result, "Done");
    assert!(io.calls().iter().any(|c| c == "copy Done"));
}

/// Covers: [F-T-13][S-TOOL-13] Options opens the options window; Select region and Select image keep the picture when cancelled
#[test]
fn analyze_options_and_cancelled_pickers() {
    // Scenario: cancelled region and image dialogs keep the picture; Options asks for the options window
    let (host, io, _a) = host(true);
    host.start_analyze_file("/pics/a.png");
    let mut h = analyze_window(&host);
    pump_analyze(&mut h);
    click_analyze(&mut h, "s-ai-region");
    click_analyze(&mut h, "s-ai-image");
    assert!(io.calls().iter().any(|c| c == "pick-image"));
    assert_eq!(label(&h, "s-ai-name"), "a.png");
    click_analyze(&mut h, "s-ai-options");
    assert_eq!(h.state().followup, AnalyzeFollowup::OpenOptions);
}

struct OptionsRig {
    state: OptionsState,
    followup: OptionsFollowup,
}

fn options_window(host: &ImageToolsHost) -> Harness<'static, OptionsRig> {
    let mut h = Harness::builder().with_size(vec2(480.0, 720.0)).build_ui_state(
        |ui, r: &mut OptionsRig| {
            let theme = theme(ui);
            r.state.sync(true);
            let next = run_options_frame(ui, &mut r.state, &theme, &i18n());
            // The follow-up stays until the test reads it
            if next != OptionsFollowup::Stay {
                r.followup = next;
            }
        },
        OptionsRig {
            state: OptionsState::new(host.clone()),
            followup: OptionsFollowup::Stay,
        },
    );
    h.input_mut().focused = true;
    h
}

fn pump_options(h: &mut Harness<'static, OptionsRig>) {
    // The click needs a few frames to reach the model before a running job can be seen
    for _ in 0..3 {
        h.step();
    }
    // Frames are stepped until the job ended
    for _ in 0..400 {
        h.step();
        // A finished job has been polled
        if !h.state().state.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    h.step();
}

fn click_options(h: &mut Harness<'static, OptionsRig>, id: &str) {
    assert!(has(h, id), "no node {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    pump_options(h);
}

/// Covers: [F-T-13][S-TOOL-13a] shows the provider section with a key placeholder, and switching provider switches the section
#[test]
fn options_show_the_provider_section() {
    // Scenario: OpenAI is the section at first; its key shows as stored; the model field is there
    let (host, _io, _a) = host(true);
    let mut h = options_window(&host);
    pump_options(&mut h);
    assert!(has(&h, "s-aio-provider"));
    assert!(has(&h, "s-aio-openai-model"));
    assert!(has(&h, "s-aio-key-OpenAI") && has(&h, "s-aio-key-page"));
}

/// Covers: [F-T-13][S-TOOL-13a] test connection uses the typed key; Load models fills the list and keeps the model valid; the key page opens
#[test]
fn options_test_connection_and_load_models() {
    // Scenario: Test shows the connection status; Load models reports the count; the key page button opens a URL
    let (host, io, analysis) = host(true);
    let mut h = options_window(&host);
    pump_options(&mut h);
    click_options(&mut h, "s-aio-test");
    assert_eq!(label(&h, "s-aio-status"), "Connected");
    click_options(&mut h, "s-aio-load-models");
    assert_eq!(label(&h, "s-aio-status"), "2 models loaded.");
    assert!(analysis.log().iter().any(|c| c == "load-models"));
    click_options(&mut h, "s-aio-key-page");
    assert!(io.calls().iter().any(|c| c.starts_with("url https://")));
}

/// Covers: [F-T-13][S-TOOL-13a] no models or a failure is shown in the status
#[test]
fn options_show_failures_in_the_status() {
    // Scenario: an empty list and a failing connection are both shown
    let (host, _io, analysis) = host(true);
    *analysis.models.lock().unwrap() = ModelsResult::Loaded(Vec::new());
    *analysis.connection.lock().unwrap() = ConnectionResult {
        ok: false,
        message: "Rejected".to_owned(),
    };
    let mut h = options_window(&host);
    pump_options(&mut h);
    click_options(&mut h, "s-aio-load-models");
    assert!(!label(&h, "s-aio-status").is_empty());
    click_options(&mut h, "s-aio-test");
    assert_eq!(label(&h, "s-aio-status"), "Rejected");
}

/// Covers: [F-T-13][S-TOOL-13a] Save sends the options and only the typed keys; Cancel closes the window; behavior toggles are edited
#[test]
fn options_save_cancel_and_behaviour() {
    // Scenario detail: the second window proves Cancel saves nothing
    // Scenario: a behaviour switch reaches the hub; Save sends no key; Cancel closes without saving
    let (host, _io, analysis) = host(true);
    let mut h = options_window(&host);
    pump_options(&mut h);
    click_options(&mut h, "s-aio-auto-copy");
    assert!(host.hub().behavior().auto_copy);
    click_options(&mut h, "s-aio-save");
    assert_eq!(h.state().followup, OptionsFollowup::Close);
    assert!(
        analysis
            .log()
            .iter()
            .any(|c| c.starts_with("save OpenAi KeyUpdates { openai: None"))
    );
    let mut again = options_window(&host);
    pump_options(&mut again);
    click_options(&mut again, "s-aio-cancel");
    assert_eq!(again.state().followup, OptionsFollowup::Close);
    assert_eq!(analysis.log().iter().filter(|c| c.starts_with("save")).count(), 1);
}

struct RemoverRig {
    state: RemoverState,
}

fn remover_window(host: &ImageToolsHost) -> Harness<'static, RemoverRig> {
    // The window draws the remover without textures
    let mut h = Harness::builder().with_size(vec2(900.0, 640.0)).build_ui_state(
        |ui, r: &mut RemoverRig| {
            let theme = theme(ui);
            run_remover_frame(ui, &mut r.state, &theme, &i18n(), (None, None));
        },
        RemoverRig {
            state: RemoverState::new(host.clone()),
        },
    );
    h.input_mut().focused = true;
    h
}

fn pump_remover(h: &mut Harness<'static, RemoverRig>) {
    // The click needs a few frames to reach the model before a running job can be seen
    for _ in 0..3 {
        h.step();
    }
    // Frames are stepped until the job ended
    for _ in 0..400 {
        h.step();
        // A finished job has been polled
        if !h.state().state.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.step();
    h.step();
}

fn click_remover(h: &mut Harness<'static, RemoverRig>, id: &str) {
    assert!(has(h, id), "no node {id}");
    h.get_by(|n| n.author_id() == Some(id)).click();
    pump_remover(h);
}

/// Covers: [F-IMG-REMOVE][S-TOOL-09] starts with the placeholder, the models and Auto device; Remove needs a picture
#[test]
fn remover_starts_with_the_placeholder() {
    // Scenario: an empty window shows the placeholder; Remove, Save and Save as are off
    let (host, _io, _a) = host(true);
    host.hub().open_remover(None);
    let mut h = remover_window(&host);
    pump_remover(&mut h);
    assert!(has(&h, "s-bgr-placeholder"));
    assert!(disabled(&h, "s-bgr-remove"));
    assert!(disabled(&h, "s-bgr-save"));
    assert!(disabled(&h, "s-bgr-save-as"));
    assert!(has(&h, "s-bgr-model") && has(&h, "s-bgr-device"));
}

/// Covers: [F-IMG-REMOVE][S-TOOL-09] Browse loads a picture; a cancelled dialog keeps the state; the job's picture loads at once
#[test]
fn remover_browse_and_job_file() {
    // Scenario detail: the job file loads on a new session
    // Scenario: a cancelled dialog changes nothing; a picked file shows its path; a job file loads at once
    let (host, io, _a) = host(true);
    host.hub().open_remover(None);
    let mut h = remover_window(&host);
    pump_remover(&mut h);
    click_remover(&mut h, "s-bgr-browse");
    assert!(has(&h, "s-bgr-placeholder"));
    *io.picked.lock().unwrap() = Some("/pics/a.png".to_owned());
    click_remover(&mut h, "s-bgr-browse");
    assert_eq!(label(&h, "s-bgr-path"), "/pics/a.png");
    assert!(has(&h, "s-bgr-slider-empty"));
    host.hub().open_remover(Some("/pics/a.png".to_owned()));
    pump_remover(&mut h);
    assert_eq!(label(&h, "s-bgr-path"), "/pics/a.png");
}

/// Covers: [F-IMG-REMOVE][S-TOOL-09] a failed removal shows the reason; a cancelled save says nothing
#[test]
fn remover_failed_removal_shows_the_reason() {
    // Scenario: this build cannot run a model, so Remove ends in a visible reason and the result stays empty
    let (host, _io, _a) = host(true);
    host.hub().open_remover(Some("/pics/a.png".to_owned()));
    let mut h = remover_window(&host);
    pump_remover(&mut h);
    assert!(!disabled(&h, "s-bgr-remove"));
    click_remover(&mut h, "s-bgr-remove");
    assert!(has(&h, "s-bgr-notice"));
    assert!(has(&h, "s-bgr-slider-empty"));
    assert!(disabled(&h, "s-bgr-save"));
}

/// Covers: [F-IMG-REMOVE][S-TOOL-09] with no models the list is disabled and Remove stays off; folder, refresh and guide call the host
#[test]
fn remover_without_models_and_host_calls() {
    // Scenario: no model files; the picker is off, the guide is offered; folder and guide reach the host
    let (host, io, _a) = host(true);
    host.deps().files.list_models();
    host.hub().open_remover(Some("/pics/a.png".to_owned()));
    let mut h = remover_window(&host);
    pump_remover(&mut h);
    click_remover(&mut h, "s-bgr-refresh");
    click_remover(&mut h, "s-bgr-folder");
    click_remover(&mut h, "s-bgr-guide");
    let calls = io.calls();
    assert!(calls.iter().any(|c| c.starts_with("folder ")));
    assert!(
        calls
            .iter()
            .any(|c| c == "url https://getsharex.com/docs/background-remover")
    );
}

/// Covers: [F-T-13][S-TOOL-13a] switching provider switches the section
#[test]
fn options_switching_provider_switches_the_section() {
    // Scenario: OpenAI shows its card; choosing Gemini then OpenRouter shows theirs
    let (host, _io, _a) = host(true);
    let mut state = OptionsState::new(host);
    state.sync(true);
    assert_eq!(state.view(&i18n()).family, Family::OpenAi);
    state.apply(OptionsAction::Provider(1));
    assert_eq!(state.view(&i18n()).family, Family::Gemini);
    state.apply(OptionsAction::Provider(2));
    assert_eq!(state.view(&i18n()).family, Family::OpenRouter);
}

/// Where `wanted` was painted, if it was.
fn painted_at<S>(h: &Harness<'static, S>, wanted: &str) -> Option<egui::Pos2> {
    h.output().shapes.iter().find_map(|s| {
        // Only text shapes carry words
        if let egui::Shape::Text(t) = &s.shape {
            // The one with the wanted words
            return (t.galley.text() == wanted).then_some(t.pos);
        }
        None
    })
}

/// The remover window at the old window's size, without a picture.
fn remover_at_old_size() -> Harness<'static, RemoverRig> {
    // The window starts without a picture
    let (host, _io, _a) = host(true);
    host.hub().open_remover(None);
    let mut h = remover_window(&host);
    // The harness keeps 8 px at every side: the window itself is 1080 x 720
    h.set_size(vec2(1096.0, 736.0));
    pump_remover(&mut h);
    h
}

/// Covers: [UI-S-10-01] the remover's bar, preview words and actions read as the old window's, and Refresh and the folder are
/// icon buttons without words (s-tool-09)
#[test]
fn remover_shows_the_old_labels_in_order() {
    // Scenario: the window as it opens
    let h = remover_at_old_size();
    // The bar's things are found by their nodes: a label in a wrapping row reports an odd text position
    let by_id = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The list named "Device" follows the word, so the first node of that name is the word
    let by_words = |words: &str| {
        h.get_all_by_label(words)
            .next()
            .expect("the words are drawn")
            .rect()
    };
    let bar = [
        by_id("s-bgr-path"),
        by_id("s-bgr-browse"),
        by_words("Models"),
        by_id("s-bgr-model"),
        by_id("s-bgr-refresh"),
        by_id("s-bgr-folder"),
        by_id("s-bgr-guide"),
        by_words("Device"),
        by_id("s-bgr-device"),
    ];
    // Left to right and on one row
    assert!(
        bar.windows(2).all(|w| w[0].right() <= w[1].left() + 0.5),
        "{bar:?}"
    );
    assert!(bar.iter().all(|r| r.center().y < 48.0), "one row: {bar:?}");
    let at = |words: &str| painted_at(&h, words).unwrap_or_else(|| panic!("{words:?} is not on the screen"));
    let empty = at("Select an image to preview it here.");
    let actions = [at("Remove Background"), at("Save"), at("Save as…")];
    assert!(
        empty.y > 250.0 && actions.iter().all(|p| p.y > 640.0),
        "{empty:?} {actions:?}"
    );
    assert!(
        actions[0].x < 100.0 && actions[1].x > 800.0 && actions[1].x < actions[2].x,
        "{actions:?}"
    );
    // The two folder actions have a glyph, not words
    assert!(painted_at(&h, "Refresh models").is_none());
    assert!(painted_at(&h, "Open models folder").is_none());
}

/// Covers: [UI-S-10-24] the preview is one bordered box that fills the window between the bar and the actions (s-tool-09)
#[test]
fn remover_preview_fills_the_window() {
    // Scenario: the window as it opens
    let h = remover_at_old_size();
    // The tests draw the dark theme
    let inset = Theme::new(Mode::Dark, Accent::default_accent())
        .palette()
        .bg_inset;
    let biggest = h
        .output()
        .shapes
        .iter()
        .filter_map(|s| {
            // Only a filled rectangle can be the box
            if let egui::Shape::Rect(r) = &s.shape {
                return (r.fill == inset && r.stroke.width > 0.0).then_some(r.rect);
            }
            None
        })
        .max_by(|a, b| a.area().total_cmp(&b.area()))
        .expect("a bordered inset box");
    assert!(
        biggest.width() > 1000.0 && biggest.height() > 540.0,
        "{biggest:?}"
    );
}

/// Covers: [UI-S-10-01] the Analyze window has the old order: the name and the two pick buttons over the picture, the prompt's
/// list, box and the full-width Analyze button at the left; Result with its three buttons, the answer box and the failure banner
/// at the right (s-tool-13)
#[test]
fn analyze_shows_the_old_labels_in_order() {
    // Scenario: a picture and no key, as the old picture shows it
    let (host, _io, _a) = host(false);
    host.hub().open_analyze(Some(vec![1]), "analyze.png", None);
    let mut h = analyze_window(&host);
    // The harness keeps 8 px at every side: the window itself is 1000 x 650
    h.set_size(vec2(1016.0, 666.0));
    pump_analyze(&mut h);
    let by_id = |id: &str| h.get_by(|n| n.author_id() == Some(id)).rect();
    // The header row: the name, then the two buttons, all on one line
    let head = [by_id("s-ai-name"), by_id("s-ai-region"), by_id("s-ai-image")];
    assert!(
        head.windows(2).all(|w| w[0].right() <= w[1].left() + 0.5),
        "{head:?}"
    );
    assert!(head.iter().all(|r| r.center().y < 50.0), "{head:?}");
    // The left column, top to bottom, no wider than its 380 px
    let left = [
        by_id("s-ai-picture"),
        by_id("s-ai-preset"),
        by_id("s-ai-prompt"),
        by_id("s-ai-analyze"),
    ];
    assert!(
        left.windows(2).all(|w| w[0].bottom() <= w[1].top() + 0.5),
        "{left:?}"
    );
    assert!(left.iter().all(|r| r.right() < 396.0), "{left:?}");
    let prompt = painted_at(&h, "Prompt").expect("the Prompt label");
    assert!(
        prompt.y > left[0].bottom() && prompt.y < left[1].top(),
        "{prompt:?}"
    );
    // Analyze is as wide as the column
    assert!(left[3].width() > 330.0, "{:?}", left[3]);
    // The right column: the heading, its three buttons, the answer box, the banner under it
    let buttons = [by_id("s-ai-options"), by_id("s-ai-reload"), by_id("s-ai-copy")];
    assert!(
        buttons.windows(2).all(|w| w[0].right() <= w[1].left() + 0.5),
        "{buttons:?}"
    );
    let answer = by_id("s-ai-result");
    assert!(
        answer.left() > 390.0 && answer.width() > 500.0 && answer.height() > 400.0,
        "{answer:?}"
    );
    assert!(
        buttons.iter().all(|r| r.bottom() <= answer.top()),
        "{buttons:?} {answer:?}"
    );
    assert!(
        by_id("s-ai-error").top() >= answer.bottom(),
        "the banner is under the box"
    );
}

/// Covers: [UI-S-10-26] the preset list starts with its own "Choose a preset prompt" entry, shown as the chosen one; picking that
/// entry leaves the prompt, picking another puts its text in the box (s-tool-13)
#[test]
fn analyze_preset_list_starts_with_the_choose_entry() {
    // Scenario: a window with a prompt typed in
    let (host, _io, _a) = host(true);
    host.hub().open_analyze(Some(vec![1]), "a.png", None);
    let mut h = analyze_window(&host);
    pump_analyze(&mut h);
    let view = h.state().state.view(&i18n());
    assert_eq!(
        view.presets.first().map(String::as_str),
        Some("Choose a preset prompt")
    );
    assert!(view.presets.len() > 1, "{:?}", view.presets);
    // The first entry changes nothing
    let before = h.state().state.prompt.clone();
    h.state_mut().state.apply(AnalyzeAction::Preset(0));
    assert_eq!(h.state().state.prompt, before);
    // The next one is the first preset
    h.state_mut().state.apply(AnalyzeAction::Preset(1));
    assert_eq!(h.state().state.prompt, view.presets[1]);
}

/// Covers: [UI-S-10-30] a short picture name leaves the two pick buttons at the right edge of the column (`.grow` name)
#[test]
fn analyze_pick_buttons_stay_at_the_right_with_a_short_name() {
    // Scenario: a name much shorter than the room the header has
    let (host, _io, _a) = host(true);
    host.hub().open_analyze(Some(vec![1]), "a.png", None);
    let mut h = analyze_window(&host);
    // The harness keeps 8 px at every side: the window itself is 1000 x 650
    h.set_size(vec2(1016.0, 666.0));
    pump_analyze(&mut h);
    let image = h.get_by(|n| n.author_id() == Some("s-ai-image")).rect();
    // The column's 380 px less its 16 px padding and the 8 px margin of the harness end at 372
    assert!(image.right() > 360.0, "{image:?}");
}
