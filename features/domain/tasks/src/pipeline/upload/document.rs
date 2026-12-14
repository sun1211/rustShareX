//! The members of the application document the upload step and the clipboard clearing follow: what an edit of the
//! settings changes for the tasks that start after it.
//!
//! Original: the `TaskSettings` members `WorkerTask` reads while it uploads. Ported from: `$TS` `upload-service.ts` and
//! `upload-tasks-service.ts` (`taskSettings.uploadSettings`, `taskSettings.advancedSettings`, `application.*`), read here
//! from the application document in its own spelling (`DefaultTaskSettings.UploadSettings.URLRegexReplace`).
//!
//! The destinations (image, text, file) are not read here, except the image and text file destinations:
//! [`super::follow_settings`] follows the others. The workflow overrides (`OverrideFTP`, `FTPIndex`,
//! `OverrideCustomUploader`, `CustomUploaderIndex`) are read here as the task settings' own members. The capture file name
//! patterns (`NameFormatPattern`, `NameFormatPatternActiveWindow`) belong to the pipeline that names the captures and are
//! followed here too, and so are the Image and Advanced pages' members the capture pipeline encodes and saves with, and the
//! application's `DisableUpload`.

use super::UploadSettings;
use crate::pipeline::PipelineSettings;
use crate::pipeline::store::Pipeline;
use serde_json::Value;
use sx_contracts::flags::{AfterCaptureTasks, FileExistAction};
use sx_pipeline_plan::{
    UploaderFilterRule, decode_after_capture, decode_after_capture_mask, decode_after_upload,
    decode_after_upload_mask,
};

/// The member of `root` at `path`, `None` when any step of the path is missing.
fn at<'a>(root: &'a Value, path: &[&str]) -> Option<&'a Value> {
    // Walk one key per step; a missing key or a non-object ends the walk
    path.iter().try_fold(root, |node, key| node.get(*key))
}

/// A switch of the document, `fallback` when it is missing or not a switch.
fn flag(root: &Value, path: &[&str], fallback: bool) -> bool {
    at(root, path).and_then(Value::as_bool).unwrap_or(fallback)
}

/// A text of the document, `fallback` when it is missing or not a text.
fn text(root: &Value, path: &[&str], fallback: &str) -> String {
    at(root, path)
        .and_then(Value::as_str)
        .map_or_else(|| fallback.to_owned(), str::to_owned)
}

/// A whole number of the document, `fallback` when it is missing or not a number.
fn number(root: &Value, path: &[&str], fallback: i64) -> i64 {
    at(root, path).and_then(Value::as_i64).unwrap_or(fallback)
}

/// A list of texts of the document, `fallback` when it is missing or not a list; entries that are no text are dropped.
fn texts(root: &Value, path: &[&str], fallback: &[String]) -> Vec<String> {
    at(root, path).and_then(Value::as_array).map_or_else(
        || fallback.to_vec(),
        |items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        },
    )
}

/// The uploader filters (`UploadSettings.UploaderFilters`: `Uploader` and `Extensions` of each), `fallback` when the
/// document has no list.
fn filters(root: &Value, fallback: &[UploaderFilterRule]) -> Vec<UploaderFilterRule> {
    at(
        root,
        &["DefaultTaskSettings", "UploadSettings", "UploaderFilters"],
    )
    .and_then(Value::as_array)
    .map(|rules| {
        rules
            .iter()
            .map(|rule| UploaderFilterRule {
                service: text(rule, &["Uploader"], ""),
                extensions: texts(rule, &["Extensions"], &[]),
            })
            .collect()
    })
    .unwrap_or_else(|| fallback.to_vec())
}

/// The after-upload flags (`AfterUploadJob`): the flag names of the document, or a numeric mask; `fallback` when the
/// document has none.
fn after_upload_bits(root: &Value, fallback: u32) -> u32 {
    // The document spells the flags as text; a mask is accepted like the capture settings accept one
    match at(root, &["DefaultTaskSettings", "AfterUploadJob"]) {
        Some(Value::String(names)) => decode_after_upload(names).bits(),
        Some(Value::Number(mask)) => mask
            .as_u64()
            .map_or(fallback, |m| decode_after_upload_mask(m).bits()),
        Some(Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_)) | None => fallback,
    }
}

