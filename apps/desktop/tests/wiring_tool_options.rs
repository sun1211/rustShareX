//! A tool's options live in the settings document and survive a restart (FR-40, v4/03 B-2).
//!
//! Spec (`$TS` = commit `6f1119d1`): the tools keep their options in the application settings (`ToolsSettings.*`,
//! `CaptureSettings.OCROptions`; `service-map.ts`): a tool reads them when it opens and every change is saved with the
//! settings, so the next start shows them again. The original keeps them in `Program.Settings` the same way.
//!
//! The tests run the real settings feature and the app's own composition (`compose` over an in-memory platform) with the
//! frame hooks of `Composed::tool_options`, as the app does: the tool is reached through the host the windows use.
//! Covers: [F-TOOL-12] [S-SET-01]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use sharex_desktop::app::FrameHook;
use sharex_desktop::compose::{Composed, VERSION, compose};
use sharex_desktop::video_host::{DesktopVideoHost, native_host};
use std::path::Path;
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_settings::SettingsDocs;
use sx_feature_tools_image::host::Behavior;
use sx_feature_tools_image::remover::RemoverOptions;
use sx_feature_tools_screen::screen_picker::ScreenPickerOptions;
use sx_feature_tools_video::ui::host::VideoHost;
use sx_kernel::Request;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakeInputHooks, FakePaths, MemoryFileSystem, MemorySecureStore};
use sx_platform::fs::FileSystem;
use sx_platform::input::MouseEvent;
use sx_tools_data::analyze_image::{AiOptions, AiProvider, KeyUpdates};
use sx_tools_data::indexer::{IndexerOutput, IndexerSettings};
use sx_tools_data::mouse_highlighter::{HighlighterOptions, StoredColor};
use sx_tools_data::ocr::{OcrOptions, ServiceLink};
use sx_tools_data::video::{ThumbnailLocation, VideoThumbnailOptions};

/// Where the settings document keeps the remover's options.
const REMOVER: &str = "DefaultTaskSettings.ToolsSettings.BackgroundRemoverOptions";
/// Where it keeps the indexer's options.
const INDEXER: &str = "DefaultTaskSettings.ToolsSettings.IndexerSettings";
/// Where it keeps the video thumbnailer's options.
const THUMBNAILS: &str = "DefaultTaskSettings.ToolsSettings.VideoThumbnailOptions";
/// Where it keeps the Analyze image options.
const ANALYZE: &str = "DefaultTaskSettings.ToolsSettings.AIOptions";
/// Where it keeps the OCR options.
const OCR: &str = "DefaultTaskSettings.CaptureSettings.OCROptions";

/// The app with the frame hooks of the tool options.
struct App {
    composed: Composed,
    hooks: Vec<FrameHook>,
    fs: MemoryFileSystem,
    /// The global mouse hook the highlighter listens to (the test moves the mouse through it).
    mouse: FakeInputHooks,
}

/// A fresh install whose settings are loaded.
fn started() -> App {
    started_from(true, None)
}

/// An install whose `ApplicationConfig.json` is `file` (a fresh one when `None`); the settings are loaded when `loaded`.
fn started_from(loaded: bool, file: Option<String>) -> App {
    let fs = MemoryFileSystem::new();
    // A file from an earlier run
    if let Some(text) = file {
        fs.write_atomic(Path::new("/p/ApplicationConfig.json"), text.as_bytes(), false)
            .expect("seed the settings file");
    }
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // A mouse hook that accepts a start and lets the test move the mouse
    let mouse = FakeInputHooks::new();
    platform.hooks = Arc::new(mouse.clone());
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    let composed = compose(platform, Path::new("/p"), &|_| None).expect("compose");
    let hooks = composed.tool_options.frame_hooks();
    let mut app = App {
        composed,
        hooks,
        fs,
        mouse,
    };
    // The settings are loaded at start-up
    if loaded {
        app.load();
    }
    app
}

