//! A run's effective task settings travel with its task and decide how the task is saved (FR-21, ADR 0023, v4/03 A-2).
//!
//! Spec (`$TS` = commit `6f1119d1`; original `WorkerTask` / `TaskHelpers`): a task is saved, named and uploaded by the
//! `TaskSettings` of the run that made it (`capture-service.ts:426` `deps.run({ …, taskSettings })`,
//! `image-pipeline-service.ts` reads `taskSettings.imageSettings`). A workflow that owns its image settings therefore
//! saves in its own format while the default workflow keeps the document's. The object a capture receives is already
//! resolved by `jobs.run` (the workflow's sections, the defaults for the rest), so it is read like the document's
//! `DefaultTaskSettings`: image members under `ImageSettings`, name patterns under `UploadSettings`, text-file members
//! under `AdvancedSettings`.
//! Covers: [F-PIPE-01] [F-SET-14]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{rig, rig_adding, settings, solid};
use serde_json::{Value, json};
use sx_contracts::events::capture::{FileCaptured, ImageCaptured};
use sx_contracts::flags::{AfterCaptureTasks as F, FileExistAction};
use sx_contracts::ids::{BlobId, TaskId};
use sx_contracts::origin::Origin;
use sx_feature_tasks::pipeline::upload::UploadSettings;
use sx_feature_tasks::pipeline::{PipelineSettings, overlay_task_settings, overlay_upload_settings};
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};
use sx_pipeline_plan::{DestinationChoices, UploaderFilterRule};

/// The settings a test pipeline starts from: saves into `/shots` as `shot`, PNG.
fn base() -> PipelineSettings {
    settings(F::SAVE_IMAGE_TO_FILE)
}

/// Covers: [F-PIPE-01] the overlay takes every member the task's settings have, from the same places the document keeps them,
/// and nothing else: what the task does not name (and what is no task setting, like the save folder) stays the base's.
#[test]
fn the_overlay_takes_the_members_the_task_names_and_nothing_else() {
    let own = json!({
        "ImageSettings": {
            "ImageFormat": "JPEG",
            "ImageJPEGQuality": 40,
            "ImagePNGCompressionLevel": 9,
            "ImageAutoUseJPEG": true,
            "ImageAutoUseJPEGSize": 2048,
            "ThumbnailWidth": 64,
            "ThumbnailHeight": 0,
            "ThumbnailName": "-small",
            "ThumbnailCheckSize": true,
            "FileExistAction": "Overwrite",
            "ImageEffectPresets": [{ "Name": "own", "Effects": [] }],
            "SelectedImageEffectPreset": 0,
            "UseRandomImageEffect": true,
            "ShowImageEffectsWindowAfterCapture": true,
        },
        "UploadSettings": { "NameFormatPattern": "wf_%i", "NameFormatPatternActiveWindow": "wf_%t" },
        "AdvancedSettings": { "TextTaskSaveAsFile": false, "TextFileExtension": "md" },
    });
    let before = base();
    let after = overlay_task_settings(&before, &own);
    // Image page members
    assert_eq!(after.image_format, "JPEG");
    assert_eq!(after.jpeg_quality, 40);
    assert_eq!(after.png_compression_level, 9);
    assert!(after.auto_use_jpeg);
    assert_eq!(after.auto_use_jpeg_size, 2048);
    assert_eq!((after.thumbnail_width, after.thumbnail_height), (64, 0));
    assert_eq!(after.thumbnail_name, "-small");
    assert!(after.thumbnail_check_size);
    assert_eq!(after.file_exist_action, FileExistAction::Overwrite);
    // The image effects members: the task's own list, its selection and the two switches
    assert_eq!(
        after.image_effect_presets,
        vec![json!({ "Name": "own", "Effects": [] })]
    );
    assert_eq!(after.selected_image_effect_preset, 0);
    assert!(after.use_random_image_effect && after.show_image_effects_window_after_capture);
    // Upload page patterns, then the Advanced page's text members
    assert_eq!(after.name_pattern, "wf_%i");
    assert_eq!(after.name_pattern_active_window, "wf_%t");
    assert!(!after.text_task_save_as_file);
    assert_eq!(after.text_file_extension, "md");
    // The folder and the flags are not task settings of these sections: they stay
    assert_eq!(
        (after.save_dir.as_str(), after.after_capture),
        (before.save_dir.as_str(), before.after_capture)
    );
}

