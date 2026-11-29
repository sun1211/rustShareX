//! The tools-image kernel feature: the remover, the model download and the analyze commands through the kernel.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use sx_contracts::origin::Origin;
use sx_feature_tools_image::analyze_host::Analysis;
use sx_feature_tools_image::models::{ModelDownloader, ModelManifestEntry};
use sx_feature_tools_image::remover::{ModelFile, RemoveProcess, RemoverFiles, RemoverOptions, RemoverStore};
use sx_feature_tools_image::{ToolsImage, ToolsImageDeps};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use sx_platform::error::PlatformResult;
use sx_platform::fake::MemoryFileSystem;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest, HttpResponse};
use sx_tools_data::analyze_image::{
    AiOptions, AnalysisOptionsView, AnalysisResult, Clock, KeyPresence, KeyUpdates,
};

/// Memory files for the remover: one model, one picture, and what Save wrote.
#[derive(Default)]
struct Files {
    written: Mutex<Vec<(String, Vec<u8>)>>,
}

impl RemoverFiles for Files {
    fn models_folder(&self) -> Option<String> {
        Some("/p/Models".to_owned())
    }
    fn list_models(&self) -> Vec<ModelFile> {
        vec![ModelFile {
            name: "u2net.onnx".to_owned(),
            size: 4,
            is_dir: false,
        }]
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        // Only the one picture exists.
        if path == "/pics/a.jpg" {
            Ok(vec![1, 2, 3])
        } else {
            Err("missing".to_owned())
        }
    }
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.written
            .lock()
            .unwrap()
            .push((path.to_owned(), bytes.to_vec()));
        Ok(())
    }
}

/// A model run that answers a fixed PNG.
struct Process;

impl RemoveProcess for Process {
    fn process(&self, _image: &[u8], _model: &str, _device: &str) -> Result<(Vec<u8>, String), String> {
        Ok((vec![9, 9], "CPU".to_owned()))
    }
}

/// Options in memory.
struct Store(Mutex<RemoverOptions>);

impl RemoverStore for Store {
    fn get(&self) -> RemoverOptions {
        self.0.lock().unwrap().clone()
    }
    fn set(&self, options: RemoverOptions) {
        *self.0.lock().unwrap() = options;
    }
}

/// A clock that advances 5 ms per read.
struct Tick(Mutex<i64>);

impl Clock for Tick {
    fn now(&self) -> i64 {
        let mut t = self.0.lock().unwrap();
        *t += 5;
        *t
    }
}

/// An analysis that answers a fixed text.
struct Ai;

impl Analysis for Ai {
    fn view(&self) -> AnalysisOptionsView {
        AnalysisOptionsView {
            options: AiOptions::default(),
            keys: KeyPresence {
                openai: true,
                gemini: false,
                openrouter: false,
            },
        }
    }
    fn save(&self, options: AiOptions, keys: &KeyUpdates) -> AnalysisOptionsView {
        // Echoes what arrived so the test sees the mapping
        AnalysisOptionsView {
            options,
            keys: KeyPresence {
                openai: keys.openai.is_some(),
                gemini: keys.gemini.is_some(),
                openrouter: keys.openrouter.is_some(),
            },
        }
    }
    fn set_prompt(&self, _prompt: &str) {}
    fn analyze(&self, _image: &[u8], prompt: &str) -> AnalysisResult {
        AnalysisResult::Done {
            text: format!("saw: {prompt}"),
            milliseconds: 7,
        }
    }
}

/// A client that serves one fixed body for any URL, reports progress, and can hold until the user stops it.
struct Http {
    body: Vec<u8>,
    hold: bool,
}

