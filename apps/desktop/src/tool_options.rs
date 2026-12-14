//! A tool's options kept in the application settings document (FR-40, v4/03 B-2).
//!
//! Spec (`$TS`, `index.ts`, `indexer-service.ts`, `service-map.ts`): the tools keep their options in the application settings
//! (`ToolsSettings.*`), so the next start shows them again. The tools read a cached copy (their services are synchronous); a
//! frame hook reads the document into the copy and writes every edit back as `settings.set`, member by member, so a member
//! this version does not know is never dropped, like [`crate::window_tool_settings::WindowToolSettings`].

use crate::app::FrameHook;
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::origin::Origin;
use sx_feature_settings::SettingsDocs;
use sx_feature_tools_data::indexer::service::IndexerSettingsStore;
use sx_feature_tools_image::host::{Behavior, BehaviorStore};
use sx_feature_tools_image::remover::{RemoverOptions, RemoverStore};
use sx_feature_tools_screen::screen_picker::ScreenPickerOptions;
use sx_tools_data::analyze_image::{AiOptions, AiOptionsStore, AiProvider};
use sx_tools_data::indexer::{IndexerOutput, IndexerSettings};
use sx_tools_data::mouse_highlighter::{HighlighterOptions, StoredColor};
use sx_tools_data::ocr::{OcrOptions, OcrOptionsStore, ServiceLink};
use sx_tools_data::video::{ThumbnailLocation, VideoThumbnailOptions};

/// How one tool's options are stored: where, and how the options turn into the document's members and back.
pub struct Spec<T> {
    /// The path of the options object in the application document.
    pub path: &'static str,
    /// The members of the document object for `options` (the document's own keys).
    pub to_doc: fn(&T) -> Json,
    /// The options read from the document object over `current`: a member that is missing or of the wrong kind keeps
    /// `current`'s value.
    pub from_doc: fn(&T, &Json) -> T,
}

/// The copy the tool reads, whether it was changed since the last write, and the document's options as the last frame saw them.
struct Inner<T> {
    value: T,
    changed: bool,
    seen: Option<Json>,
}

/// One tool's options; clones share one copy.
pub struct DocOptions<T: 'static> {
    inner: Arc<Mutex<Inner<T>>>,
    spec: &'static Spec<T>,
}

impl<T> Clone for DocOptions<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            spec: self.spec,
        }
    }
}

impl<T: Clone + PartialEq + Send + 'static> DocOptions<T> {
    /// Options that start as `default` (the original's defaults) until the document is read.
    pub fn new(spec: &'static Spec<T>, default: T) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                value: default,
                changed: false,
                seen: None,
            })),
            spec,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner<T>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The current options.
    pub fn get(&self) -> T {
        self.lock().value.clone()
    }

    /// Uses `value` from here on without writing it to the document: what a task starts the tool with. The next change
    /// of the document replaces it.
    pub fn seed(&self, value: T) {
        self.lock().value = value;
    }

    /// Replaces the options; the frame hook writes them to the document.
    pub fn set(&self, value: T) {
        let mut inner = self.lock();
        // An unchanged value writes nothing
        if inner.value != value {
            inner.value = value;
            inner.changed = true;
        }
    }

    /// The frame hook: writes a changed copy into the document, then reads the document back into the copy.
    pub fn frame_hook(&self) -> FrameHook {
        let this = self.clone();
        Box::new(move |dispatcher| {
            let view = dispatcher.view();
            // Before the settings load there is no document: a change waits for the next frame
            let Some(document) = view
                .get::<SettingsDocs>()
                .and_then(|docs| plain(&docs.application))
            else {
                // Nothing to write to or read from yet
                return;
            };
            let saved = node_at(&document, this.spec.path).cloned().unwrap_or(Json::Null);
            let mut inner = this.lock();
            // 1. A change made in the tool goes out member by member, the ones the document already has equal left alone
            if std::mem::take(&mut inner.changed) {
                // Only an object has members to write
                if let Json::Object(members) = (this.spec.to_doc)(&inner.value) {
                    // One edit per member that differs from the document
                    for (name, value) in members {
                        // The document already holds this value
                        if saved.get(&name) == Some(&value) {
                            continue;
                        }
                        // A refused edit is logged by the dispatcher; the next change writes again
                        let _ = dispatcher.dispatch(
                            sx_kernel::Request::new("settings.set", Origin::Ui).params(json!({
                                "section": "application",
                                "path": format!("{}.{name}", this.spec.path),
                                "value": value,
                            })),
                        );
                    }
                }
                // The document now holds the copy: the next frame reads it back only if something else edits it, so what a
                // task seeds meanwhile is not replaced by the copy's own write
                inner.seen = dispatcher
                    .view()
                    .get::<SettingsDocs>()
                    .and_then(|docs| plain(&docs.application))
                    .and_then(|written| node_at(&written, this.spec.path).cloned());
                // Nothing more to do in this frame
                return;
            }
            // 2. The document changed since the last frame (a settings page, a file load): what it holds replaces the copy,
            // and a missing member keeps the copy's value. An unchanged document leaves the copy alone, so a value a task
            // seeded into the tool stays until the document itself changes
            if inner.seen.as_ref() != Some(&saved) {
                // Only an object holds options
                if saved.is_object() {
                    let read = (this.spec.from_doc)(&inner.value, &saved);
                    inner.value = read;
                }
                inner.seen = Some(saved);
            }
        })
    }
}

