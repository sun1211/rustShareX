//! The settings the pipeline reads and the command that sets them.

use crate::commands::meta_ui;
use serde::{Deserialize, Serialize};
use sx_codecs::{PrepareSettings, StoredEnum};
use sx_contracts::flags::{AfterCaptureTasks, FileExistAction};
use sx_kernel::{Command, CommandError, Ctx};
use sx_pipeline_plan::QuickTaskInfo;

use crate::state::TasksEnv;

/// What the after-capture pipeline needs from the application and task settings (`TaskSettings`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PipelineSettings {
    /// `AfterCaptureJob` bits.
    pub after_capture: u32,
    /// `AutoClearClipboard`.
    pub auto_clear_clipboard: bool,
    /// `UseAfterCaptureTasksDuringFileUpload`.
    pub use_after_capture_tasks_during_file_upload: bool,
    /// `TextTaskSaveAsFile`.
    pub text_task_save_as_file: bool,
    /// `TextFileExtension`: the extension of a text task's file (without the dot).
    pub text_file_extension: String,
    /// At least one external program is active.
    pub has_active_actions: bool,
    /// `ExternalPrograms` of the default task settings as the document spells them (a list of objects); the hook that runs
    /// the actions reads them from here. `null` until the document is read.
    pub external_programs: serde_json::Value,
    /// `ToolsSettings.ImageCombinerOptions` of the default task settings as the document spells them (an object); the combine
    /// actions of the task menu read them from here. `null` until the document is read or when it has none.
    pub combiner_options: serde_json::Value,
    /// Folder the captures are saved into.
    pub save_dir: String,
    /// `SaveImageSubFolderPattern`: a name pattern for a folder below `save_dir`; empty saves into `save_dir`.
    pub save_sub_folder_pattern: String,
    /// `OverrideScreenshotsFolder`: the captures go to `screenshots_folder` instead of `save_dir` and its sub-folder.
    pub override_screenshots_folder: bool,
    /// `ScreenshotsFolder`: a file-path name pattern that is the whole folder while the override is on and it is not empty.
    pub screenshots_folder: String,
    /// `ImageEffectPresets`: the presets as the document stores them (`{Name, Effects}` objects), in settings order.
    pub image_effect_presets: Vec<serde_json::Value>,
    /// `SelectedImageEffectPreset`: the index of the preset the effects step applies; one that names no preset applies none.
    pub selected_image_effect_preset: i64,
    /// `UseRandomImageEffect`: a random preset is applied instead of the selected one.
    pub use_random_image_effect: bool,
    /// `ShowImageEffectsWindowAfterCapture`: the effects window asks which preset to apply before the effects run.
    pub show_image_effects_window_after_capture: bool,
    /// Folder of the recovery copies (X2).
    pub recovery_dir: String,
    /// `FileExistAction`.
    pub file_exist_action: FileExistAction,
    /// `NameFormatPattern`.
    pub name_pattern: String,
    /// `NameFormatPatternActiveWindow`: the name pattern of a captured window.
    pub name_pattern_active_window: String,
    /// `ImageFormat` as stored.
    pub image_format: String,
    /// PNG bit depth name.
    pub png_bit_depth: String,
    /// PNG zlib level.
    pub png_compression_level: i32,
    /// `ImagePNGFilter` as stored (a number or a member name); `null` while the document has none.
    pub png_filter: serde_json::Value,
    /// JPEG quality.
    pub jpeg_quality: i32,
    /// `ImageJPEGSubsampling` as stored (a number or a member name); `null` while the document has none.
    pub jpeg_subsampling: serde_json::Value,
    /// GIF quality name (`ImageGIFQuality`).
    pub gif_quality: String,
    /// BMP bit depth name (`ImageBMPBitDepth`).
    pub bmp_bit_depth: String,
    /// `ImageAutoUseJPEG`.
    pub auto_use_jpeg: bool,
    /// `ImageAutoUseJPEGSize` in KB.
    pub auto_use_jpeg_size: u64,
    /// `ImageAutoJPEGQuality`.
    pub auto_jpeg_quality: bool,
    /// `PNGStripColorSpaceInformation`.
    pub strip_png_color_space: bool,
    /// Thumbnail width.
    pub thumbnail_width: i32,
    /// Thumbnail height.
    pub thumbnail_height: i32,
    /// Thumbnail name suffix.
    pub thumbnail_name: String,
    /// Only thumbnail images larger than the box.
    pub thumbnail_check_size: bool,
    /// Add finished tasks to the recent list.
    pub add_recent: bool,
    /// Play the completion sounds.
    pub play_sound: bool,
    /// Show the completion toast.
    pub show_toast: bool,
    /// `BalloonTipContentFormat`; empty shows the result.
    pub balloon_tip_content_format: String,
    /// `ClipboardContentFormat`; empty copies the result.
    pub clipboard_content_format: String,
    /// `AfterUploadTasks.CopyURLToClipboard`.
    pub copy_result_to_clipboard: bool,
    /// The notification part of the task settings (`GeneralSettings`, camelCase) the completion hands to the toast and
    /// the sounds; an empty object gives the original's defaults.
    pub notification: serde_json::Value,
}