impl HttpClient for Http {
    fn request(&self, _r: &HttpRequest, o: &HttpOptions<'_>) -> PlatformResult<HttpResponse> {
        // A held download waits for the stop, like a slow transfer
        if self.hold {
            // Bounded so a broken stop cannot hang the test
            for _ in 0..5000 {
                // The stop ends the transfer
                if o.cancel.is_some_and(|c| c.is_cancelled()) {
                    return Err(sx_platform::error::PlatformError::Cancelled);
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        // Two progress steps: half, then all
        if let Some(progress) = o.on_download_progress {
            let total = self.body.len() as u64;
            progress(total / 2, Some(total));
            progress(total, Some(total));
        }
        Ok(HttpResponse {
            status: 200,
            body: self.body.clone(),
            ..HttpResponse::default()
        })
    }
}

/// The model body the fake client serves, and a checksum that is not its own.
const BODY: &[u8] = b"model-bytes";
const BODY_SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// The feature over the fakes above.
fn feature(files: Arc<Files>, sha: &str) -> ToolsImage {
    feature_holding(files, sha, false)
}

/// The feature whose download client may hold until stopped.
fn feature_holding(files: Arc<Files>, sha: &str, hold: bool) -> ToolsImage {
    let memory = MemoryFileSystem::new();
    ToolsImage::new(ToolsImageDeps {
        files,
        process: Arc::new(Process),
        store: Arc::new(Store(Mutex::new(RemoverOptions {
            selected_model_file_name: String::new(),
            selected_device: "Auto".to_owned(),
        }))),
        clock: Arc::new(Tick(Mutex::new(0))),
        analysis: Arc::new(Ai),
        downloader: ModelDownloader::new(
            Arc::new(Http {
                body: BODY.to_vec(),
                hold,
            }),
            Arc::new(memory),
        ),
        manifest: vec![ModelManifestEntry {
            id: "u2net".to_owned(),
            file_name: "u2net-new.onnx".to_owned(),
            url: "https://example.com/u2net.onnx".to_owned(),
            sha256: sha.to_owned(),
            size: BODY.len() as u64,
            license: "Apache-2.0".to_owned(),
        }],
    })
}

/// A started kernel with the feature.
fn kernel(files: Arc<Files>, sha: &str) -> TestKernel {
    let p = fake_platform();
    TestKernel::with(KernelBuilder::new().add(feature(files, sha)))
        .platform(p)
        .start()
        .unwrap()
}

/// Runs a command as the UI.
fn ui(k: &mut TestKernel, id: &str, params: Value) -> Result<Value, sx_kernel::CommandError> {
    k.dispatch_as(Origin::Ui, id, params).map(|d| d.output)
}

/// Covers: [F-IMG-REMOVE]
#[test]
fn the_remover_lists_removes_and_saves_through_commands() {
    // Scenario: one model in the folder; remove, then save over the source and as a new file.
    let files = Arc::new(Files::default());
    let mut k = kernel(Arc::clone(&files), BODY_SHA);
    let state = ui(&mut k, "tools_image.remover.state", json!({})).unwrap();
    assert_eq!(state["models"][0]["fileName"], "u2net.onnx");
    assert_eq!(state["selectedModelFileName"], "u2net.onnx");
    // Saving before any removal has nothing to write.
    assert!(ui(&mut k, "tools_image.remover.save", json!({"path": "/o/out.png"})).is_err());
    let done = ui(
        &mut k,
        "tools_image.remover.remove",
        json!({"imagePath": "/pics/a.jpg", "modelFileName": "u2net.onnx", "device": "Auto"}),
    )
    .unwrap();
    assert_eq!(done["ok"], true);
    assert_eq!(done["executionDevice"], "CPU");
    assert_eq!(done["milliseconds"], 5);
    // A PNG source is overwritten; another format needs a path.
    let saved = ui(&mut k, "tools_image.remover.save", json!({"path": "/o/out.png"})).unwrap();
    assert_eq!(saved, json!("/o/out.png"));
    assert_eq!(
        files.written.lock().unwrap()[0],
        ("/o/out.png".to_owned(), vec![9, 9])
    );
    assert!(
        ui(
            &mut k,
            "tools_image.remover.save",
            json!({"sourcePath": "/pics/a.jpg"})
        )
        .is_err()
    );
    ui(
        &mut k,
        "tools_image.remover.save",
        json!({"sourcePath": "/pics/a.png"}),
    )
    .unwrap();
    assert_eq!(files.written.lock().unwrap()[1].0, "/pics/a.png");
    // A missing picture is a message, not a crash, and keeps the earlier result.
    let missing = ui(
        &mut k,
        "tools_image.remover.remove",
        json!({"imagePath": "/none.jpg", "modelFileName": "u2net.onnx", "device": "CPU"}),
    )
    .unwrap();
    assert_eq!(missing["ok"], false);
}

/// Covers: [F-IMG-REMOVE-DL] [F-IMG-ANALYZE]
#[test]
fn the_model_download_and_the_analysis_run_through_commands() {
    // Scenario: the manifest lists one model; the fixed body matches or does not match its checksum.
    let sha = {
        use sha2::{Digest, Sha256};
        Sha256::digest(BODY)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let mut k = kernel(Arc::new(Files::default()), &sha);
    let manifest = ui(&mut k, "tools_image.models.manifest", json!({})).unwrap();
    assert_eq!(manifest[0]["id"], "u2net");
    let got = ui(&mut k, "tools_image.models.download", json!({"id": "u2net"})).unwrap();
    // Starting answers at once; the job then finishes and the status shows the stored model.
    assert_eq!(got["id"], "u2net");
    k.settle().unwrap();
    let status = ui(&mut k, "tools_image.models.download_status", json!({})).unwrap();
    assert_eq!(status["state"], "done");
    assert!(Path::new(status["path"].as_str().unwrap()).ends_with("u2net-new.onnx"));
    // Progress reached the full size.
    assert_eq!(status["received"], BODY.len());
    assert_eq!(status["total"], BODY.len());
    // An unknown id fails at once; a tampered body ends the job as a verification failure.
    assert!(ui(&mut k, "tools_image.models.download", json!({"id": "nope"})).is_err());
    let mut bad = kernel(Arc::new(Files::default()), BODY_SHA);
    ui(&mut bad, "tools_image.models.download", json!({"id": "u2net"})).unwrap();
    bad.settle().unwrap();
    let failed = ui(&mut bad, "tools_image.models.download_status", json!({})).unwrap();
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["key"], "tools-image-download-verify");
    // The analysis answers for a picture on disk and reports which keys exist, never their text.
    let keys = ui(&mut k, "tools_image.analyze.keys", json!({})).unwrap();
    assert_eq!(
        keys,
        json!({"openai": true, "gemini": false, "openrouter": false})
    );
    let run = ui(
        &mut k,
        "tools_image.analyze.run",
        json!({"path": "/pics/a.jpg", "prompt": "hi"}),
    )
    .unwrap();
    assert_eq!(run["text"], "saw: hi");
    let none = ui(
        &mut k,
        "tools_image.analyze.run",
        json!({"path": "/none.jpg", "prompt": "hi"}),
    )
    .unwrap();
    assert_eq!(none["ok"], false);
}

/// Covers: [F-IMG-REMOVE-DL]
#[test]
fn a_running_download_can_be_stopped_and_not_started_twice() {
    // Scenario: the transfer holds until stopped.
    let sha = BODY_SHA;
    let p = fake_platform();
    let mut k =
        TestKernel::with(KernelBuilder::new().add(feature_holding(Arc::new(Files::default()), sha, true)))
            .platform(p)
            .start()
            .unwrap();
    ui(&mut k, "tools_image.models.download", json!({"id": "u2net"})).unwrap();
    let running = ui(&mut k, "tools_image.models.download_status", json!({})).unwrap();
    assert_eq!(running["state"], "running");
    // A second start while one runs is refused.
    assert!(ui(&mut k, "tools_image.models.download", json!({"id": "u2net"})).is_err());
    // Stopping ends the job with a cancelled key.
    ui(&mut k, "tools_image.models.cancel_download", json!({})).unwrap();
    k.settle().unwrap();
    let stopped = ui(&mut k, "tools_image.models.download_status", json!({})).unwrap();
    assert_eq!(stopped["state"], "failed");
    assert_eq!(stopped["key"], "tools-image-download-cancelled");
}

/// Covers: [F-IMG-ANALYZE]
#[test]
fn the_analyze_options_are_viewed_saved_and_the_key_page_is_named() {
    // Scenario: the options window opens, saves a Gemini choice with a new key, and opens a key page.
    let mut k = kernel(Arc::new(Files::default()), BODY_SHA);
    let view = ui(&mut k, "tools_image.analyze.options", json!({})).unwrap();
    assert_eq!(view["options"]["provider"], "OpenAI");
    assert_eq!(view["options"]["openaiModel"], "gpt-5-mini");
    // Key presence only, never key text.
    assert_eq!(
        view["keys"],
        json!({"openai": true, "gemini": false, "openrouter": false})
    );
    // Plaintext keys of old settings never leave the feature.
    assert!(view["options"].get("openaiApiKey").is_none());
    let saved = ui(
        &mut k,
        "tools_image.analyze.save_options",
        json!({"options": {"provider": "Gemini", "openaiModel": "m", "openaiReasoningEffort": null, "openaiVerbosity": "",
            "geminiModel": "g", "openrouterModel": "r", "openaiCustomUrl": null, "input": "p"},
            "keys": {"gemini": "k-123"}}),
    )
    .unwrap();
    assert_eq!(saved["options"]["provider"], "Gemini");
    assert_eq!(saved["options"]["geminiModel"], "g");
    assert_eq!(
        saved["keys"],
        json!({"openai": false, "gemini": true, "openrouter": false})
    );
    // The key never comes back.
    assert!(!saved.to_string().contains("k-123"));
    // An unknown provider is refused; key pages are fixed addresses, unknown names get OpenAI's.
    assert!(
        ui(
            &mut k,
            "tools_image.analyze.save_options",
            json!({"options": {"provider": "Nope", "openaiModel": "", "openaiReasoningEffort": null, "openaiVerbosity": "",
                "geminiModel": "", "openrouterModel": "", "openaiCustomUrl": null, "input": ""}, "keys": {}}),
        )
        .is_err()
    );
    let page = ui(
        &mut k,
        "tools_image.analyze.key_page",
        json!({"provider": "Gemini"}),
    )
    .unwrap();
    assert_eq!(page, "https://aistudio.google.com/app/apikey");
    let other = ui(&mut k, "tools_image.analyze.key_page", json!({"provider": "x"})).unwrap();
    assert_eq!(other, "https://platform.openai.com/api-keys");
}

/// Covers: [F-IMG-REMOVE]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    let mut k = kernel(Arc::new(Files::default()), BODY_SHA);
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(report.internal_errors, 0);
}