/// The options of every tool that keeps them in the settings document.
#[derive(Clone)]
pub struct ToolOptions {
    /// The background remover's model and device.
    pub remover: DocOptions<RemoverOptions>,
    /// The OCR tool's language, scale, switches and service links.
    pub ocr: DocOptions<OcrOptions>,
    /// The directory indexer's output format and switches.
    pub indexer: DocOptions<IndexerSettings>,
    /// The video thumbnailer's location, format, layout and drawing switches.
    pub thumbnail: DocOptions<VideoThumbnailOptions>,
    /// The Analyze image provider, models and prompt (never the API keys: those are in the secret store).
    pub ai: DocOptions<AiOptions>,
    /// The Analyze image window's three behaviour switches.
    pub behavior: DocOptions<Behavior>,
    /// The screen colour picker's formats and magnifier (read-only: the settings pages write them).
    pub picker: DocOptions<ScreenPickerOptions>,
    /// The mouse highlighter's mode, colours and timing (read-only: the settings pages write them).
    pub highlighter: DocOptions<HighlighterOptions>,
}

impl ToolOptions {
    /// Every tool's options at the original's defaults, until the document is read.
    pub fn new() -> Self {
        Self {
            remover: DocOptions::new(
                remover_spec(),
                RemoverOptions {
                    selected_model_file_name: String::new(),
                    selected_device: "Auto".to_owned(),
                },
            ),
            ocr: DocOptions::new(ocr_spec(), OcrOptions::default()),
            indexer: DocOptions::new(indexer_spec(), IndexerSettings::default()),
            thumbnail: DocOptions::new(thumbnail_spec(), VideoThumbnailOptions::default()),
            picker: DocOptions::new(picker_spec(), ScreenPickerOptions::default()),
            highlighter: DocOptions::new(highlighter_spec(), HighlighterOptions::default()),
            ai: DocOptions::new(ai_spec(), AiOptions::default()),
            // The original's defaults (`$TS` `createAIOptions`): select a region and analyze at once, do not copy the answer
            behavior: DocOptions::new(
                behavior_spec(),
                Behavior {
                    auto_region: true,
                    auto_analyze: true,
                    auto_copy: false,
                },
            ),
        }
    }

    /// The frame hooks that keep the copies and the document in step.
    pub fn frame_hooks(&self) -> Vec<FrameHook> {
        vec![
            self.remover.frame_hook(),
            self.ocr.frame_hook(),
            self.indexer.frame_hook(),
            self.thumbnail.frame_hook(),
            self.ai.frame_hook(),
            self.behavior.frame_hook(),
            self.picker.frame_hook(),
            self.highlighter.frame_hook(),
        ]
    }
}

impl Default for ToolOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoverStore for DocOptions<RemoverOptions> {
    fn get(&self) -> RemoverOptions {
        DocOptions::get(self)
    }