/// Whether the default after-capture tasks (`AfterCaptureJob`) include the destination window (`ShowBeforeUploadWindow`);
/// `fallback` when the document has none.
fn before_upload_window(root: &Value, fallback: bool) -> bool {
    // The document spells the flags as text; a mask is accepted like the capture settings accept one
    match at(root, &["DefaultTaskSettings", "AfterCaptureJob"]) {
        Some(Value::String(names)) => {
            decode_after_capture(names).contains(AfterCaptureTasks::SHOW_BEFORE_UPLOAD_WINDOW)
        }
        Some(Value::Number(mask)) => mask.as_u64().map_or(fallback, |m| {
            decode_after_capture_mask(m).contains(AfterCaptureTasks::SHOW_BEFORE_UPLOAD_WINDOW)
        }),
        Some(Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_)) | None => fallback,
    }
}

/// The user's clipboard formats (`ClipboardContentFormats`: `Description` and `Format` of each), `fallback` when the document
/// has no list.
fn clipboard_formats(root: &Value, fallback: &[(String, String)]) -> Vec<(String, String)> {
    at(root, &["ClipboardContentFormats"])
        .and_then(Value::as_array)
        .map_or_else(
            || fallback.to_vec(),
            |formats| {
                formats
                    .iter()
                    .map(|format| (text(format, &["Description"], ""), text(format, &["Format"], "")))
                    .collect()
            },
        )
}

/// The path of a member of the task settings themselves (`DefaultTaskSettings`).
fn task_of(name: &str) -> [&str; 2] {
    ["DefaultTaskSettings", name]
}

/// The path of a member of the task settings' upload settings.
fn upload_of(name: &str) -> [&str; 3] {
    ["DefaultTaskSettings", "UploadSettings", name]
}

/// The path of a member of the task settings' advanced settings.
fn advanced_of(name: &str) -> [&str; 3] {
    ["DefaultTaskSettings", "AdvancedSettings", name]
}

/// The upload step's members the document gives; a member the document lacks keeps the step's own default.
fn read(root: &Value) -> UploadSettings {
    read_over(root, &UploadSettings::default())
}

/// The upload step's members `root` gives on top of `d`: a member `root` lacks, or has in the wrong kind, keeps `d`'s value.
fn read_over(root: &Value, d: &UploadSettings) -> UploadSettings {
    UploadSettings {
        filters: filters(root, &d.filters),
        // The upload switch is an application setting, not a task setting (`$TS` `application.disableUpload`)
        disable_upload: flag(root, &["DisableUpload"], d.disable_upload),
        // The retry count is an application setting, not a task setting
        max_upload_fail_retry: number(root, &["MaxUploadFailRetry"], d.max_upload_fail_retry),
        replace_problematic: flag(
            root,
            &upload_of("FileUploadReplaceProblematicCharacters"),
            d.replace_problematic,
        ),
        after_upload: after_upload_bits(root, d.after_upload),
        url_regex_replace: flag(root, &upload_of("URLRegexReplace"), d.url_regex_replace),
        url_regex_replace_pattern: text(
            root,
            &upload_of("URLRegexReplacePattern"),
            &d.url_regex_replace_pattern,
        ),
        url_regex_replace_replacement: text(
            root,
            &upload_of("URLRegexReplaceReplacement"),
            &d.url_regex_replace_replacement,
        ),
        result_force_https: flag(root, &advanced_of("ResultForceHTTPS"), d.result_force_https),
        // A negative length is "off", like the original's `int` read as `> 0`
        auto_shorten_url_length: usize::try_from(number(
            root,
            &advanced_of("AutoShortenURLLength"),
            i64::try_from(d.auto_shorten_url_length).unwrap_or(0),
        ))
        .unwrap_or(0),
        shortener_destination: text(
            root,
            &["DefaultTaskSettings", "URLShortenerDestination"],
            &d.shortener_destination,
        ),
        sharing_destination: text(
            root,
            &["DefaultTaskSettings", "URLSharingServiceDestination"],
            &d.sharing_destination,
        ),
        // Original: `TaskSettings.OverrideCustomUploader` / `CustomUploaderIndex` / `OverrideFTP` / `FTPIndex` sit on the task
        // settings themselves, not in the upload or advanced groups; a workflow that overrides picks that uploader and account
        override_custom_uploader: flag(
            root,
            &task_of("OverrideCustomUploader"),
            d.override_custom_uploader,
        ),
        custom_uploader_index: number(root, &task_of("CustomUploaderIndex"), d.custom_uploader_index),
        override_ftp: flag(root, &task_of("OverrideFTP"), d.override_ftp),
        ftp_index: number(root, &task_of("FTPIndex"), d.ftp_index),
        use_name_pattern: flag(root, &upload_of("FileUploadUseNamePattern"), d.use_name_pattern),
        name_pattern: text(root, &upload_of("NameFormatPattern"), &d.name_pattern),
        image_extensions: texts(root, &advanced_of("ImageExtensions"), &d.image_extensions),
        text_extensions: texts(root, &advanced_of("TextExtensions"), &d.text_extensions),
        early_copy_url: flag(root, &advanced_of("EarlyCopyURL"), d.early_copy_url),
        file_dialog_folder: text(root, &["FileUploadDefaultDirectory"], &d.file_dialog_folder),
        show_clipboard_viewer: flag(root, &["ShowClipboardContentViewer"], d.show_clipboard_viewer),
        // The large-file limit counts MB, or MiB with `BinaryUnits`; 0 turns the warning off
        show_large_file_size_warning: at(root, &["ShowLargeFileSizeWarning"])
            .and_then(Value::as_f64)
            .unwrap_or(d.show_large_file_size_warning),
        binary_units: flag(root, &["BinaryUnits"], d.binary_units),
        show_multi_upload_warning: flag(root, &["ShowMultiUploadWarning"], d.show_multi_upload_warning),
        show_before_upload_window: before_upload_window(root, d.show_before_upload_window),
        clipboard_formats: clipboard_formats(root, &d.clipboard_formats),
        auto_close_after_upload_form: flag(
            root,
            &advanced_of("AutoCloseAfterUploadForm"),
            d.auto_close_after_upload_form,
        ),
        ..d.clone()
    }
}

