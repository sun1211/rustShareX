//! Version-gated migrations over the normalised tree (flow 02 §9).
//!
//! They run on the value the lenient reader produced, so every key they touch exists or is skipped.
//!
//! Original: `ApplicationConfig`/`TaskSettings` `Migrate`-style code in `SettingManager.cs`. Ported from:
//! `$TS packages/core/src/features/settings/migrations.ts`.

use crate::default_value;
use crate::versions::is_upgrade_from;
use sx_sharex_json::Value;

/// What the migrations need to know about the running build.
#[derive(Clone, Debug)]
pub struct MigrationContext {
    /// The parity ShareX version the build reports (D17).
    pub current_version: String,
    /// Policy `DisableUpload`: the upload flag is removed from after-capture tasks.
    pub disable_upload: bool,
    /// The OS is 64-bit.
    pub is_64_bit: bool,
}

/// The `HotkeyRepeatLimit` floor.
const MIN_HOTKEY_REPEAT_LIMIT: i64 = 200;

/// Migrates a normalised `ApplicationConfig` in place.
pub fn migrate_application_config(config: &mut Value, ctx: &MigrationContext) {
    let stored = stored_version(config);
    let stored = stored.as_deref();
    // Only an object can be migrated
    let Some(object) = config.as_object_mut() else {
        // Nothing to migrate
        return;
    };
    // The default task settings carry the per-task migrations
    if let Some(task) = object.get_mut("DefaultTaskSettings") {
        // Policy first: no after-capture upload under DisableUpload
        if ctx.disable_upload {
            strip_upload_from_after_capture(task);
        }
        // 14.1.2: a 32-bit OS cannot use the bundled FFmpeg, so a configured custom path must be used
        if !ctx.is_64_bit && is_upgrade_from(stored, &ctx.current_version, "14.1.2") {
            force_custom_ffmpeg_path(task);
        }
        // 15.0.1: scrolling capture options changed shape and the FFmpeg source names changed
        if is_upgrade_from(stored, &ctx.current_version, "15.0.1") {
            reset_15_0_1(task);
        }
    }
    // 16.0.2: the pre-release checkbox became the update channel
    let pre_release = object.get("CheckPreReleaseUpdates").and_then(Value::as_bool);
    // Only a file written before 16.0.2 with the box ticked switches channel
    if pre_release == Some(true) && is_upgrade_from(stored, &ctx.current_version, "16.0.2") {
        object.insert("UpdateChannel", Value::from("PreRelease"));
    }
    // The repeat limit has a floor, always
    if let Some(limit) = object.get("HotkeyRepeatLimit").and_then(Value::as_f64) {
        object.insert(
            "HotkeyRepeatLimit",
            Value::from(clamp_hotkey_repeat_limit(limit as i64)),
        );
    }
}

/// Migrates a normalised `HotkeysConfig` in place: every workflow's task settings get the task migrations.
pub fn migrate_hotkeys_config(config: &mut Value, ctx: &MigrationContext) {
    let stored = stored_version(config);
    let stored = stored.as_deref();
    // A file without a workflow list has nothing to migrate
    let Some(Value::Array(items)) = config
        .as_object_mut()
        .and_then(|object| object.get_mut("Hotkeys"))
    else {
        // Nothing to migrate
        return;
    };
    // Each workflow carries its own task settings
    for item in items {
        // A workflow without task settings (null) has nothing to migrate
        let Some(task) = item
            .as_object_mut()
            .and_then(|object| object.get_mut("TaskSettings"))
        else {
            continue;
        };
        // Only an object can be migrated
        if task.as_object().is_none() {
            continue;
        }
        // The same two migrations as the default task settings
        if ctx.disable_upload {
            strip_upload_from_after_capture(task);
        }
        // 15.0.1 applies to every workflow written before it
        if is_upgrade_from(stored, &ctx.current_version, "15.0.1") {
            reset_15_0_1(task);
        }
    }
}

