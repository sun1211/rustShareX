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
//! followed here too, and so is the application's `DisableUpload`.

use super::UploadSettings;
use crate::pipeline::store::Pipeline;
use serde_json::Value;
use sx_contracts::flags::AfterCaptureTasks;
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

/// The uploader filters (`UploadSettings.UploaderFilters`: `Uploader` and `Extensions` of each), a document without the
/// list gives none.
fn filters(root: &Value) -> Vec<UploaderFilterRule> {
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
    .unwrap_or_default()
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
    let d = UploadSettings::default();
    UploadSettings {
        filters: filters(root),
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
        auto_shorten_url_length: usize::try_from(number(root, &advanced_of("AutoShortenURLLength"), 0))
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
        ..d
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
    // The settings members the two patterns go to, in the order `name_patterns` lists them
    let targets = [
        &mut settings.name_pattern,
        &mut settings.name_pattern_active_window,
    ];
    // One pattern at a time
    for (index, target) in targets.into_iter().enumerate() {
        // A pattern the document has, at the first reading or when it changed since the last document
        if let Some(pattern) = &after[index]
            && before.as_ref().is_none_or(|b| b[index] != after[index])
        {
            *target = pattern.clone();
        }
    }
    pipe.configure(settings);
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

/// Takes the members of the application document `config` over into the upload step. A member that differs from the one
/// in `previous` (the document the last call followed) is set; with no `previous` every member is. A member that did
/// not change keeps the value the step holds, so a command that set it (`tasks.configure_upload`) stays in force until
/// the document edits that member. The capture file name patterns follow the same way.
pub fn follow_document(pipe: &Pipeline, previous: Option<&Value>, config: &Value) {
    // The capture names do not depend on the upload step
    follow_name_patterns(pipe, previous, config);
    follow_name_counter(pipe, previous, config);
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