    fn set(&self, options: RemoverOptions) {
        DocOptions::set(self, options);
    }
}

impl OcrOptionsStore for DocOptions<OcrOptions> {
    fn get(&self) -> OcrOptions {
        DocOptions::get(self)
    }

    fn set(&self, options: OcrOptions) {
        DocOptions::set(self, options);
    }

    fn seed(&self, options: OcrOptions) {
        DocOptions::seed(self, options);
    }
}

impl AiOptionsStore for DocOptions<AiOptions> {
    fn get(&self) -> AiOptions {
        DocOptions::get(self)
    }

    fn set(&self, options: AiOptions) {
        DocOptions::set(self, options);
    }
}

impl BehaviorStore for DocOptions<Behavior> {
    fn get(&self) -> Behavior {
        DocOptions::get(self)
    }

    fn set(&self, behavior: Behavior) {
        DocOptions::set(self, behavior);
    }
}

impl IndexerSettingsStore for DocOptions<IndexerSettings> {
    fn get(&self) -> IndexerSettings {
        DocOptions::get(self)
    }

    fn set(&self, settings: IndexerSettings) {
        DocOptions::set(self, settings);
    }
}

/// The document as plain JSON (`None` until the settings load: the document is then not an object).
fn plain(document: &sx_sharex_json::Value) -> Option<Json> {
    // An unloaded document is not an object
    document.as_object()?;
    // The document keeps the original's key order; the options need the plain kind
    let text = sx_sharex_json::write_json(document, sx_sharex_json::WriteOptions::default()).ok()?;
    serde_json::from_str(&text).ok()
}

/// The node at the dotted `path` of `document`.
fn node_at<'a>(document: &'a Json, path: &str) -> Option<&'a Json> {
    path.split('.').try_fold(document, |node, key| node.get(key))
}

/// A text member, when the object has one.
fn text(object: &Json, key: &str) -> Option<String> {
    object.get(key).and_then(Json::as_str).map(str::to_owned)
}

/// The background remover's options (`ToolsSettings.BackgroundRemoverOptions`).
pub fn remover_spec() -> &'static Spec<RemoverOptions> {
    static SPEC: Spec<RemoverOptions> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.BackgroundRemoverOptions",
        to_doc: |o| {
            json!({
                "SelectedModelFileName": o.selected_model_file_name,
                "SelectedDevice": o.selected_device,
            })
        },
        from_doc: |current, doc| RemoverOptions {
            selected_model_file_name: text(doc, "SelectedModelFileName")
                .unwrap_or_else(|| current.selected_model_file_name.clone()),
            selected_device: text(doc, "SelectedDevice").unwrap_or_else(|| current.selected_device.clone()),
        },
    };
    &SPEC
}

/// The OCR tool's options (`CaptureSettings.OCROptions` of the default task settings).
pub fn ocr_spec() -> &'static Spec<OcrOptions> {
    static SPEC: Spec<OcrOptions> = Spec {
        path: "DefaultTaskSettings.CaptureSettings.OCROptions",
        to_doc: |o| {
            json!({
                "Language": o.language,
                "ScaleFactor": o.scale_factor,
                "SingleLine": o.single_line,
                "Silent": o.silent,
                "AutoCopy": o.auto_copy,
                "ServiceLinks": o.service_links.iter().map(|l| json!({ "Name": l.name, "Url": l.url })).collect::<Vec<_>>(),
                "CloseWindowAfterOpeningServiceLink": o.close_window_after_opening_service_link,
                "SelectedServiceLink": o.selected_service_link,
            })
        },
        from_doc: |current, doc| {
            let mut options = current.clone();
            // A text or number member that is missing or of the wrong kind keeps the current value
            if let Some(language) = text(doc, "Language") {
                options.language = language;
            }
            // The scale factor is a number
            if let Some(scale) = doc.get("ScaleFactor").and_then(Json::as_f64) {
                options.scale_factor = scale;
            }
            // Each switch is read by its own key
            for (key, field) in [
                ("SingleLine", &mut options.single_line),
                ("Silent", &mut options.silent),
                ("AutoCopy", &mut options.auto_copy),
                (
                    "CloseWindowAfterOpeningServiceLink",
                    &mut options.close_window_after_opening_service_link,
                ),
            ] {
                // A boolean replaces the switch
                if let Some(on) = doc.get(key).and_then(Json::as_bool) {
                    *field = on;
                }
            }
            // The selected link is an index
            if let Some(index) = doc.get("SelectedServiceLink").and_then(Json::as_u64) {
                options.selected_service_link = usize::try_from(index).unwrap_or(0);
            }
            // Links without a name and an address are dropped; an empty list falls back to the defaults in the service
            if let Some(list) = doc.get("ServiceLinks").and_then(Json::as_array) {
                options.service_links = list
                    .iter()
                    .filter_map(|link| {
                        Some(ServiceLink {
                            name: text(link, "Name")?,
                            url: text(link, "Url")?,
                        })
                    })
                    .collect();
            }
            options
        },
    };
    &SPEC
}