/// Covers: [F-PIPE-01] edge cases of the overlay: a task with no settings, settings of the wrong kind, an object of another
/// shape, and the boundary values 0 (a value, not a missing member) and 100 (the top JPEG quality).
#[test]
fn the_overlay_ignores_what_is_missing_wrong_or_not_an_object() {
    let before = base();
    // Nothing, an empty object, null, and shapes that are no object at all
    for nothing in [json!({}), Value::Null, json!("JPEG"), json!([1, 2]), json!(7)] {
        assert_eq!(overlay_task_settings(&before, &nothing), before, "{nothing}");
    }
    // Members of the wrong kind or out of range change nothing, and do not stop the good ones
    let odd = json!({
        "ImageSettings": {
            "ImageFormat": 7,
            "ImageJPEGQuality": "high",
            "ThumbnailWidth": 5_000_000_000_i64,
            "FileExistAction": "Bogus",
            "ThumbnailName": "-ok",
        },
        "UploadSettings": "no",
        "AdvancedSettings": { "TextFileExtension": null },
        // The screenshots folder members in the wrong kind
        "OverrideScreenshotsFolder": "yes",
        "ScreenshotsFolder": 5,
    });
    // The image effects members in the wrong kind are ignored with the rest
    let odd = {
        let mut odd = odd;
        odd["ImageSettings"]["ImageEffectPresets"] = json!("none");
        odd["ImageSettings"]["SelectedImageEffectPreset"] = json!("first");
        odd["ImageSettings"]["UseRandomImageEffect"] = json!(1);
        odd
    };
    let after = overlay_task_settings(&before, &odd);
    assert_eq!(after.thumbnail_name, "-ok");
    assert_eq!(
        PipelineSettings {
            thumbnail_name: before.thumbnail_name.clone(),
            ..after
        },
        before
    );
    // Boundaries: 0 and 100 are values
    let edge = json!({ "ImageSettings": { "ThumbnailHeight": 0, "ImageJPEGQuality": 100 } });
    let after = overlay_task_settings(&before, &edge);
    assert_eq!((after.thumbnail_height, after.jpeg_quality), (0, 100));
    // The base is never changed
    assert_eq!(before, base());
}

/// Covers: [F-PIPE-01] a task with its own image settings is saved in its own format under its own name; a task without any
/// follows the global settings; changing the global settings later does not change the task that has its own.
#[test]
fn a_task_is_saved_by_its_own_settings_and_another_by_the_global_ones() {
    let mut r = rig(base());
    // Task 1 brought a workflow's settings: JPEG, named wf
    r.pipe.put_task_settings(
        TaskId(1),
        &json!({ "ImageSettings": { "ImageFormat": "JPEG" }, "UploadSettings": { "NameFormatPattern": "wf" } }),
    );
    r.capture(1, solid(8, 8));
    // Task 2 brought none: the global PNG named shot
    r.capture(2, solid(8, 8));
    assert_eq!(r.task(1).file_path.as_deref(), Some("/shots/wf.jpg"));
    assert_eq!(r.file("/shots/wf.jpg")[..2], [0xFF, 0xD8]);
    assert_eq!(r.task(2).file_path.as_deref(), Some("/shots/shot.png"));
    assert_eq!(r.file("/shots/shot.png")[..4], [0x89, 0x50, 0x4E, 0x47]);
    // A finished task has been released: its own settings are freed with it, like its run flags
    assert_eq!(r.pipe.settings_for(TaskId(1)), r.pipe.settings());
    // While a task is in flight the pipeline answers per task, the global settings for a task it knows nothing about
    r.pipe
        .put_task_settings(TaskId(5), &json!({ "ImageSettings": { "ImageFormat": "JPEG" } }));
    assert_eq!(r.pipe.settings_for(TaskId(5)).image_format, "JPEG");
    assert_eq!(r.pipe.settings_for(TaskId(6)), r.pipe.settings());
    // A later change of the global settings reaches the tasks that did not name the member, not the one that did
    let mut changed = r.pipe.settings();
    changed.image_format = "GIF".to_owned();
    changed.thumbnail_name = "-later".to_owned();
    r.pipe.configure(changed);
    assert_eq!(r.pipe.settings_for(TaskId(5)).image_format, "JPEG");
    assert_eq!(r.pipe.settings_for(TaskId(5)).thumbnail_name, "-later");
    assert_eq!(r.pipe.settings_for(TaskId(6)).image_format, "GIF");
    // Released, it follows the global settings again
    r.pipe.release(TaskId(5));
    assert_eq!(r.pipe.settings_for(TaskId(5)).image_format, "GIF");
}