/// Removes `UploadImageToHost` from a task's `AfterCaptureJob`; an empty result is `None`.
pub fn strip_upload_from_after_capture(task: &mut Value) {
    // Only an object with a text job can be stripped
    let Some(object) = task.as_object_mut() else {
        // Nothing to strip
        return;
    };
    // A task without a text job has nothing to strip
    let Some(text) = object.get("AfterCaptureJob").and_then(Value::as_str) else {
        // Nothing to strip
        return;
    };
    let tokens: Vec<&str> = text.split(',').map(str::trim).collect();
    // Nothing to strip: keep the stored text as it is
    if !tokens.contains(&"UploadImageToHost") {
        return;
    }
    let mut kept: Vec<&str> = tokens
        .into_iter()
        .filter(|token| *token != "UploadImageToHost")
        .collect();
    // `Enum.ToString` writes the remaining flags in ascending value order; a name the enum does not know keeps the text
    if let Some(def) = crate::enum_def("AfterCaptureTasks") {
        let rank = |token: &str| {
            def.members
                .iter()
                .position(|member| member.eq_ignore_ascii_case(token))
                .and_then(|at| def.values.get(at).map(|value| (*value, def.members[at])))
        };
        // Only a fully known list can be put in canonical order
        if kept.iter().all(|token| rank(token).is_some()) {
            kept.sort_by_key(|token| rank(token).map(|(value, _)| value));
            kept = kept
                .iter()
                .filter_map(|token| rank(token).map(|(_, name)| name))
                .collect();
        }
    }
    // No flag left is `None`, never an empty string
    let joined = if kept.is_empty() {
        "None".to_owned()
    } else {
        kept.join(", ")
    };
    object.insert("AfterCaptureJob", Value::from(joined));
}

/// Normalises the FFmpeg source names the older versions wrote.
pub fn fix_ffmpeg_sources(options: &mut Value) {
    // Only an object has sources
    let Some(object) = options.as_object_mut() else {
        // Nothing to fix
        return;
    };
    // The video source: "none" means no source, "gdi grab" is `gdigrab`
    let video = object
        .get("VideoSource")
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase);
    // Only the two old spellings change
    match video.as_deref() {
        Some("none") => object.insert("VideoSource", Value::from("")),
        Some("gdi grab") => object.insert("VideoSource", Value::from("gdigrab")),
        Some(_) | None => {}
    }
    // The audio source: "none" means no source
    let audio = object
        .get("AudioSource")
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase);
    // Only the old spelling changes
    if audio.as_deref() == Some("none") {
        object.insert("AudioSource", Value::from(""));
    }
}

/// Clamps `HotkeyRepeatLimit` to at least 200.
pub fn clamp_hotkey_repeat_limit(value: i64) -> i64 {
    value.max(MIN_HOTKEY_REPEAT_LIMIT)
}

/// The stored `ApplicationVersion`, when it is a string.
fn stored_version(config: &Value) -> Option<String> {
    config
        .as_object()
        .and_then(|object| object.get("ApplicationVersion"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// 14.1.2: with a custom FFmpeg CLI path set, force `OverrideCLIPath`.
fn force_custom_ffmpeg_path(task: &mut Value) {
    // A task without FFmpeg options has nothing to force
    let Some(options) = ffmpeg_options(task) else {
        // Nothing to force
        return;
    };
    let has_path = options
        .as_object()
        .and_then(|object| object.get("CLIPath"))
        .and_then(Value::as_str)
        .is_some_and(|path| !path.is_empty());
    // Only a configured path is forced
    if has_path && let Some(object) = options.as_object_mut() {
        object.insert("OverrideCLIPath", Value::Bool(true));
    }
}

/// 15.0.1: reset the scrolling capture options and fix the FFmpeg source names.
fn reset_15_0_1(task: &mut Value) {
    // A missing or null capture section has nothing to reset
    let Some(capture) = task
        .as_object_mut()
        .and_then(|object| object.get_mut("CaptureSettings"))
        .and_then(Value::as_object_mut)
    else {
        // Nothing to reset
        return;
    };
    // The defaults come from the schema
    if let Ok(defaults) = default_value("ScrollingCaptureOptions") {
        capture.insert("ScrollingCaptureOptions", defaults);
    }
    // The FFmpeg source names are fixed when the options exist
    if let Some(options) = capture.get_mut("FFmpegOptions") {
        fix_ffmpeg_sources(options);
    }
}

/// The `FFmpegOptions` object of a task's capture settings.
fn ffmpeg_options(task: &mut Value) -> Option<&mut Value> {
    task.as_object_mut()?
        .get_mut("CaptureSettings")?
        .as_object_mut()?
        .get_mut("FFmpegOptions")
}