/// The file name patterns of the document (`UploadSettings.NameFormatPattern`, then `NameFormatPatternActiveWindow`); a
/// pattern the document lacks is `None`.
fn name_patterns(root: &Value) -> [Option<String>; 2] {
    ["NameFormatPattern", "NameFormatPatternActiveWindow"].map(|member| {
        at(root, &upload_of(member))
            .and_then(Value::as_str)
            .map(str::to_owned)
    })
}

/// The file destination of a data type (`ImageFileDestination` or `TextFileDestination`, the one behind "File uploader"),
/// `None` when the document lacks it.
fn file_destination_of(root: &Value, member: &str) -> Option<String> {
    at(root, &task_of(member))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Takes the file destination `member` of the document over into `live` when the document has it and it differs from the last
/// one followed (a document without it keeps the destination the step holds).
fn follow_file_destination(config: &Value, previous: Option<&Value>, member: &str, live: &mut String) {
    // Only a member the document has, and only when it changed since the last reading
    if let Some(name) = file_destination_of(config, member)
        && previous.and_then(|p| file_destination_of(p, member)).as_ref() != Some(&name)
    {
        *live = name;
    }
}

/// Takes the file name patterns of the document over into the pipeline that names the captures (original:
/// `TaskHelpers.GetFileName` reads `TaskSettings.UploadSettings.NameFormatPattern`; `$TS` `nameFor`). Like the upload
/// members, a pattern is set at the first reading and when it differs from the last one followed, so a pattern a command
/// set (`tasks.configure_pipeline`) stays in force until the document edits it.
fn follow_name_patterns(pipe: &Pipeline, previous: Option<&Value>, config: &Value) {
    let (after, before) = (name_patterns(config), previous.map(name_patterns));
    let mut settings = pipe.settings();
    apply_name_patterns(&mut settings, &after, before.as_ref());
    pipe.configure(settings);
}

/// Copies each pattern `after` has into `settings`, at the first reading (`before` is `None`) or when it differs from the one
/// in `before`.
fn apply_name_patterns(
    settings: &mut PipelineSettings,
    after: &[Option<String>; 2],
    before: Option<&[Option<String>; 2]>,
) {
    // The settings members the two patterns go to, in the order `name_patterns` lists them
    let targets = [
        &mut settings.name_pattern,
        &mut settings.name_pattern_active_window,
    ];
    // One pattern at a time
    for (index, target) in targets.into_iter().enumerate() {
        // A pattern the document has, at the first reading or when it changed since the last document
        if let Some(pattern) = &after[index]
            && before.is_none_or(|b| b[index] != after[index])
        {
            *target = pattern.clone();
        }
    }
}

/// The path of a member of the task settings' image settings (`TaskSettingsImage`).
fn image_of(name: &str) -> [&str; 3] {
    ["DefaultTaskSettings", "ImageSettings", name]
}

/// The members of the Image and Advanced pages the capture pipeline follows; a member the document lacks is `None` and
/// leaves the pipeline's value alone.
#[derive(Clone, Debug, Default, PartialEq)]
struct FileSettings {
    image_format: Option<String>,
    png_bit_depth: Option<String>,
    png_compression_level: Option<i32>,
    png_filter: Option<Value>,
    jpeg_quality: Option<i32>,
    jpeg_subsampling: Option<Value>,
    gif_quality: Option<String>,
    bmp_bit_depth: Option<String>,
    auto_use_jpeg: Option<bool>,
    auto_use_jpeg_size: Option<u64>,
    auto_jpeg_quality: Option<bool>,
    strip_png_color_space: Option<bool>,
    thumbnail_width: Option<i32>,
    thumbnail_height: Option<i32>,
    thumbnail_name: Option<String>,
    thumbnail_check_size: Option<bool>,
    file_exist_action: Option<FileExistAction>,
    use_after_capture_tasks_during_file_upload: Option<bool>,
    text_task_save_as_file: Option<bool>,
    text_file_extension: Option<String>,
    override_screenshots_folder: Option<bool>,
    screenshots_folder: Option<String>,
    image_effect_presets: Option<Vec<Value>>,
    selected_image_effect_preset: Option<i64>,
    use_random_image_effect: Option<bool>,
    show_image_effects_window_after_capture: Option<bool>,
}

/// An opaque enum member (`ImagePNGFilter`, `ImageJPEGSubsampling`): the whole number or the member name; any other kind of
/// value is no value.
fn stored_enum(root: &Value, path: &[&str]) -> Option<Value> {
    at(root, path)
        .filter(|v| v.as_i64().is_some() || v.is_string())
        .cloned()
}

/// The Image and Advanced members of the document (`$TS` `ImagePipelineService` reads `taskSettings.imageSettings` and
/// `taskSettings.advancedSettings` per task).
fn file_settings(root: &Value) -> FileSettings {
    // Each reader answers `None` for a member that is missing or has the wrong kind
    let text = |path: &[&str]| at(root, path).and_then(Value::as_str).map(str::to_owned);
    let flag = |path: &[&str]| at(root, path).and_then(Value::as_bool);
    let int = |path: &[&str]| {
        at(root, path)
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
    };
    FileSettings {
        image_format: text(&image_of("ImageFormat")),
        png_bit_depth: text(&image_of("ImagePNGBitDepth")),
        png_compression_level: int(&image_of("ImagePNGCompressionLevel")),
        png_filter: stored_enum(root, &image_of("ImagePNGFilter")),
        jpeg_quality: int(&image_of("ImageJPEGQuality")),
        jpeg_subsampling: stored_enum(root, &image_of("ImageJPEGSubsampling")),
        gif_quality: text(&image_of("ImageGIFQuality")),
        bmp_bit_depth: text(&image_of("ImageBMPBitDepth")),
        auto_use_jpeg: flag(&image_of("ImageAutoUseJPEG")),
        auto_use_jpeg_size: at(root, &image_of("ImageAutoUseJPEGSize")).and_then(Value::as_u64),
        auto_jpeg_quality: flag(&image_of("ImageAutoJPEGQuality")),
        // An application setting, not a task setting (`ApplicationConfig.PNGStripColorSpaceInformation`)
        strip_png_color_space: flag(&["PNGStripColorSpaceInformation"]),
        thumbnail_width: int(&image_of("ThumbnailWidth")),
        thumbnail_height: int(&image_of("ThumbnailHeight")),
        thumbnail_name: text(&image_of("ThumbnailName")),
        thumbnail_check_size: flag(&image_of("ThumbnailCheckSize")),
        // The document spells the action by its name (`Ask`, `Overwrite`, `UniqueName`, `Cancel`)
        file_exist_action: text(&image_of("FileExistAction"))
            .and_then(|name| serde_json::from_value(Value::String(name)).ok()),
        use_after_capture_tasks_during_file_upload: flag(&advanced_of(
            "UseAfterCaptureTasksDuringFileUpload",
        )),
        text_task_save_as_file: flag(&advanced_of("TextTaskSaveAsFile")),
        text_file_extension: text(&advanced_of("TextFileExtension")),
        // Members of the task settings themselves (`TaskSettings.OverrideScreenshotsFolder` / `ScreenshotsFolder`)
        override_screenshots_folder: flag(&task_of("OverrideScreenshotsFolder")),
        screenshots_folder: text(&task_of("ScreenshotsFolder")),
        // The image effects members of the Image page; the list is kept as the document spells it
        image_effect_presets: at(root, &image_of("ImageEffectPresets"))
            .and_then(Value::as_array)
            .cloned(),
        selected_image_effect_preset: at(root, &image_of("SelectedImageEffectPreset"))
            .and_then(Value::as_i64),
        use_random_image_effect: flag(&image_of("UseRandomImageEffect")),
        show_image_effects_window_after_capture: flag(&image_of("ShowImageEffectsWindowAfterCapture")),
    }
}

/// Takes the Image and Advanced members of the document over into the pipeline that encodes and saves the captures
/// (original: `TaskHelpers.SaveImageAsFile` and the thumbnail step read `TaskSettings.ImageSettings`; `$TS`
/// `ImagePipelineService`). Like the name patterns, a member is set at the first reading and when it differs from the last
/// one followed, so a value a command set (`tasks.configure_pipeline`) stays in force until the document edits that member.
fn follow_file_settings(pipe: &Pipeline, previous: Option<&Value>, config: &Value) {
    let (after, before) = (file_settings(config), previous.map(file_settings));
    let mut settings = pipe.settings();
    apply_file_settings(&mut settings, &after, before.as_ref());
    pipe.configure(settings);
}

/// Copies each member `after` has into `settings`, at the first reading (`before` is `None`) or when it differs from the one
/// in `before`.
fn apply_file_settings(settings: &mut PipelineSettings, after: &FileSettings, before: Option<&FileSettings>) {
    // Copies each listed member the document has, at the first reading or when it changed since the last document
    macro_rules! follow {
        ($($member:ident),+ $(,)?) => {$(
            if let Some(value) = &after.$member
                && before.is_none_or(|b| b.$member != after.$member)
            {
                settings.$member = value.clone();
            }
        )+};
    }
    follow!(
        image_format,
        png_bit_depth,
        png_compression_level,
        png_filter,
        jpeg_quality,
        jpeg_subsampling,
        gif_quality,
        bmp_bit_depth,
        auto_use_jpeg,
        auto_use_jpeg_size,
        auto_jpeg_quality,
        strip_png_color_space,
        thumbnail_width,
        thumbnail_height,
        thumbnail_name,
        thumbnail_check_size,
        file_exist_action,
        use_after_capture_tasks_during_file_upload,
        text_task_save_as_file,
        text_file_extension,
        override_screenshots_folder,
        screenshots_folder,
        image_effect_presets,
        selected_image_effect_preset,
        use_random_image_effect,
        show_image_effects_window_after_capture,
    );
}

/// The stored `%i` counter of the document (`NameParserAutoIncrementNumber`), `None` when the document lacks it or it is not a
/// whole number.
fn name_counter(root: &Value) -> Option<i64> {
    root.get("NameParserAutoIncrementNumber").and_then(Value::as_i64)
}

/// Takes the `%i` counter of the document over into the pipeline that names the captures (original: `TaskHelpers.GetFileName`
/// seeds the `NameParser` with `NameParserAutoIncrementNumber`; `$TS` `nameFor`). Like the patterns, it is read at the first
/// document and when it differs from the last one followed; the pipeline itself saves every number it uses back into the
/// document, and takes no change of the document that is only that.
fn follow_name_counter(pipe: &Pipeline, previous: Option<&Value>, config: &Value) {
    // A document without the counter keeps the one the pipeline holds
    let Some(number) = name_counter(config) else {
        return;
    };
    // A first reading, or a number that differs from the last document's
    if previous.and_then(name_counter) != Some(number) {
        pipe.follow_counter(number);
    }
}

/// The pipeline settings of one task: `base` with the members the task's own effective settings name (ADR 0023). The object is
/// read where the document keeps the same members (`ImageSettings`, `UploadSettings`, `AdvancedSettings`), so it is wrapped
/// under `DefaultTaskSettings` for the readers above. A member the task lacks, or has in the wrong kind, keeps `base`'s value,
/// and so does every member that is no task setting (the save folder, the after-capture flags).
pub fn overlay_task_settings(base: &PipelineSettings, task: &Value) -> PipelineSettings {
    // The readers look under `DefaultTaskSettings`; a task settings object has the same members one level up
    let wrapped = serde_json::json!({ "DefaultTaskSettings": task });
    let mut settings = base.clone();
    // No earlier reading to compare with: every member the task names is taken
    apply_name_patterns(&mut settings, &name_patterns(&wrapped), None);
    apply_file_settings(&mut settings, &file_settings(&wrapped), None);
    settings
}

/// The upload step's settings for one task: `base` with the members the task's own effective settings name (ADR 0023): the
/// destinations, the after-upload tasks, the FTP and custom uploader overrides, the `UploadSettings` group and the upload
/// members of `AdvancedSettings`. The object is wrapped under `DefaultTaskSettings` for the reader of the document. A member
/// the task lacks, or has in the wrong kind (or, for a destination, empty), keeps `base`'s value, and so does every
/// application-wide member (`DisableUpload`, `MaxUploadFailRetry`, the warnings, the clipboard formats): they are no task
/// settings, so the wrapped object never has them.
pub fn overlay_upload_settings(base: &UploadSettings, task: &Value) -> UploadSettings {
    // The reader looks under `DefaultTaskSettings`; a task settings object has the same members one level up
    let wrapped = serde_json::json!({ "DefaultTaskSettings": task });
    let mut settings = read_over(&wrapped, base);
    // The destinations are plain members of the task settings (the document's own view reads them for the defaults)
    for (member, slot) in [
        ("ImageDestination", &mut settings.destinations.image_destination),
        (
            "ImageFileDestination",
            &mut settings.destinations.image_file_destination,
        ),
        ("TextDestination", &mut settings.destinations.text_destination),
        (
            "TextFileDestination",
            &mut settings.destinations.text_file_destination,
        ),
        ("FileDestination", &mut settings.destinations.file_destination),
    ] {
        // An empty name is "none chosen", not a destination
        if let Some(name) = at(&wrapped, &task_of(member))
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
        {
            *slot = name.to_owned();
        }
    }
    settings
}

/// Takes the members of the application document `config` over into the upload step. A member that differs from the one
/// in `previous` (the document the last call followed) is set; with no `previous` every member is. A member that did
/// not change keeps the value the step holds, so a command that set it (`tasks.configure_upload`) stays in force until
/// the document edits that member. The capture file name patterns follow the same way.
pub fn follow_document(pipe: &Pipeline, previous: Option<&Value>, config: &Value) {
    // The capture names do not depend on the upload step
    follow_name_patterns(pipe, previous, config);
    follow_name_counter(pipe, previous, config);
    follow_file_settings(pipe, previous, config);
    // Without the upload step there is nothing to set
    let Some(up) = pipe.upload_pipeline() else {
        return;
    };
    let after = read(config);
    let before = previous.map(read);
    let mut live = up.settings();
    // Copies each listed member whose document value changed (every one at the first reading)
    macro_rules! follow {
        ($($member:ident),+ $(,)?) => {$(
            // A first reading, or a document member that differs from the last one followed
            if before.as_ref().is_none_or(|b| b.$member != after.$member) {
                live.$member = after.$member.clone();
            }
        )+};
    }
    follow!(
        filters,
        disable_upload,
        max_upload_fail_retry,
        replace_problematic,
        after_upload,
        url_regex_replace,
        url_regex_replace_pattern,
        url_regex_replace_replacement,
        result_force_https,
        auto_shorten_url_length,
        shortener_destination,
        sharing_destination,
        override_custom_uploader,
        custom_uploader_index,
        override_ftp,
        ftp_index,
        use_name_pattern,
        name_pattern,
        image_extensions,
        text_extensions,
        early_copy_url,
        file_dialog_folder,
        show_clipboard_viewer,
        show_large_file_size_warning,
        binary_units,
        show_multi_upload_warning,
        show_before_upload_window,
        clipboard_formats,
        auto_close_after_upload_form,
    );
    // Original: `TaskSettings.GetFileDestinationByDataType` reads `ImageFileDestination` for a picture and `TextFileDestination`
    // for a text sent through the file uploader. They live inside `destinations`, whose other members the settings view owns,
    // so only these two follow
    follow_file_destination(
        config,
        previous,
        "ImageFileDestination",
        &mut live.destinations.image_file_destination,
    );
    follow_file_destination(
        config,
        previous,
        "TextFileDestination",
        &mut live.destinations.text_file_destination,
    );
    up.configure(live);
}