/// Stands in for the capture feature: announces an image with the task settings it is given.
struct Announce;

impl Command for Announce {
    const ID: &'static str = "probe.announce";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.probe.announce")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.emit(ImageCaptured {
            task: TaskId(p["task"].as_u64().unwrap_or(0)),
            blob: BlobId(1),
            after_capture: None,
            window_title: None,
            process_name: None,
            task_settings: p.get("taskSettings").filter(|v| !v.is_null()).cloned(),
        });
        Ok(())
    }
}

/// Stands in for the recorder: announces a finished file with the task settings it is given.
struct AnnounceFile;

impl Command for AnnounceFile {
    const ID: &'static str = "probe.announce_file";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.probe.announce_file")
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.emit(FileCaptured {
            task: TaskId(p["task"].as_u64().unwrap_or(0)),
            path: p["path"].as_str().unwrap_or_default().to_owned(),
            task_settings: p.get("taskSettings").filter(|v| !v.is_null()).cloned(),
        });
        Ok(())
    }
}

struct Announcer;

impl Feature for Announcer {
    fn id(&self) -> &'static str {
        "announcer"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.command::<Announce>()?;
        ins.command::<AnnounceFile>()
    }
}

/// Covers: [F-PIPE-01] FR-21: the tasks feature stores the settings an `ImageCaptured` carries, so the task that starts from
/// the event is saved by them; an event with none leaves the task on the global settings.
#[test]
fn an_announced_image_brings_its_task_settings_to_the_pipeline() {
    let mut r = rig_adding(base(), |_| {}, |builder| builder.add(Announcer));
    // One event with a workflow's settings, one without
    let own = json!({ "ImageSettings": { "ImageFormat": "BMP" } });
    r.k.dispatch_as(
        Origin::Control,
        "probe.announce",
        json!({ "task": 4, "taskSettings": own }),
    )
    .unwrap();
    r.k.dispatch_as(Origin::Control, "probe.announce", json!({ "task": 5 }))
        .unwrap();
    // The tasks are announced without pixels, so they fail, but the settings were stored before that
    assert_eq!(r.pipe.settings_for(TaskId(4)).image_format, "BMP");
    assert_eq!(
        r.pipe.settings_for(TaskId(5)).image_format,
        r.pipe.settings().image_format
    );
}