impl App {
    /// The start-up load of the settings.
    fn load(&mut self) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load");
    }

    /// One frame of the app.
    fn frame(&mut self) {
        for hook in &mut self.hooks {
            hook(&mut self.composed.dispatcher);
        }
    }

    /// A setting of the application document, as the settings pages send it.
    fn set(&mut self, path: &str, value: Value) {
        self.composed
            .dispatcher
            .dispatch(Request::new("settings.set", Origin::Ui).params(json!({
                "section": "application", "path": path, "value": value,
            })))
            .unwrap_or_else(|e| panic!("set {path}: {e:?}"));
    }

    /// A member of the options object at `path` in the document, as plain JSON.
    fn member(&self, path: &str, name: &str) -> Value {
        let view = self.composed.dispatcher.view();
        let docs = view.get::<SettingsDocs>().expect("the settings documents");
        let text =
            sx_sharex_json::write_json(&docs.application, sx_sharex_json::WriteOptions::default()).unwrap();
        let plain: Value = serde_json::from_str(&text).unwrap();
        // The path is the object chain down to the options
        path.split('.').fold(plain, |node, key| node[key].clone())[name].clone()
    }

    /// The whole settings document as text (what is saved to the file).
    fn application_text(&self) -> String {
        let view = self.composed.dispatcher.view();
        let docs = view.get::<SettingsDocs>().expect("the settings documents");
        sx_sharex_json::write_json(&docs.application, sx_sharex_json::WriteOptions::default()).unwrap()
    }

    /// The remover's options as its window reads them.
    fn remover(&self) -> RemoverOptions {
        self.composed.image_tools.deps().store.get()
    }

    /// The remover's options as its window saves them.
    fn set_remover(&self, selected_model_file_name: &str, selected_device: &str) {
        self.composed.image_tools.deps().store.set(RemoverOptions {
            selected_model_file_name: selected_model_file_name.to_owned(),
            selected_device: selected_device.to_owned(),
        });
    }
}

/// A settings file of an earlier run: the version and the `ToolsSettings` / `CaptureSettings` objects given.
fn file(tools: &Value, capture: &Value) -> String {
    json!({
        "ApplicationVersion": VERSION,
        "DefaultTaskSettings": { "ToolsSettings": tools, "CaptureSettings": capture },
    })
    .to_string()
}