impl Default for PipelineSettings {
    /// The defaults of the settings schema; the folders are empty until the shell sets them.
    fn default() -> Self {
        let prepare = PrepareSettings::default();
        Self {
            after_capture: 0,
            auto_clear_clipboard: true,
            use_after_capture_tasks_during_file_upload: false,
            text_task_save_as_file: false,
            text_file_extension: "txt".to_owned(),
            has_active_actions: false,
            external_programs: serde_json::Value::Null,
            combiner_options: serde_json::Value::Null,
            save_dir: String::new(),
            save_sub_folder_pattern: String::new(),
            override_screenshots_folder: false,
            screenshots_folder: String::new(),
            image_effect_presets: Vec::new(),
            selected_image_effect_preset: 0,
            use_random_image_effect: false,
            show_image_effects_window_after_capture: false,
            recovery_dir: String::new(),
            file_exist_action: FileExistAction::UniqueName,
            name_pattern: "Screenshot_%y-%mo-%d_%h-%mi-%s".to_owned(),
            name_pattern_active_window: "%pn_%y-%mo-%d_%h-%mi-%s".to_owned(),
            image_format: prepare.image_format,
            png_bit_depth: prepare.png_bit_depth,
            png_compression_level: prepare.png_compression_level,
            png_filter: serde_json::Value::Null,
            jpeg_quality: prepare.jpeg_quality,
            jpeg_subsampling: serde_json::Value::Null,
            gif_quality: prepare.gif_quality,
            bmp_bit_depth: prepare.bmp_bit_depth,
            auto_use_jpeg: prepare.auto_use_jpeg,
            auto_use_jpeg_size: prepare.auto_use_jpeg_size,
            auto_jpeg_quality: prepare.auto_jpeg_quality,
            strip_png_color_space: prepare.strip_png_color_space,
            thumbnail_width: 0,
            thumbnail_height: 0,
            thumbnail_name: "_thumbnail".to_owned(),
            thumbnail_check_size: false,
            add_recent: true,
            play_sound: true,
            show_toast: true,
            balloon_tip_content_format: String::new(),
            clipboard_content_format: String::new(),
            copy_result_to_clipboard: false,
            notification: serde_json::json!({}),
        }
    }
}

impl PipelineSettings {
    /// The after-capture flags.
    pub fn flags(&self) -> AfterCaptureTasks {
        AfterCaptureTasks::from_bits_truncate(self.after_capture)
    }

    /// The encoder settings.
    pub fn prepare(&self) -> PrepareSettings {
        PrepareSettings {
            image_format: self.image_format.clone(),
            png_bit_depth: self.png_bit_depth.clone(),
            png_compression_level: self.png_compression_level,
            png_filter: stored_enum(&self.png_filter),
            jpeg_quality: self.jpeg_quality,
            jpeg_subsampling: stored_enum(&self.jpeg_subsampling),
            gif_quality: self.gif_quality.clone(),
            bmp_bit_depth: self.bmp_bit_depth.clone(),
            auto_use_jpeg: self.auto_use_jpeg,
            auto_use_jpeg_size: self.auto_use_jpeg_size,
            auto_jpeg_quality: self.auto_jpeg_quality,
            strip_png_color_space: self.strip_png_color_space,
        }
    }
}

/// A stored opaque enum of the document: the whole number or the member name it was saved as; anything else is no value.
fn stored_enum(value: &serde_json::Value) -> Option<StoredEnum> {
    // The two shapes the settings file uses for these members
    match value {
        serde_json::Value::Number(n) => n.as_i64().map(StoredEnum::Number),
        serde_json::Value::String(name) => Some(StoredEnum::Name(name.clone())),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Array(_)
        | serde_json::Value::Object(_) => None,
    }
}

/// Replaces the pipeline settings.
pub struct ConfigurePipeline;

impl Command for ConfigurePipeline {
    const ID: &'static str = "tasks.configure_pipeline";
    type Params = PipelineSettings;
    type Output = ();

    fn metadata() -> sx_kernel::CommandMeta {
        meta_ui("cmd.tasks.configure_pipeline")
    }

    fn run(ctx: &mut Ctx, p: PipelineSettings) -> Result<(), CommandError> {
        // The handle the executors read; tasks planned later use the new values.
        ctx.read::<TasksEnv>()?.0.pipeline.configure(p);
        Ok(())
    }
}