/// Covers: [F-PIPE-01] [F-REC-04] FR-21 / v4/01 G-1: a finished file whose run named after-capture flags follows them (here:
/// copy the file path), while a file with no settings of its own follows the global flags (here: none).
#[test]
fn an_announced_file_follows_the_after_capture_flags_of_its_run() {
    // The global flags do nothing; only the first file's run asks for the path to be copied
    let mut r = rig_adding(settings(F::empty()), |_| {}, |builder| builder.add(Announcer));
    r.fs.seed(std::path::Path::new("/rec/a.mp4"), b"a");
    r.fs.seed(std::path::Path::new("/rec/b.mp4"), b"b");
    r.k.dispatch_as(
        Origin::Control,
        "probe.announce_file",
        json!({ "task": 1, "path": "/rec/a.mp4", "taskSettings": { "AfterCaptureJob": "CopyFilePathToClipboard" } }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.clip_text().as_deref(), Some("/rec/a.mp4"));
    // A file whose run brought nothing: the global flags (none) decide, the clipboard is left alone
    r.k.dispatch_as(
        Origin::Control,
        "probe.announce_file",
        json!({ "task": 2, "path": "/rec/b.mp4" }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.clip_text().as_deref(), Some("/rec/a.mp4"));
    // A run whose settings name no flags (wrong kind) is a run with the global flags too
    r.k.dispatch_as(
        Origin::Control,
        "probe.announce_file",
        json!({ "task": 3, "path": "/rec/b.mp4", "taskSettings": { "AfterCaptureJob": 7.5 } }),
    )
    .unwrap();
    r.pump();
    assert_eq!(r.clip_text().as_deref(), Some("/rec/a.mp4"));
}

/// The upload step's settings a test starts from: Imgur / Pastebin / Dropbox, a rewrite and a filter of its own, and values for
/// the application-wide members.
fn upload_base() -> UploadSettings {
    UploadSettings {
        destinations: DestinationChoices {
            image_destination: "Imgur".to_owned(),
            text_destination: "Pastebin".to_owned(),
            image_file_destination: "Dropbox".to_owned(),
            text_file_destination: "Dropbox".to_owned(),
            file_destination: "Dropbox".to_owned(),
        },
        filters: vec![UploaderFilterRule {
            extensions: vec!["png".to_owned()],
            service: "Imgur".to_owned(),
        }],
        after_upload: 2,
        auto_shorten_url_length: 40,
        disable_upload: true,
        max_upload_fail_retry: 7,
        show_large_file_size_warning: 25.0,
        binary_units: true,
        show_multi_upload_warning: true,
        ..UploadSettings::default()
    }
}

/// Covers: [F-UP-25] [F-UP-35] [F-DST-008] FR-21 (ADR 0023): the upload overlay takes every member a workflow owns, from the
/// places the document keeps them, and never an application-wide member.
#[test]
fn the_upload_overlay_takes_the_members_a_workflow_owns_and_never_the_application_wide_ones() {
    let own = json!({
        "ImageDestination": "Gyazo", "ImageFileDestination": "Box", "TextDestination": "Hastebin",
        "TextFileDestination": "Box", "FileDestination": "Box",
        "URLShortenerDestination": "BITLY", "URLSharingServiceDestination": "Twitter",
        "AfterUploadJob": "CopyURLToClipboard, OpenURL",
        "OverrideFTP": true, "FTPIndex": 3, "OverrideCustomUploader": true, "CustomUploaderIndex": 4,
        "UploadSettings": {
            "NameFormatPattern": "wf_%i", "FileUploadUseNamePattern": true, "FileUploadReplaceProblematicCharacters": true,
            "URLRegexReplace": true, "URLRegexReplacePattern": "a", "URLRegexReplaceReplacement": "b",
            "UploaderFilters": [{ "Uploader": "Box", "Extensions": ["jpg", "gif"] }],
        },
        "AdvancedSettings": { "ResultForceHTTPS": true, "AutoShortenURLLength": 12, "EarlyCopyURL": true },
        // Application-wide members never come from a task: a workflow that names them changes nothing
        "DisableUpload": false, "MaxUploadFailRetry": 1, "ShowLargeFileSizeWarning": 0, "BinaryUnits": false,
    });
    let base = upload_base();
    let after = overlay_upload_settings(&base, &own);
    // The destinations of each kind
    let d = &after.destinations;
    assert_eq!(
        [
            &d.image_destination,
            &d.image_file_destination,
            &d.text_destination,
            &d.text_file_destination,
            &d.file_destination
        ],
        ["Gyazo", "Box", "Hastebin", "Box", "Box"]
    );
    assert_eq!(
        (
            after.shortener_destination.as_str(),
            after.sharing_destination.as_str()
        ),
        ("BITLY", "Twitter")
    );
    // After-upload tasks (CopyURLToClipboard | OpenURL, not the base's bit 2) and the account overrides
    assert_ne!(after.after_upload, base.after_upload);
    assert_ne!(after.after_upload, 0);
    assert_eq!(
        (
            after.override_ftp,
            after.ftp_index,
            after.override_custom_uploader,
            after.custom_uploader_index
        ),
        (true, 3, true, 4)
    );
    // The Upload page and the Advanced page members
    assert_eq!(
        (
            after.name_pattern.as_str(),
            after.use_name_pattern,
            after.replace_problematic
        ),
        ("wf_%i", true, true)
    );
    assert_eq!(
        (
            after.url_regex_replace,
            after.url_regex_replace_pattern.as_str(),
            after.url_regex_replace_replacement.as_str()
        ),
        (true, "a", "b")
    );
    assert_eq!(
        after.filters,
        vec![UploaderFilterRule {
            extensions: vec!["jpg".to_owned(), "gif".to_owned()],
            service: "Box".to_owned()
        }]
    );
    assert_eq!(
        (
            after.result_force_https,
            after.auto_shorten_url_length,
            after.early_copy_url
        ),
        (true, 12, true)
    );
    // The application-wide members are the base's, whatever the task says
    assert_eq!(
        (
            after.disable_upload,
            after.max_upload_fail_retry,
            after.show_large_file_size_warning,
            after.binary_units,
            after.show_multi_upload_warning
        ),
        (true, 7, 25.0, true, true)
    );
}

/// Covers: [F-UP-25] FR-21 (ADR 0023): what a task leaves out, writes in the wrong kind or empties keeps the step's value, and
/// a task settings value that is no object changes nothing.
#[test]
fn the_upload_overlay_keeps_the_base_for_what_is_missing_wrong_empty_or_not_an_object() {
    let base = upload_base();
    // Nothing named, and values that are not task settings at all: the base, whole
    for own in [json!({}), json!(null), json!(7), json!("text"), json!([1, 2])] {
        assert_eq!(overlay_upload_settings(&base, &own), base, "{own}");
    }
    // Members in the wrong kind, and destinations that are empty: the base's values
    let own = json!({
        "ImageDestination": "", "TextDestination": 5, "FileDestination": null,
        "AfterUploadJob": 7.5, "FTPIndex": "three", "OverrideFTP": "yes",
        "UploadSettings": { "NameFormatPattern": 9, "UploaderFilters": "none" },
        "AdvancedSettings": { "AutoShortenURLLength": "long" },
    });
    assert_eq!(overlay_upload_settings(&base, &own), base);
    // Boundary: an after-upload list that names no flag turns the base's flags off, and a zero length turns auto-shorten off
    let own = json!({ "AfterUploadJob": "None", "AdvancedSettings": { "AutoShortenURLLength": 0 } });
    let after = overlay_upload_settings(&base, &own);
    assert_eq!((after.after_upload, after.auto_shorten_url_length), (0, 0));
    // An empty filter list of the task replaces the base's filters (the workflow owns the list)
    let own = json!({ "UploadSettings": { "UploaderFilters": [] } });
    assert!(overlay_upload_settings(&base, &own).filters.is_empty());
}

/// Covers: [F-PIPE-28] [FS-06-06] FR-21 (`$ORIG` `TaskHelpers.GetScreenshotsFolder`, `$TS` `getScreenshotsFolder`): a task whose run
/// overrides the screenshots folder is saved into that folder, the whole folder being its file-path pattern; a switched-off or
/// empty override keeps the root with its sub-folder pattern.
#[test]
fn a_workflow_with_its_own_screenshots_folder_is_saved_there_and_the_others_under_the_root() {
    let mut cfg = base();
    cfg.save_sub_folder_pattern = "daily".to_owned();
    let mut r = rig(cfg);
    // The folders each task's run names: none, a fixed one, one with a date token, a switched-off one, an empty one
    let runs = [
        None,
        Some(json!({ "OverrideScreenshotsFolder": true, "ScreenshotsFolder": "/wf/pics" })),
        Some(json!({ "OverrideScreenshotsFolder": true, "ScreenshotsFolder": "/wf/%y" })),
        Some(json!({ "OverrideScreenshotsFolder": false, "ScreenshotsFolder": "/wf/off" })),
        Some(json!({ "OverrideScreenshotsFolder": true, "ScreenshotsFolder": "" })),
    ];
    // One capture per run, in order, numbered from 1
    for (id, own) in (1_u64..).zip(&runs) {
        // A run that names its settings hands them over before its picture arrives
        if let Some(own) = own {
            r.pipe.put_task_settings(TaskId(id), own);
        }
        r.capture(id, solid(8, 8));
    }
    let path = |id: u64| r.task(id).file_path.unwrap_or_default();
    // No workflow, a switched-off override and an empty folder: the root and its sub-folder, not the workflow's folder
    assert_eq!(path(1), "/shots/daily/shot.png");
    assert!(path(4).starts_with("/shots/daily/"), "{}", path(4));
    assert!(path(5).starts_with("/shots/daily/"), "{}", path(5));
    // The fixed folder replaces the root and the sub-folder
    assert!(path(2).starts_with("/wf/pics/"), "{}", path(2));
    // The date token is expanded, never kept literally, and the folder is not below the root
    let dated = path(3);
    assert!(
        dated.starts_with("/wf/") && !dated.contains('%') && !dated.starts_with("/shots/"),
        "{dated}"
    );
}