/// The indexer's options (`ToolsSettings.IndexerSettings` of the default task settings).
pub fn indexer_spec() -> &'static Spec<IndexerSettings> {
    static SPEC: Spec<IndexerSettings> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.IndexerSettings",
        to_doc: |o| {
            json!({
                "Output": match &o.output {
                    IndexerOutput::Txt => "Txt",
                    IndexerOutput::Html => "Html",
                    IndexerOutput::Xml => "Xml",
                    IndexerOutput::Json => "Json",
                    // A name a newer version wrote is written back as it was read
                    IndexerOutput::Other(name) => name.as_str(),
                },
                "SkipHiddenFolders": o.skip_hidden_folders,
                "SkipHiddenFiles": o.skip_hidden_files,
                "SkipFiles": o.skip_files,
                "MaxDepthLevel": o.max_depth_level,
                "ShowSizeInfo": o.show_size_info,
                "AddFooter": o.add_footer,
                "IndentationText": o.indentation_text,
                "AddEmptyLineAfterFolders": o.add_empty_line_after_folders,
                "UseCustomCSSFile": o.use_custom_css_file,
                "DisplayPath": o.display_path,
                "DisplayPathLimited": o.display_path_limited,
                "CustomCSSFilePath": o.custom_css_file_path,
                "UseAttribute": o.use_attribute,
                "CreateParseableJson": o.create_parseable_json,
            })
        },
        from_doc: |current, doc| {
            let mut settings = current.clone();
            // The output is a name; an unknown one is kept as it is (it renders as HTML)
            if let Some(name) = text(doc, "Output") {
                // One arm per known name; any other name is a format of a newer version
                settings.output = match name.as_str() {
                    "Txt" => IndexerOutput::Txt,
                    "Html" => IndexerOutput::Html,
                    "Xml" => IndexerOutput::Xml,
                    "Json" => IndexerOutput::Json,
                    _ => IndexerOutput::Other(name),
                };
            }
            // Each switch is read by its own key
            for (key, field) in [
                ("SkipHiddenFolders", &mut settings.skip_hidden_folders),
                ("SkipHiddenFiles", &mut settings.skip_hidden_files),
                ("SkipFiles", &mut settings.skip_files),
                ("ShowSizeInfo", &mut settings.show_size_info),
                ("AddFooter", &mut settings.add_footer),
                (
                    "AddEmptyLineAfterFolders",
                    &mut settings.add_empty_line_after_folders,
                ),
                ("UseCustomCSSFile", &mut settings.use_custom_css_file),
                ("DisplayPath", &mut settings.display_path),
                ("DisplayPathLimited", &mut settings.display_path_limited),
                ("UseAttribute", &mut settings.use_attribute),
                ("CreateParseableJson", &mut settings.create_parseable_json),
            ] {
                // A boolean replaces the switch
                if let Some(on) = doc.get(key).and_then(Json::as_bool) {
                    *field = on;
                }
            }
            // The depth is a whole number, never negative
            if let Some(depth) = doc.get("MaxDepthLevel").and_then(Json::as_u64) {
                settings.max_depth_level = u32::try_from(depth).unwrap_or(u32::MAX);
            }
            // The two texts
            if let Some(indent) = text(doc, "IndentationText") {
                settings.indentation_text = indent;
            }
            // The custom style sheet path
            if let Some(path) = text(doc, "CustomCSSFilePath") {
                settings.custom_css_file_path = path;
            }
            settings
        },
    };
    &SPEC
}