/// Covers: [F-TOOL-12] a choice saved in an earlier run reaches the remover (the next start shows it).
#[test]
fn the_remover_reads_the_saved_choice() {
    let saved = file(
        &json!({ "BackgroundRemoverOptions": { "SelectedDevice": "CPU", "SelectedModelFileName": "u2net.onnx" } }),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    assert_eq!(
        app.remover(),
        RemoverOptions {
            selected_model_file_name: "u2net.onnx".to_owned(),
            selected_device: "CPU".to_owned(),
        }
    );
}

/// Covers: [F-TOOL-12] a choice made in the remover is written to the document (so it is saved with the settings).
#[test]
fn a_choice_made_in_the_remover_is_written_to_the_document() {
    let mut app = started();
    app.frame();
    // The user picked a model and a device in the tool
    app.set_remover("birefnet.onnx", "GPU");
    app.frame();
    // The document holds both choices
    assert_eq!(
        app.member(REMOVER, "SelectedModelFileName"),
        json!("birefnet.onnx")
    );
    assert_eq!(app.member(REMOVER, "SelectedDevice"), json!("GPU"));
}

/// Covers: [F-TOOL-12] a choice made before the settings are loaded is kept and written once they are (nothing is lost at start-up).
#[test]
fn a_choice_made_before_the_settings_load_is_written_after() {
    let mut app = started_from(false, None);
    app.set_remover("early.onnx", "CPU");
    // No document yet: the frames neither fail nor lose the choice
    app.frame();
    app.frame();
    assert_eq!(app.remover().selected_model_file_name, "early.onnx");
    app.load();
    app.frame();
    assert_eq!(app.member(REMOVER, "SelectedModelFileName"), json!("early.onnx"));
    // And the loaded document did not overwrite the choice with its defaults
    assert_eq!(app.remover().selected_device, "CPU");
}

/// Covers: [F-TOOL-12] a member of the saved options the tool does not know stays in the document when the tool saves.
#[test]
fn a_member_the_tool_does_not_know_survives_a_save() {
    // A file a newer version wrote: the remover's members and one this version does not know
    let saved = file(
        &json!({ "BackgroundRemoverOptions": { "SelectedDevice": "GPU", "FromANewerVersion": 7 } }),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    // The saved device was read
    assert_eq!(app.remover().selected_device, "GPU");
    app.set_remover("m.onnx", "CPU");
    app.frame();
    assert_eq!(app.member(REMOVER, "FromANewerVersion"), json!(7));
    assert_eq!(app.member(REMOVER, "SelectedModelFileName"), json!("m.onnx"));
}

/// The OCR options the tests save: every member differs from the defaults.
fn other_ocr() -> OcrOptions {
    OcrOptions {
        language: "vi".to_owned(),
        scale_factor: 3.5,
        single_line: true,
        silent: true,
        auto_copy: true,
        service_links: vec![ServiceLink {
            name: "Mine".to_owned(),
            url: "https://example.test/?q={0}".to_owned(),
        }],
        close_window_after_opening_service_link: true,
        selected_service_link: 0,
    }
}

/// Covers: [F-TOOL-12] [S-TOOL-10] the OCR options saved in an earlier run reach the OCR tool.
#[test]
fn the_ocr_tool_reads_the_saved_options() {
    let saved = file(
        &json!({}),
        &json!({ "OCROptions": {
            "Language": "vi", "ScaleFactor": 3.5, "SingleLine": true, "Silent": true, "AutoCopy": true,
            "ServiceLinks": [{ "Name": "Mine", "Url": "https://example.test/?q={0}" }],
            "CloseWindowAfterOpeningServiceLink": true, "SelectedServiceLink": 0,
        }}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    assert_eq!(app.composed.ocr.io().options(), other_ocr());
}

/// Covers: [F-TOOL-12] [S-TOOL-10] an OCR window edit is written to the document member by member, links as `Name` / `Url`.
#[test]
fn an_ocr_window_edit_is_written_to_the_document() {
    let mut app = started();
    app.frame();
    app.composed.ocr.io().set_options(other_ocr());
    app.frame();
    // Every member reached the document under the settings file's own key
    assert_eq!(app.member(OCR, "Language"), json!("vi"));
    assert_eq!(app.member(OCR, "ScaleFactor"), json!(3.5));
    assert_eq!(app.member(OCR, "SingleLine"), json!(true));
    assert_eq!(app.member(OCR, "Silent"), json!(true));
    assert_eq!(app.member(OCR, "AutoCopy"), json!(true));
    assert_eq!(app.member(OCR, "CloseWindowAfterOpeningServiceLink"), json!(true));
    assert_eq!(
        app.member(OCR, "ServiceLinks"),
        json!([{ "Name": "Mine", "Url": "https://example.test/?q={0}" }])
    );
}

/// Covers: [F-TOOL-12] [S-TOOL-10] the options a task starts the tool with are used for that run but are not written over the saved ones.
#[test]
fn the_options_a_task_seeds_are_not_saved_over_the_default() {
    let mut app = started();
    app.frame();
    app.composed.ocr.io().set_options(other_ocr());
    app.frame();
    // A workflow whose own settings ask for another language starts the tool
    app.composed
        .ocr
        .io()
        .apply_task_settings(&json!({ "captureSettings": { "ocrOptions": { "language": "de" } } }));
    app.frame();
    app.frame();
    // The tool uses the task's language and keeps the rest
    assert_eq!(app.composed.ocr.io().options().language, "de");
    assert_eq!(app.composed.ocr.io().options().scale_factor, 3.5);
    // The saved default is untouched
    assert_eq!(app.member(OCR, "Language"), json!("vi"));
}

/// The indexer options the tests save: every member differs from the defaults.
fn other_indexer() -> IndexerSettings {
    IndexerSettings {
        output: IndexerOutput::Txt,
        skip_hidden_folders: false,
        skip_hidden_files: false,
        skip_files: true,
        max_depth_level: 3,
        show_size_info: false,
        add_footer: false,
        indentation_text: "--".to_owned(),
        add_empty_line_after_folders: true,
        use_custom_css_file: true,
        display_path: true,
        display_path_limited: true,
        custom_css_file_path: "/css/mine.css".to_owned(),
        use_attribute: false,
        create_parseable_json: false,
    }
}

/// Covers: [F-TOOL-12] [S-TOOL-21] the indexer options saved in an earlier run reach the indexer.
#[test]
fn the_indexer_reads_the_saved_options() {
    let saved = file(
        &json!({ "IndexerSettings": {
            "Output": "Txt", "SkipHiddenFolders": false, "SkipHiddenFiles": false, "SkipFiles": true, "MaxDepthLevel": 3,
            "ShowSizeInfo": false, "AddFooter": false, "IndentationText": "--", "AddEmptyLineAfterFolders": true,
            "UseCustomCSSFile": true, "DisplayPath": true, "DisplayPathLimited": true, "CustomCSSFilePath": "/css/mine.css",
            "UseAttribute": false, "CreateParseableJson": false,
        }}),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    assert_eq!(app.composed.data_tools.indexer().settings(), other_indexer());
}

/// Covers: [F-TOOL-12] [S-TOOL-21] an indexer window edit is written to the document under the settings file's own keys.
#[test]
fn an_indexer_edit_is_written_to_the_document() {
    let mut app = started();
    app.frame();
    app.composed.data_tools.indexer().save_settings(other_indexer());
    app.frame();
    // The output is written by name, the numbers and switches by their keys
    assert_eq!(app.member(INDEXER, "Output"), json!("Txt"));
    assert_eq!(app.member(INDEXER, "MaxDepthLevel"), json!(3));
    assert_eq!(app.member(INDEXER, "IndentationText"), json!("--"));
    assert_eq!(app.member(INDEXER, "UseCustomCSSFile"), json!(true));
    assert_eq!(app.member(INDEXER, "CustomCSSFilePath"), json!("/css/mine.css"));
    assert_eq!(app.member(INDEXER, "CreateParseableJson"), json!(false));
}

/// The names of the files in the tools' upload folder.
fn handed_over(app: &App) -> Vec<String> {
    app.fs
        .list(Path::new("/p/Tools"))
        .map(|entries| entries.into_iter().map(|e| e.name).collect())
        .unwrap_or_default()
}

/// Covers: [F-TOOL-12] [S-TOOL-21] the IndexFolder job writes the index in the saved output format.
#[test]
fn the_index_folder_job_uses_the_saved_indexer_options() {
    let saved = file(&json!({ "IndexerSettings": { "Output": "Txt" } }), &json!({}));
    let mut app = started_from(true, Some(saved));
    // A folder with one file to index
    app.fs.create_dir_all(Path::new("/data/pictures")).unwrap();
    app.fs
        .write_atomic(Path::new("/data/pictures/a.txt"), b"a", false)
        .unwrap();
    app.frame();
    // The job runs without its window: the text goes to the upload folder
    app.composed.data_tools.index_folder(Some("/data/pictures"));
    let names = handed_over(&app);
    // The saved format decides the file's extension (the default would be HTML)
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("index-") && n.ends_with(".txt")),
        "{names:?}"
    );
}

/// Covers: [F-TOOL-12] [S-TOOL-21] a fresh install indexes as HTML (the original's default).
#[test]
fn a_fresh_install_indexes_as_html() {
    let mut app = started();
    // An empty folder is enough: only the file's extension is looked at
    app.fs.create_dir_all(Path::new("/data/pictures")).unwrap();
    app.frame();
    // The job runs without its window
    app.composed.data_tools.index_folder(Some("/data/pictures"));
    // Nothing was saved, so the default format decides the extension
    let names = handed_over(&app);
    assert!(
        names
            .iter()
            .any(|n| n.starts_with("index-") && n.ends_with(".html")),
        "{names:?}"
    );
}

/// Covers: [F-TOOL-12] a fresh install's document holds the original's defaults, so reading it changes nothing a tool had.
#[test]
fn a_fresh_install_shows_every_tools_defaults() {
    let mut app = started();
    app.frame();
    app.frame();
    // The remover starts on Auto with no model chosen
    assert_eq!(
        app.remover(),
        RemoverOptions {
            selected_model_file_name: String::new(),
            selected_device: "Auto".to_owned(),
        }
    );
    // The OCR tool and the indexer keep the defaults they had before the document was read
    assert_eq!(app.composed.ocr.io().options(), OcrOptions::default());
    assert_eq!(
        app.composed.data_tools.indexer().settings(),
        IndexerSettings::default()
    );
}

/// The video host the thumbnailer window reads its options from, built as `lib.rs` builds it.
fn video_host(app: &App) -> Arc<DesktopVideoHost> {
    native_host(
        &app.composed.platform,
        String::new(),
        Arc::clone(&app.composed.pipeline),
        app.composed.tool_options.thumbnail.clone(),
    )
}

/// The thumbnailer options the tests save: every member differs from the defaults.
fn other_thumbnails() -> VideoThumbnailOptions {
    VideoThumbnailOptions {
        output_location: ThumbnailLocation::CustomFolder,
        custom_output_directory: "/my/thumbs".to_owned(),
        default_output_directory: None,
        image_format: "JPEG".to_owned(),
        thumbnail_count: 5,
        filename_suffix: "_sheet".to_owned(),
        random_frame: true,
        upload_thumbnails: false,
        keep_screenshots: true,
        open_directory: true,
        max_thumbnail_width: 256,
        combine_screenshots: false,
        padding: 4,
        spacing: 6,
        column_count: 2,
        add_video_info: false,
        add_timestamp: false,
        draw_shadow: false,
        draw_border: false,
    }
}

/// Covers: [F-TOOL-12] [S-TOOL-15] the thumbnailer options saved in an earlier run reach the thumbnailer window.
#[test]
fn the_thumbnailer_reads_the_saved_options() {
    let saved = file(
        &json!({ "VideoThumbnailOptions": {
            "OutputLocation": "CustomFolder", "CustomOutputDirectory": "/my/thumbs", "ImageFormat": "JPEG",
            "ThumbnailCount": 5, "FilenameSuffix": "_sheet", "RandomFrame": true, "UploadThumbnails": false,
            "KeepScreenshots": true, "OpenDirectory": true, "MaxThumbnailWidth": 256, "CombineScreenshots": false,
            "Padding": 4, "Spacing": 6, "ColumnCount": 2, "AddVideoInfo": false, "AddTimestamp": false,
            "DrawShadow": false, "DrawBorder": false,
        }}),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    let host = video_host(&app);
    app.frame();
    let read = host.thumbnail_options();
    // The default folder is the screenshots folder as the settings give it now, never a saved one
    assert_eq!(
        read.default_output_directory,
        Some(app.composed.pipeline.screenshots_folder())
    );
    assert_eq!(
        VideoThumbnailOptions {
            default_output_directory: None,
            ..read
        },
        other_thumbnails()
    );
}

/// Covers: [F-TOOL-12] [S-TOOL-15] a thumbnailer window edit is written to the document, without the default folder.
#[test]
fn a_thumbnailer_edit_is_written_to_the_document() {
    let mut app = started();
    let host = video_host(&app);
    app.frame();
    // The window hands back the options it was given, with its edit
    let edited = VideoThumbnailOptions {
        default_output_directory: Some("/p/Screenshots".to_owned()),
        ..other_thumbnails()
    };
    host.save_thumbnail_options(&edited, "/videos/a.mp4");
    app.frame();
    // Every member reached the document under the settings file's own key
    assert_eq!(app.member(THUMBNAILS, "OutputLocation"), json!("CustomFolder"));
    assert_eq!(
        app.member(THUMBNAILS, "CustomOutputDirectory"),
        json!("/my/thumbs")
    );
    assert_eq!(app.member(THUMBNAILS, "ImageFormat"), json!("JPEG"));
    assert_eq!(app.member(THUMBNAILS, "ThumbnailCount"), json!(5));
    assert_eq!(app.member(THUMBNAILS, "FilenameSuffix"), json!("_sheet"));
    assert_eq!(app.member(THUMBNAILS, "DrawBorder"), json!(false));
    // The screenshots folder is the settings' own, so it is not saved as the thumbnailer's
    assert_eq!(app.member(THUMBNAILS, "DefaultOutputDirectory"), Value::Null);
}

/// Covers: [F-TOOL-12] [S-TOOL-15] a fresh install's thumbnailer options are the original's defaults.
#[test]
fn a_fresh_install_shows_the_thumbnailer_defaults() {
    let mut app = started();
    let host = video_host(&app);
    // Two frames: the document is read, then read again
    app.frame();
    app.frame();
    // The window shows the defaults it had before the document was read
    assert_eq!(
        VideoThumbnailOptions {
            default_output_directory: None,
            ..host.thumbnail_options()
        },
        VideoThumbnailOptions::default()
    );
}

/// Covers: [F-TOOL-12] [S-TOOL-15] each of the three output locations is saved under its name and read back from it.
#[test]
fn every_thumbnail_location_round_trips() {
    let mut app = started();
    let host = video_host(&app);
    app.frame();
    // One arm per location the window offers
    for (location, name) in [
        (ThumbnailLocation::ParentFolder, "ParentFolder"),
        (ThumbnailLocation::CustomFolder, "CustomFolder"),
        (ThumbnailLocation::DefaultFolder, "DefaultFolder"),
    ] {
        // Window to document
        host.save_thumbnail_options(
            &VideoThumbnailOptions {
                output_location: location,
                ..host.thumbnail_options()
            },
            "",
        );
        app.frame();
        assert_eq!(app.member(THUMBNAILS, "OutputLocation"), json!(name));
        // Document to window: another settings page writes the name
        app.set(&format!("{THUMBNAILS}.OutputLocation"), json!(name));
        app.frame();
        assert_eq!(host.thumbnail_options().output_location, location);
    }
}

/// The Analyze image options the tests save: every member differs from the defaults (the keys are not options).
fn other_ai() -> AiOptions {
    AiOptions {
        provider: AiProvider::Gemini,
        openai_model: "gpt-x".to_owned(),
        openai_reasoning_effort: Some("high".to_owned()),
        openai_verbosity: "low".to_owned(),
        gemini_model: "gemini-x".to_owned(),
        openrouter_model: "vendor/model-x".to_owned(),
        openai_custom_url: Some("https://llm.example.test/v1".to_owned()),
        input: "Describe the picture.".to_owned(),
        openai_api_key: None,
        gemini_api_key: None,
        openrouter_api_key: None,
    }
}

/// Covers: [F-TOOL-12] [S-TOOL-13] the Analyze image options saved in an earlier run reach the tool, with its three switches.
#[test]
fn the_analyze_tool_reads_the_saved_options() {
    let saved = file(
        &json!({ "AIOptions": {
            "Provider": "Gemini", "OpenAIModel": "gpt-x", "OpenAIReasoningEffort": "high", "OpenAIVerbosity": "low",
            "GeminiModel": "gemini-x", "OpenRouterModel": "vendor/model-x", "OpenAICustomURL": "https://llm.example.test/v1",
            "Input": "Describe the picture.", "AutoStartRegion": true, "AutoStartAnalyze": true, "AutoCopyResult": true,
        }}),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    assert_eq!(
        app.composed.image_tools.deps().analysis.view().options,
        other_ai()
    );
    // The three switches of the options window
    assert_eq!(
        app.composed.image_tools.hub().behavior(),
        Behavior {
            auto_region: true,
            auto_analyze: true,
            auto_copy: true,
        }
    );
}

/// Covers: [F-TOOL-12] [S-TOOL-13] an options window save and a switch are written to the document, and no API key reaches it.
#[test]
fn an_analyze_save_is_written_to_the_document_without_any_key() {
    let mut app = started();
    app.frame();
    let keys = KeyUpdates {
        openai: Some("sk-secret-openai-1234".to_owned()),
        gemini: Some("secret-gemini-5678".to_owned()),
        openrouter: Some("secret-router-9012".to_owned()),
    };
    app.composed.image_tools.deps().analysis.save(other_ai(), &keys);
    app.composed.image_tools.hub().set_behavior(Behavior {
        auto_region: false,
        auto_analyze: true,
        auto_copy: false,
    });
    app.frame();
    // The options are in the document under the settings file's own keys
    assert_eq!(app.member(ANALYZE, "Provider"), json!("Gemini"));
    assert_eq!(app.member(ANALYZE, "OpenAIModel"), json!("gpt-x"));
    assert_eq!(app.member(ANALYZE, "OpenAIReasoningEffort"), json!("high"));
    assert_eq!(
        app.member(ANALYZE, "OpenAICustomURL"),
        json!("https://llm.example.test/v1")
    );
    assert_eq!(app.member(ANALYZE, "Input"), json!("Describe the picture."));
    assert_eq!(app.member(ANALYZE, "AutoStartAnalyze"), json!(true));
    assert_eq!(app.member(ANALYZE, "AutoStartRegion"), json!(false));
    // No key text is anywhere in the document, and the keys are in the secret store
    let document = app.application_text();
    // Each key the user typed
    for secret in [
        "sk-secret-openai-1234",
        "secret-gemini-5678",
        "secret-router-9012",
    ] {
        assert!(
            !document.contains(secret),
            "{secret} reached the settings document"
        );
    }
    let view = app.composed.image_tools.deps().analysis.view();
    assert!(view.keys.openai && view.keys.gemini && view.keys.openrouter);
}

/// Covers: [F-TOOL-12] [S-TOOL-13] a remembered prompt typed in the Analyze window is saved with the settings.
#[test]
fn the_remembered_prompt_is_saved() {
    let mut app = started();
    app.frame();
    // The user types a prompt in the Analyze window
    app.composed
        .image_tools
        .deps()
        .analysis
        .set_prompt("Count the people.");
    app.frame();
    assert_eq!(app.member(ANALYZE, "Input"), json!("Count the people."));
}

/// Covers: [F-TOOL-12] [S-TOOL-13] a fresh install shows the original's Analyze defaults.
#[test]
fn a_fresh_install_shows_the_analyze_defaults() {
    let mut app = started();
    // Two frames: the document is read, then read again
    app.frame();
    app.frame();
    // The options are the original's defaults
    assert_eq!(
        app.composed.image_tools.deps().analysis.view().options,
        AiOptions::default()
    );
    // So are the switches (`$TS` `createAIOptions`: select a region and analyze at once, do not copy the answer)
    assert_eq!(
        app.composed.image_tools.hub().behavior(),
        Behavior {
            auto_region: true,
            auto_analyze: true,
            auto_copy: false,
        }
    );
}

/// Covers: [F-TOOL-12] [S-TOOL-13] no reasoning effort is the empty text in the document and none in the tool, both ways.
#[test]
fn no_reasoning_effort_is_the_empty_text_in_the_document() {
    // A file whose effort is empty
    let saved = file(
        &json!({ "AIOptions": { "OpenAIReasoningEffort": "" } }),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    // The tool reads it as none (the default was "minimal")
    assert_eq!(
        app.composed
            .image_tools
            .deps()
            .analysis
            .view()
            .options
            .openai_reasoning_effort,
        None
    );
    // Choosing an effort and then none again writes the empty text back
    let mut options = AiOptions {
        openai_reasoning_effort: Some("low".to_owned()),
        ..AiOptions::default()
    };
    app.composed
        .image_tools
        .deps()
        .analysis
        .save(options.clone(), &KeyUpdates::default());
    app.frame();
    assert_eq!(app.member(ANALYZE, "OpenAIReasoningEffort"), json!("low"));
    options.openai_reasoning_effort = None;
    app.composed
        .image_tools
        .deps()
        .analysis
        .save(options, &KeyUpdates::default());
    app.frame();
    assert_eq!(app.member(ANALYZE, "OpenAIReasoningEffort"), json!(""));
}

/// Covers: [F-T-04] [S-CAP-02] the screen colour picker's options saved in the settings reach the picker's source.
#[test]
fn the_screen_picker_reads_the_saved_options() {
    let saved = file(
        &json!({ "ScreenColorPickerOptions": {
            "Format": "#$HEX", "FormatCtrl": "$r255", "InfoText": "$HEX!", "ShowMagnifier": false,
        }}),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    assert_eq!(
        app.composed.tool_options.picker.get(),
        ScreenPickerOptions {
            format: "#$HEX".to_owned(),
            format_ctrl: "$r255".to_owned(),
            info_text: "$HEX!".to_owned(),
            show_magnifier: false,
        }
    );
}

/// Covers: [F-T-27] [S-TOOL-25] the mouse highlighter's options saved in the settings reach the highlighter's source, colours
/// in either of the two shapes the settings file stores them in.
#[test]
fn the_highlighter_reads_the_saved_options() {
    let saved = file(
        &json!({ "MouseHighlighterOptions": {
            "AutoActivate": true, "Mode": "Circle", "HighlightPrimaryClicks": false, "ShowPrimaryReleaseCrosshairs": true,
            "HighlightSecondaryClicks": false, "ShowSecondaryReleaseCrosshairs": true, "HighlightMiddleClicks": false,
            "ShowMiddleReleaseCrosshairs": true, "PrimaryColor": "#80FF0000",
            "SecondaryColor": { "A": 255, "R": 0, "G": 255, "B": 0 }, "AlwaysColor": "Transparent",
            "Radius": 33, "FadeDelay": 100, "FadeDuration": 200, "RippleSize": 70, "RippleIntensity": 0.5,
            "RippleDuration": 300, "FollowCursorWhileHeld": false,
        }}),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    assert_eq!(
        app.composed.tool_options.highlighter.get(),
        HighlighterOptions {
            auto_activate: true,
            mode: "Circle".to_owned(),
            highlight_primary_clicks: false,
            show_primary_release_crosshairs: true,
            highlight_secondary_clicks: false,
            show_secondary_release_crosshairs: true,
            highlight_middle_clicks: false,
            show_middle_release_crosshairs: true,
            primary_color: StoredColor::Text("#80FF0000".to_owned()),
            secondary_color: StoredColor::Channels {
                a: Some(255.0),
                r: Some(0.0),
                g: Some(255.0),
                b: Some(0.0),
            },
            middle_color: StoredColor::Missing,
            always_color: StoredColor::Text("Transparent".to_owned()),
            radius: 33.0,
            fade_delay: 100.0,
            fade_duration: 200.0,
            ripple_size: 70.0,
            ripple_intensity: 0.5,
            ripple_duration: 300.0,
            follow_cursor_while_held: false,
        }
    );
}

/// Covers: [F-T-04] [F-T-27] a fresh install gives the screen tools the original's defaults (the picker, and the highlighter off).
#[test]
fn a_fresh_install_gives_the_screen_tools_their_defaults() {
    let mut app = started();
    // Two frames: the document is read, then read again
    app.frame();
    app.frame();
    assert_eq!(
        app.composed.tool_options.picker.get(),
        ScreenPickerOptions::default()
    );
    // The colours are not stored in a fresh document, so they stay missing and the highlighter uses its own fallbacks
    let options = app.composed.tool_options.highlighter.get();
    assert_eq!(
        HighlighterOptions {
            primary_color: StoredColor::Missing,
            secondary_color: StoredColor::Missing,
            middle_color: StoredColor::Missing,
            always_color: StoredColor::Missing,
            ..options
        },
        HighlighterOptions::default()
    );
}

/// The circles the highlighter draws now, as `(radius, fill)`.
fn circles(app: &App) -> Vec<(f64, String)> {
    app.composed
        .screen_tools
        .hub()
        .highlights()
        .into_iter()
        .filter_map(|command| match command {
            sx_tools_data::mouse_highlighter::DrawCommand::Circle { radius, fill, .. } => {
                Some((radius, fill))
            }
            // The other shapes are not circles
            sx_tools_data::mouse_highlighter::DrawCommand::Glow { .. }
            | sx_tools_data::mouse_highlighter::DrawCommand::Ring { .. }
            | sx_tools_data::mouse_highlighter::DrawCommand::Line { .. } => None,
        })
        .collect()
}

/// Covers: [F-T-27] [S-TOOL-25] the highlighter draws with the radius and colour saved in the settings (Circle mode follows the cursor).
#[test]
fn the_highlighter_uses_the_saved_radius_and_colour() {
    let saved = file(
        &json!({ "MouseHighlighterOptions": { "Mode": "Circle", "Radius": 33, "AlwaysColor": "#FF00FF00" } }),
        &json!({}),
    );
    let mut app = started_from(true, Some(saved));
    app.frame();
    // The user starts the highlighter; the poll thread reads the mouse from the hook
    let started = app
        .composed
        .screen_tools
        .highlighter()
        .expect("a highlighter")
        .set_active(true);
    assert_eq!(started, None, "the highlighter did not start");
    assert!(
        app.mouse
            .inject(MouseEvent::Move(sx_geometry::Point::new(40.0, 50.0)))
    );
    // Wait for a drawn frame (the poll runs about 60 times a second)
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    // Poll until the cursor circle is drawn
    while circles(&app).is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // The circle has the saved radius and the saved (opaque green) colour; the defaults are 20 and no circle at all
    assert_eq!(circles(&app), vec![(33.0, "rgba(0, 255, 0, 1)".to_owned())]);
    // Stopping ends the poll
    app.composed.screen_tools.highlighter().unwrap().set_active(false);
}