/// A copy of `value` whose object keys start with a lower-case letter, at every depth: the task settings file spells
/// `ToastWindowDuration`, the notification settings read `toastWindowDuration`.
fn camel_keys(value: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    // Objects get new keys, lists pass through their items, scalars stay
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| {
                    let mut chars = key.chars();
                    // Only the first letter changes; an empty key stays empty
                    let camel = chars
                        .next()
                        .map_or_else(String::new, |first| first.to_lowercase().chain(chars).collect());
                    (camel, camel_keys(item))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(camel_keys).collect()),
        scalar @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => scalar.clone(),
    }
}

/// Takes what a task announces and clears from the application settings: the toast, sound and button members of
/// `DefaultTaskSettings.GeneralSettings`, and the toast text format and `AutoClearClipboard` of `AdvancedSettings`. A
/// document without them leaves `settings` as it is.
pub fn apply_completion_settings(settings: &mut PipelineSettings, config: &serde_json::Value) {
    let defaults = config.get("DefaultTaskSettings");
    // The general settings hold the notification members the toast and the sounds read
    if let Some(general) = defaults
        .and_then(|d| d.get("GeneralSettings"))
        .filter(|g| g.is_object())
    {
        settings.notification = camel_keys(general);
    }
    // The toast text format of the advanced settings
    if let Some(format) = defaults
        .and_then(|d| d.get("AdvancedSettings"))
        .and_then(|a| a.get("BalloonTipContentFormat"))
        .and_then(serde_json::Value::as_str)
    {
        settings.balloon_tip_content_format = format.to_owned();
    }
    // Whether a task that uploads empties the clipboard when it starts (`AutoClearClipboard`)
    if let Some(clear) = defaults
        .and_then(|d| d.get("AdvancedSettings"))
        .and_then(|a| a.get("AutoClearClipboard"))
        .and_then(serde_json::Value::as_bool)
    {
        settings.auto_clear_clipboard = clear;
    }
}

/// Takes the Actions list of the application settings (`DefaultTaskSettings.ExternalPrograms`): the list itself for the hook
/// that runs the programs, and whether one is active, which decides if `PerformActions` plans its step at all
/// (`$TS` `image-task-service.ts:459`: `(settings.externalPrograms ?? []).some((p) => p.isActive)`). A document without the
/// list means no actions.
pub fn apply_action_settings(settings: &mut PipelineSettings, config: &serde_json::Value) {
    // The list is kept as the document spells it; a missing list or a member that is not a list means no programs
    let programs = config
        .get("DefaultTaskSettings")
        .and_then(|d| d.get("ExternalPrograms"))
        .filter(|list| list.is_array())
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    // One active program is enough: an entry whose `IsActive` is not `true` (missing, null or any other value) is off
    settings.has_active_actions = programs.as_array().is_some_and(|list| {
        list.iter()
            .any(|p| p.get("IsActive").and_then(serde_json::Value::as_bool) == Some(true))
    });
    settings.external_programs = programs;
}

/// Takes the image combiner options of the application settings (`DefaultTaskSettings.ToolsSettings.ImageCombinerOptions`) for
/// the combine actions of the task menu (`$TS` `index.ts:545-548`). A document without them, or with something that is no
/// object there, leaves `null`, which the combine reads as the default options.
pub fn apply_combiner_settings(settings: &mut PipelineSettings, config: &serde_json::Value) {
    // Down to the options: a missing level or a member that is no object means nothing is saved
    settings.combiner_options = config
        .get("DefaultTaskSettings")
        .and_then(|d| d.get("ToolsSettings"))
        .and_then(|t| t.get("ImageCombinerOptions"))
        .filter(|options| options.is_object())
        .cloned()
        .unwrap_or(serde_json::Value::Null);
}

/// The quick task presets of the application settings (`QuickTaskPresets`), in their stored order with the dividers
/// (presets without tasks) in place; a document without the list gives none.
pub fn quick_task_presets_of(config: &serde_json::Value) -> Vec<QuickTaskInfo> {
    // The text of one member of a preset, empty when missing
    let text = |preset: &serde_json::Value, key: &str| {
        preset
            .get(key)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    config
        .get("QuickTaskPresets")
        .and_then(serde_json::Value::as_array)
        .map(|list| {
            list.iter()
                .map(|preset| QuickTaskInfo {
                    // An empty name is no name: the menu then spells the tasks out
                    name: Some(text(preset, "Name")).filter(|n| !n.is_empty()),
                    after_capture_tasks: text(preset, "AfterCaptureTasks"),
                    after_upload_tasks: text(preset, "AfterUploadTasks"),
                })
                .collect()
        })
        .unwrap_or_default()
}