/// The video thumbnailer's options (`ToolsSettings.VideoThumbnailOptions` of the default task settings). The default
/// folder and the last video are not part of it: the first is the screenshots folder as the settings give it.
pub fn thumbnail_spec() -> &'static Spec<VideoThumbnailOptions> {
    static SPEC: Spec<VideoThumbnailOptions> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.VideoThumbnailOptions",
        to_doc: |o| {
            json!({
                "OutputLocation": match o.output_location {
                    ThumbnailLocation::DefaultFolder => "DefaultFolder",
                    ThumbnailLocation::ParentFolder => "ParentFolder",
                    ThumbnailLocation::CustomFolder => "CustomFolder",
                },
                "CustomOutputDirectory": o.custom_output_directory,
                "ImageFormat": o.image_format,
                "ThumbnailCount": o.thumbnail_count,
                "FilenameSuffix": o.filename_suffix,
                "RandomFrame": o.random_frame,
                "UploadThumbnails": o.upload_thumbnails,
                "KeepScreenshots": o.keep_screenshots,
                "OpenDirectory": o.open_directory,
                "MaxThumbnailWidth": o.max_thumbnail_width,
                "CombineScreenshots": o.combine_screenshots,
                "Padding": o.padding,
                "Spacing": o.spacing,
                "ColumnCount": o.column_count,
                "AddVideoInfo": o.add_video_info,
                "AddTimestamp": o.add_timestamp,
                "DrawShadow": o.draw_shadow,
                "DrawBorder": o.draw_border,
            })
        },
        from_doc: |current, doc| {
            let mut options = current.clone();
            // The location is a name; an unknown one keeps the current location
            if let Some(name) = text(doc, "OutputLocation") {
                // One arm per known name
                match name.as_str() {
                    "DefaultFolder" => options.output_location = ThumbnailLocation::DefaultFolder,
                    "ParentFolder" => options.output_location = ThumbnailLocation::ParentFolder,
                    "CustomFolder" => options.output_location = ThumbnailLocation::CustomFolder,
                    _ => {}
                }
            }
            // The two folders' texts and the format name
            if let Some(folder) = text(doc, "CustomOutputDirectory") {
                options.custom_output_directory = folder;
            }
            // The image format is its name (`PNG`, `JPEG`, ...)
            if let Some(format) = text(doc, "ImageFormat") {
                options.image_format = format;
            }
            // The suffix of the sheet's file name
            if let Some(suffix) = text(doc, "FilenameSuffix") {
                options.filename_suffix = suffix;
            }
            // Each count is a whole number, never negative
            for (key, field) in [
                ("ThumbnailCount", &mut options.thumbnail_count),
                ("MaxThumbnailWidth", &mut options.max_thumbnail_width),
                ("Padding", &mut options.padding),
                ("Spacing", &mut options.spacing),
                ("ColumnCount", &mut options.column_count),
            ] {
                // A number replaces the count
                if let Some(n) = doc.get(key).and_then(Json::as_u64) {
                    *field = u32::try_from(n).unwrap_or(u32::MAX);
                }
            }
            // Each switch is read by its own key
            for (key, field) in [
                ("RandomFrame", &mut options.random_frame),
                ("UploadThumbnails", &mut options.upload_thumbnails),
                ("KeepScreenshots", &mut options.keep_screenshots),
                ("OpenDirectory", &mut options.open_directory),
                ("CombineScreenshots", &mut options.combine_screenshots),
                ("AddVideoInfo", &mut options.add_video_info),
                ("AddTimestamp", &mut options.add_timestamp),
                ("DrawShadow", &mut options.draw_shadow),
                ("DrawBorder", &mut options.draw_border),
            ] {
                // A boolean replaces the switch
                if let Some(on) = doc.get(key).and_then(Json::as_bool) {
                    *field = on;
                }
            }
            options
        },
    };
    &SPEC
}

