//! The optional features of the catalog: OS integration and the image tools join the kernel only when a root passes them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::config;
use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_catalog::{OptionalFeatures, all, all_with};
use sx_contracts::origin::Origin;
use sx_feature_integration::macos::macos_env;
use sx_feature_integration::{IntegrationService, Os, create_os_adapters};
use sx_feature_tools_image::ToolsImageDeps;
use sx_feature_tools_image::analyze_host::Analysis;
use sx_feature_tools_image::models::ModelDownloader;
use sx_feature_tools_image::remover::{ModelFile, RemoveProcess, RemoverFiles, RemoverOptions, RemoverStore};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_tools_data::analyze_image::{
    AiOptions, AnalysisOptionsView, AnalysisResult, Clock, KeyPresence, KeyUpdates,
};

/// An empty Models folder.
struct Files;

impl RemoverFiles for Files {
    fn models_folder(&self) -> Option<String> {
        Some("/test/ShareX/Models".to_owned())
    }
    fn list_models(&self) -> Vec<ModelFile> {
        Vec::new()
    }
    fn read(&self, _path: &str) -> Result<Vec<u8>, String> {
        Err("none".to_owned())
    }
    fn write(&self, _path: &str, _bytes: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

/// A model run that is never reached.
struct Idle;

impl RemoveProcess for Idle {
    fn process(&self, _i: &[u8], _m: &str, _d: &str) -> Result<(Vec<u8>, String), String> {
        Err("idle".to_owned())
    }
}

/// Options in memory.
struct Options(Mutex<RemoverOptions>);

impl RemoverStore for Options {
    fn get(&self) -> RemoverOptions {
        self.0.lock().unwrap().clone()
    }
    fn set(&self, options: RemoverOptions) {
        *self.0.lock().unwrap() = options;
    }
}

/// A clock at zero.
struct Zero;

impl Clock for Zero {
    fn now(&self) -> i64 {
        0
    }
}

/// An analysis without keys.
struct NoKeys;

impl Analysis for NoKeys {
    fn view(&self) -> AnalysisOptionsView {
        AnalysisOptionsView {
            options: AiOptions::default(),
            keys: KeyPresence {
                openai: false,
                gemini: false,
                openrouter: false,
            },
        }
    }
    fn save(&self, _o: AiOptions, _k: &KeyUpdates) -> AnalysisOptionsView {
        self.view()
    }
    fn set_prompt(&self, _p: &str) {}
    fn analyze(&self, _i: &[u8], _p: &str) -> AnalysisResult {
        AnalysisResult::Failed {
            message: "no key".to_owned(),
        }
    }
}

/// Covers: [F-INT-06] [F-IMG-REMOVE]
#[test]
fn the_optional_features_register_their_commands_only_when_passed() {
    // Scenario: the plain catalog, then the catalog with both optional features on the fakes.
    let p = fake_platform();
    let (builder, _) = all(KernelBuilder::new(), &p, config(&p));
    let mut plain = TestKernel::with(builder).platform(p).start().unwrap();
    assert!(
        plain
            .dispatch_as(Origin::Ui, "integration.list", json!({}))
            .is_err()
    );
    assert!(
        plain
            .dispatch_as(Origin::Ui, "tools_image.remover.state", json!({}))
            .is_err()
    );

    let p = fake_platform();
    let env = macos_env("/Users/t", "/Apps/sharex", "/Apps/host", Arc::clone(&p.fs));
    let optional = OptionalFeatures {
        integration: Some(IntegrationService::new(Os::Macos, create_os_adapters(&env))),
        tools_image: Some(ToolsImageDeps {
            files: Arc::new(Files),
            process: Arc::new(Idle),
            store: Arc::new(Options(Mutex::new(RemoverOptions {
                selected_model_file_name: String::new(),
                selected_device: "Auto".to_owned(),
            }))),
            clock: Arc::new(Zero),
            analysis: Arc::new(NoKeys),
            downloader: ModelDownloader::new(Arc::clone(&p.http), Arc::clone(&p.fs)),
            manifest: Vec::new(),
        }),
        image_host: None,
        ocr: None,
        screen_host: None,
        recording_host: None,
        ..OptionalFeatures::default()
    };
    let (builder, _) = all_with(KernelBuilder::new(), &p, config(&p), optional);
    let mut full = TestKernel::with(builder).platform(p).start().unwrap();
    // macOS offers the login item and the two browsers, nothing else.
    let list = full
        .dispatch_as(Origin::Ui, "integration.list", json!({}))
        .unwrap()
        .output;
    let ids: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["startup", "chrome", "firefox"]);
    // The remover reports an empty Models folder and highlights the guide.
    let state = full
        .dispatch_as(Origin::Ui, "tools_image.remover.state", json!({}))
        .unwrap()
        .output;
    assert_eq!(state["guideHighlighted"], true);
    assert!(state["models"].as_array().unwrap().is_empty());
}