/// The Analyze image options (`ToolsSettings.AIOptions` of the default task settings) without the three switches and
/// without the API keys: the keys live in the secret store and never enter the settings document.
pub fn ai_spec() -> &'static Spec<AiOptions> {
    static SPEC: Spec<AiOptions> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.AIOptions",
        to_doc: |o| {
            json!({
                "Provider": match o.provider {
                    AiProvider::OpenAi => "OpenAI",
                    AiProvider::Gemini => "Gemini",
                    AiProvider::OpenRouter => "OpenRouter",
                    AiProvider::OpenAiLegacy => "OpenAILegacy",
                },
                "OpenAIModel": o.openai_model,
                // The document holds the effort as text; none is the empty text
                "OpenAIReasoningEffort": o.openai_reasoning_effort.clone().unwrap_or_default(),
                "OpenAIVerbosity": o.openai_verbosity,
                "GeminiModel": o.gemini_model,
                "OpenRouterModel": o.openrouter_model,
                // No custom address is a null member
                "OpenAICustomURL": o.openai_custom_url,
                "Input": o.input,
            })
        },
        from_doc: |current, doc| {
            let mut options = current.clone();
            // The provider is a name; an unknown one keeps the current provider
            if let Some(name) = text(doc, "Provider") {
                // One arm per known name
                match name.as_str() {
                    "OpenAI" => options.provider = AiProvider::OpenAi,
                    "Gemini" => options.provider = AiProvider::Gemini,
                    "OpenRouter" => options.provider = AiProvider::OpenRouter,
                    "OpenAILegacy" => options.provider = AiProvider::OpenAiLegacy,
                    _ => {}
                }
            }
            // The model ids, the verbosity and the prompt are plain text
            for (key, field) in [
                ("OpenAIModel", &mut options.openai_model),
                ("OpenAIVerbosity", &mut options.openai_verbosity),
                ("GeminiModel", &mut options.gemini_model),
                ("OpenRouterModel", &mut options.openrouter_model),
                ("Input", &mut options.input),
            ] {
                // Text replaces the field
                if let Some(value) = text(doc, key) {
                    *field = value;
                }
            }
            // An empty effort is none
            if let Some(effort) = text(doc, "OpenAIReasoningEffort") {
                options.openai_reasoning_effort = (!effort.is_empty()).then_some(effort);
            }
            // The custom address is text or an explicit null (the official host)
            if let Some(url) = doc.get("OpenAICustomURL") {
                options.openai_custom_url = url.as_str().map(str::to_owned);
            }
            options
        },
    };
    &SPEC
}

/// The Analyze image window's switches (`AutoStartRegion`, `AutoStartAnalyze`, `AutoCopyResult` of `AIOptions`).
pub fn behavior_spec() -> &'static Spec<Behavior> {
    static SPEC: Spec<Behavior> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.AIOptions",
        to_doc: |b| {
            json!({
                "AutoStartRegion": b.auto_region,
                "AutoStartAnalyze": b.auto_analyze,
                "AutoCopyResult": b.auto_copy,
            })
        },
        from_doc: |current, doc| {
            let mut behavior = *current;
            // Each switch is read by its own key
            for (key, field) in [
                ("AutoStartRegion", &mut behavior.auto_region),
                ("AutoStartAnalyze", &mut behavior.auto_analyze),
                ("AutoCopyResult", &mut behavior.auto_copy),
            ] {
                // A boolean replaces the switch
                if let Some(on) = doc.get(key).and_then(Json::as_bool) {
                    *field = on;
                }
            }
            behavior
        },
    };
    &SPEC
}

/// A colour as the settings file stores it: text (`#AARRGGBB`, `#RRGGBB`, `Transparent`) or an object with `A`, `R`, `G`, `B`.
fn stored_color(value: &Json) -> StoredColor {
    // One arm per stored shape; anything else is unreadable and counts as not stored
    match value {
        Json::String(text) => StoredColor::Text(text.clone()),
        Json::Object(channels) => StoredColor::Channels {
            a: channels.get("A").and_then(Json::as_f64),
            r: channels.get("R").and_then(Json::as_f64),
            g: channels.get("G").and_then(Json::as_f64),
            b: channels.get("B").and_then(Json::as_f64),
        },
        // Null, booleans, numbers and lists are no colour
        Json::Null | Json::Bool(_) | Json::Number(_) | Json::Array(_) => StoredColor::Missing,
    }
}

/// The screen colour picker's options (`ToolsSettings.ScreenColorPickerOptions` of the default task settings). Only the
/// settings pages write them, so the tool never changes the copy.
pub fn picker_spec() -> &'static Spec<ScreenPickerOptions> {
    static SPEC: Spec<ScreenPickerOptions> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.ScreenColorPickerOptions",
        // Nothing writes these from the tool: a copy that is never changed is never written
        to_doc: |_| Json::Null,
        from_doc: |current, doc| ScreenPickerOptions {
            format: text(doc, "Format").unwrap_or_else(|| current.format.clone()),
            format_ctrl: text(doc, "FormatCtrl").unwrap_or_else(|| current.format_ctrl.clone()),
            info_text: text(doc, "InfoText").unwrap_or_else(|| current.info_text.clone()),
            show_magnifier: doc
                .get("ShowMagnifier")
                .and_then(Json::as_bool)
                .unwrap_or(current.show_magnifier),
        },
    };
    &SPEC
}

/// The mouse highlighter's options (`ToolsSettings.MouseHighlighterOptions` of the default task settings). Only the settings
/// pages write them, so the tool never changes the copy.
pub fn highlighter_spec() -> &'static Spec<HighlighterOptions> {
    static SPEC: Spec<HighlighterOptions> = Spec {
        path: "DefaultTaskSettings.ToolsSettings.MouseHighlighterOptions",
        // Nothing writes these from the tool: a copy that is never changed is never written
        to_doc: |_| Json::Null,
        from_doc: |current, doc| {
            let mut options = current.clone();
            // The mode is a name; the highlighter treats anything but `Circle` as Ripple
            if let Some(mode) = text(doc, "Mode") {
                options.mode = mode;
            }
            // Each switch is read by its own key
            for (key, field) in [
                ("AutoActivate", &mut options.auto_activate),
                ("HighlightPrimaryClicks", &mut options.highlight_primary_clicks),
                (
                    "ShowPrimaryReleaseCrosshairs",
                    &mut options.show_primary_release_crosshairs,
                ),
                (
                    "HighlightSecondaryClicks",
                    &mut options.highlight_secondary_clicks,
                ),
                (
                    "ShowSecondaryReleaseCrosshairs",
                    &mut options.show_secondary_release_crosshairs,
                ),
                ("HighlightMiddleClicks", &mut options.highlight_middle_clicks),
                (
                    "ShowMiddleReleaseCrosshairs",
                    &mut options.show_middle_release_crosshairs,
                ),
                ("FollowCursorWhileHeld", &mut options.follow_cursor_while_held),
            ] {
                // A boolean replaces the switch
                if let Some(on) = doc.get(key).and_then(Json::as_bool) {
                    *field = on;
                }
            }
            // Each colour is text or channels
            for (key, field) in [
                ("PrimaryColor", &mut options.primary_color),
                ("SecondaryColor", &mut options.secondary_color),
                ("MiddleColor", &mut options.middle_color),
                ("AlwaysColor", &mut options.always_color),
            ] {
                // A present member replaces the colour
                if let Some(value) = doc.get(key) {
                    *field = stored_color(value);
                }
            }
            // Each size and time is a number
            for (key, field) in [
                ("Radius", &mut options.radius),
                ("FadeDelay", &mut options.fade_delay),
                ("FadeDuration", &mut options.fade_duration),
                ("RippleSize", &mut options.ripple_size),
                ("RippleIntensity", &mut options.ripple_intensity),
                ("RippleDuration", &mut options.ripple_duration),
            ] {
                // A number replaces the field
                if let Some(n) = doc.get(key).and_then(Json::as_f64) {
                    *field = n;
                }
            }
            options
        },
    };
    &SPEC
}
