//! The task settings model (S-SET-02), ported from `$TS packages/core/test/core-task.test.ts`. Every test names the `$TS`
//! case it ports; paths are the document's PascalCase spelling.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_config::platform::Platform;
use sx_config::task::create_task_settings;
use sx_config::workflows::hotkey::default_workflows;
use sx_feature_workflows::task::edit::{Change, Refusal, Target, get, read_doc, set, set_checked, write_doc};
use sx_feature_workflows::task::pages::{Mode, controls, find_by_id, flag_of_path, pages, writable_paths};
use sx_feature_workflows::task::values::{
    ListEntry, argb_of, coerce, list_choices, list_value_of, parse_list, region_of, time_zone_entries,
    to_argb_hex,
};
use sx_name_pattern::{NameParserType, preview_name_pattern};
use sx_settings_model::{Control, ControlKind, ControlState, Ctx, Page, Support, control_state};
use sx_sharex_json::{Object, Value};

/// The ids of the pages without their `t-` prefix.
fn ids(pages: &[Page]) -> Vec<String> {
    pages
        .iter()
        .map(|p| p.id.trim_start_matches("t-").to_owned())
        .collect()
}

/// The control with an id from the pages of a mode.
fn control(mode: Mode, id: &str) -> Control {
    find_by_id(&pages(mode), id).unwrap().clone()
}

/// How a control is drawn for a configuration on a platform.
fn state(control: &Control, config: &Value, platform: &str) -> ControlState {
    let features = |_: &str| Support::Yes;
    control_state(
        control,
        &Ctx {
            config,
            features: &features,
            platform,
        },
    )
}

/// The default task settings with `value` written at `path`.
fn with(base: &Value, path: &str, value: Value) -> Value {
    write_doc(base, path, value)
}

fn object(pairs: &[(&str, Value)]) -> Value {
    let mut o = Object::new();
    // One member per pair
    for (key, value) in pairs {
        o.insert(*key, value.clone());
    }
    Value::Object(o)
}

/// Ported: "the navigation tree matches the design (Task only for workflows; children under their parents)"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn the_navigation_tree_matches_the_design() {
    let default = pages(Mode::Default);
    assert_eq!(
        ids(&default),
        [
            "general",
            "general-notifications",
            "image",
            "image-effects",
            "image-thumbnail",
            "capture",
            "capture-region",
            "capture-screen-recorder",
            "capture-ocr",
            "upload",
            "upload-file-naming",
            "upload-clipboard",
            "upload-filters",
            "tools",
            "tools-image-editor",
            "tools-mouse-highlighter",
            "actions",
            "watch-folders",
            "advanced"
        ]
    );
    assert_eq!(ids(&pages(Mode::Workflow))[0], "task");
    // A child names its parent
    let notifications = default
        .iter()
        .find(|p| p.id == "t-general-notifications")
        .unwrap();
    assert_eq!(notifications.parent, Some("t-general"));
}

/// Ported: "every bound path exists in the default task settings (optional keys excepted), and control ids are unique
/// per mode"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn every_bound_path_exists_and_control_ids_are_unique() {
    let defaults = create_task_settings().unwrap();
    // Opaque or optional values a fresh config leaves unset
    let optional = [
        "GeneralSettings.ToastWindowSize",
        "CaptureSettings.CaptureCustomWindow",
        "CaptureSettings.CaptureCustomRegion",
        "ImageSettings.ImagePNGFilter",
        "ImageSettings.ImageJPEGSubsampling",
        "UploadSettings.CustomTimeZone",
        "ToolsSettings.MouseHighlighterOptions.PrimaryColor",
        "ToolsSettings.MouseHighlighterOptions.SecondaryColor",
        "ToolsSettings.MouseHighlighterOptions.MiddleColor",
        "ToolsSettings.MouseHighlighterOptions.AlwaysColor",
    ];
    let all = pages(Mode::Workflow);
    let missing: Vec<&str> = writable_paths(&all)
        .into_iter()
        .filter(|path| read_doc(&defaults, path).is_none() && !optional.contains(path))
        .collect();
    assert!(missing.is_empty(), "paths missing from the defaults: {missing:?}");
    // Each mode has its own control ids
    for mode in [Mode::Default, Mode::Workflow] {
        let all = pages(mode);
        let mut seen: Vec<&str> = controls(&all).map(|c| c.id).collect();
        let total = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), total);
    }
}

/// Ported: "workflows grey a section's controls until it is overridden; the default settings never do"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn workflows_grey_a_section_until_it_is_overridden() {
    let base = create_task_settings().unwrap();
    let inherited = with(&base, "UseDefaultGeneralSettings", Value::from(true));
    let overridden = with(&base, "UseDefaultGeneralSettings", Value::from(false));
    let sound = control(Mode::Workflow, "playSoundAfterCapture");
    assert_eq!(
        [
            state(&sound, &inherited, "linux"),
            state(&sound, &overridden, "linux")
        ],
        [ControlState::Disabled(None), ControlState::Enabled]
    );
    // The default settings never grey it
    let plain = control(Mode::Default, "playSoundAfterCapture");
    assert_eq!(state(&plain, &inherited, "linux"), ControlState::Enabled);
}

/// Ported: "format-dependent rows follow the image format"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn format_dependent_rows_follow_the_image_format() {
    let jpeg = control(Mode::Default, "imageJPEGQuality");
    let base = create_task_settings().unwrap();
    let with_format = |format: &str| with(&base, "ImageSettings.ImageFormat", Value::from(format));
    assert_eq!(
        [
            state(&jpeg, &with_format("PNG"), "linux"),
            state(&jpeg, &with_format("JPEG"), "linux")
        ],
        [ControlState::Hidden, ControlState::Enabled]
    );
}

/// Ported: "flagOfPath names the UseDefault flag of a section path"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn flag_of_path_names_the_use_default_flag() {
    assert_eq!(
        [
            flag_of_path("GeneralSettings.PlaySoundAfterCapture"),
            flag_of_path("ExternalPrograms"),
            flag_of_path("Description")
        ],
        [Some("UseDefaultGeneralSettings"), Some("UseDefaultActions"), None]
    );
}

/// The application defaults and the first two default workflows.
fn rig() -> (Value, Vec<Value>) {
    let list = default_workflows(Platform::Windows).unwrap();
    (
        create_task_settings().unwrap(),
        list.into_iter().take(2).collect(),
    )
}

/// Applies an accepted change to the rig.
fn apply(rig: &mut (Value, Vec<Value>), change: Change) {
    // The two kinds of change land in different places
    match change {
        Change::Defaults(next) => rig.0 = next,
        Change::Workflow { index, task } => {
            rig.1[index] = sx_feature_workflows::rules::set_task(&rig.1[index], task);
        }
    }
}

/// Edits through the model and applies the result; the refusal otherwise.
fn edit(rig: &mut (Value, Vec<Value>), target: Target, path: &str, value: Value) -> Result<(), Refusal> {
    let change = set(target, path, &value, &rig.0, &rig.1)?;
    apply(rig, change);
    Ok(())
}

/// The boolean at a path of the effective settings of a target.
fn flag_at(rig: &(Value, Vec<Value>), target: Target, path: &str) -> Option<bool> {
    get(target, &rig.0, &rig.1).and_then(|t| read_doc(&t, path).and_then(Value::as_bool))
}

/// Ported: "default target: writes the default task settings and saves"
/// Covers: [F-UI-19]
/// Covers: [F-WF-04]
#[test]
fn the_default_target_writes_the_default_task_settings() {
    let mut rig = rig();
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            "GeneralSettings.PlaySoundAfterCapture",
            Value::from(false)
        ),
        Ok(())
    );
    assert_eq!(
        flag_at(&rig, Target::Default, "GeneralSettings.PlaySoundAfterCapture"),
        Some(false)
    );
}

/// Ported: "workflow target: a section stays inherited until overridden; overriding starts from the defaults and then
/// accepts edits"
/// Covers: [F-UI-19]
/// Covers: [F-WF-04]
#[test]
fn a_workflow_section_stays_inherited_until_overridden() {
    let mut rig = rig();
    let target = Target::Workflow(0);
    let path = "GeneralSettings.PlaySoundAfterCapture";
    assert_eq!(
        edit(&mut rig, target, path, Value::from(false)),
        Err(Refusal::NotOverridden)
    );
    assert_eq!(
        edit(&mut rig, target, "UseDefaultGeneralSettings", Value::from(false)),
        Ok(())
    );
    assert_eq!(edit(&mut rig, target, path, Value::from(false)), Ok(()));
    // The workflow's own value and the untouched defaults of the rest of the section
    let own = sx_feature_workflows::rules::task_of(&rig.1[0]).unwrap().clone();
    assert_eq!(
        read_doc(&own, "UseDefaultGeneralSettings").and_then(Value::as_bool),
        Some(false)
    );
    assert_eq!(read_doc(&own, path).and_then(Value::as_bool), Some(false));
    assert_eq!(
        read_doc(&own, "GeneralSettings.PlaySoundAfterUpload"),
        read_doc(&rig.0, "GeneralSettings.PlaySoundAfterUpload")
    );
    // The default task settings were not touched
    assert_eq!(flag_at(&rig, Target::Default, path), Some(true));
    // The window shows the workflow's own value; an inherited section shows the defaults
    assert_eq!(flag_at(&rig, target, path), Some(false));
    assert_eq!(flag_at(&rig, Target::Workflow(1), path), Some(true));
}

/// Ported: "[S-REC-03] saves the screen recording options window's members and whole object, and refuses unknown
/// members and wrong types"
/// Covers: [F-UI-19]
/// Covers: [F-WF-04]
#[test]
fn the_recording_options_members_and_object_are_saved_and_checked() {
    let mut rig = rig();
    let path = "CaptureSettings.FFmpegOptions";
    let option =
        |rig: &(Value, Vec<Value>)| flag_at(rig, Target::Default, &format!("{path}.OverrideCLIPath"));
    // A known member with its own type is saved; Reset options writes the whole object
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            &format!("{path}.OverrideCLIPath"),
            Value::from(true)
        ),
        Ok(())
    );
    assert_eq!(option(&rig), Some(true));
    let mut whole = read_doc(&rig.0, path).unwrap().clone();
    whole = write_doc(&whole, "OverrideCLIPath", Value::from(false));
    assert_eq!(edit(&mut rig, Target::Default, path, whole), Ok(()));
    assert_eq!(option(&rig), Some(false));
    // Unknown members, wrong types and non-finite numbers are refused
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            &format!("{path}.Nope"),
            Value::from(1_i64)
        ),
        Err(Refusal::InvalidValue)
    );
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            &format!("{path}.CLIPath"),
            Value::from(5_i64)
        ),
        Err(Refusal::InvalidValue)
    );
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            &format!("{path}.x264_CRF"),
            Value::from(f64::NAN)
        ),
        Err(Refusal::InvalidValue)
    );
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            path,
            Value::from(vec![Value::from(1_i64)])
        ),
        Err(Refusal::InvalidValue)
    );
}

/// Ported: "refuses unknown paths, wrong types and missing workflows"
/// Covers: [F-UI-19]
/// Covers: [F-WF-04]
#[test]
fn unknown_paths_wrong_types_and_missing_workflows_are_refused() {
    let mut rig = rig();
    // An unknown path is refused
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            "DefaultTaskSettings.x",
            Value::from(1_i64)
        ),
        Err(Refusal::UnknownPath)
    );
    // A text for a flag is refused
    assert_eq!(
        edit(
            &mut rig,
            Target::Default,
            "GeneralSettings.PlaySoundAfterCapture",
            Value::from("yes")
        ),
        Err(Refusal::InvalidValue)
    );
    // A missing workflow is refused
    assert_eq!(
        edit(&mut rig, Target::Workflow(99), "Description", Value::from("x")),
        Err(Refusal::UnknownWorkflow)
    );
    assert!(get(Target::Workflow(99), &rig.0, &rig.1).is_none());
}

/// Ported: "the task page values (job, description, after-capture flags) are written on the workflow itself"
/// Covers: [F-UI-19]
/// Covers: [F-WF-04]
#[test]
fn the_task_page_values_are_written_on_the_workflow() {
    let mut rig = rig();
    let target = Target::Workflow(1);
    // Three edits on one workflow
    assert_eq!(edit(&mut rig, target, "Description", Value::from("Mine")), Ok(()));
    assert_eq!(
        edit(&mut rig, target, "UseDefaultAfterCaptureJob", Value::from(false)),
        Ok(())
    );
    assert_eq!(
        edit(
            &mut rig,
            target,
            "AfterCaptureJob",
            Value::from("SaveImageToFile")
        ),
        Ok(())
    );
    // They all sit in the workflow's own settings
    let own = sx_feature_workflows::rules::task_of(&rig.1[1]).unwrap().clone();
    assert_eq!(
        read_doc(&own, "Description").and_then(Value::as_str),
        Some("Mine")
    );
    assert_eq!(
        read_doc(&own, "UseDefaultAfterCaptureJob").and_then(Value::as_bool),
        Some(false)
    );
    assert_eq!(
        read_doc(&own, "AfterCaptureJob").and_then(Value::as_str),
        Some("SaveImageToFile")
    );
}

/// Ported: "expands date tokens, the sample window and image size at the given moment"
/// Covers: [F-NAME-01]
/// Covers: [S-SET-02]
#[test]
fn the_name_pattern_preview_expands_the_sample_values() {
    // 2024-03-05 14:07:09 UTC, no offset
    let now = 1_709_647_629_000;
    let preview = preview_name_pattern(
        "%y-%mo-%d %h.%mi.%s %t %width x %height",
        now,
        0,
        NameParserType::FileName,
    );
    assert_eq!(preview.unwrap(), "2024-03-05 14.07.09 Window_title 1920 x 1080");
    assert_eq!(
        preview_name_pattern("", now, 0, NameParserType::FileName).unwrap(),
        ""
    );
}

/// A program entry.
fn program(path: &str, args: &str, active: bool) -> Value {
    object(&[
        ("IsActive", Value::from(active)),
        ("Name", Value::from(path)),
        ("Path", Value::from(path)),
        ("Args", Value::from(args)),
        ("HiddenWindow", Value::from(false)),
        ("DeleteInputFile", Value::from(false)),
    ])
}

/// Saves a program list through the checked edit; what was asked and the stored paths come back.
fn checked(
    rig: &mut (Value, Vec<Value>),
    answer: bool,
    programs: Vec<Value>,
    asked: &mut Vec<Vec<String>>,
) -> Result<(), Refusal> {
    // The confirmation records what it was asked and answers as told
    let mut confirm = |changed: &[Value]| {
        asked.push(
            changed
                .iter()
                .map(|p| {
                    read_doc(p, "Path")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned()
                })
                .collect(),
        );
        answer
    };
    // The edit may be declined
    let change = set_checked(
        Target::Default,
        "ExternalPrograms",
        &Value::from(programs),
        &rig.0,
        &rig.1,
        &mut confirm,
    )?;
    apply(rig, change);
    Ok(())
}

/// The stored program paths.
fn stored(rig: &(Value, Vec<Value>)) -> Vec<String> {
    read_doc(&rig.0, "ExternalPrograms")
        .and_then(Value::as_array)
        .unwrap_or(&[])
        .iter()
        .map(|p| {
            read_doc(p, "Path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        })
        .collect()
}

/// Ported: "a new program needs approval; declining keeps the old list"
/// Covers: [F-UI-19]
#[test]
fn a_new_program_needs_approval_and_declining_keeps_the_old_list() {
    let mut rig = rig();
    let mut asked = Vec::new();
    // Declining refuses the change
    assert_eq!(
        checked(&mut rig, false, vec![program("/bin/evil", "", true)], &mut asked),
        Err(Refusal::Declined)
    );
    // The user was asked about the new program
    assert_eq!(asked, vec![vec!["/bin/evil".to_owned()]]);
    // The old list is kept
    assert!(stored(&rig).is_empty());
}

/// Ported: "approved, unchanged and removed entries are saved; only changes are asked about"
/// Covers: [F-UI-19]
#[test]
fn approved_unchanged_and_removed_entries_are_saved_and_only_changes_are_asked() {
    let mut rig = rig();
    let mut asked = Vec::new();
    // Add (approved), then re-save the same list with the entry disabled, then remove it
    assert_eq!(
        checked(&mut rig, true, vec![program("/bin/a", "", true)], &mut asked),
        Ok(())
    );
    assert_eq!(
        checked(&mut rig, true, vec![program("/bin/a", "", false)], &mut asked),
        Ok(())
    );
    assert_eq!(checked(&mut rig, true, Vec::new(), &mut asked), Ok(()));
    // Only the first save added a program
    assert_eq!(asked.len(), 1);
    assert!(stored(&rig).is_empty());
}

/// The default task settings with a format and the pages' control by id.
fn state_of(id: &str, config: &Value, platform: &str) -> ControlState {
    state(&control(Mode::Default, id), config, platform)
}

/// Ported: "image: PNG filter only for PNG, JPEG chroma subsampling only for JPEG, with the encoder's option names"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn the_png_filter_and_jpeg_subsampling_follow_the_format() {
    let base = create_task_settings().unwrap();
    let png = with(&base, "ImageSettings.ImageFormat", Value::from("PNG"));
    let jpeg = with(&base, "ImageSettings.ImageFormat", Value::from("JPEG"));
    assert_eq!(
        [
            state_of("imagePNGFilter", &png, "macos"),
            state_of("imagePNGFilter", &jpeg, "macos"),
            state_of("imageJPEGSubsampling", &png, "macos"),
            state_of("imageJPEGSubsampling", &jpeg, "macos")
        ],
        [
            ControlState::Enabled,
            ControlState::Hidden,
            ControlState::Hidden,
            ControlState::Enabled
        ]
    );
    // The stored values are the names the encoders parse
    let values = |id: &str| {
        // Only a select has options
        let ControlKind::Select { options, .. } = control(Mode::Default, id).kind else {
            panic!("not a select: {id}");
        };
        options.into_iter().map(|o| o.value).collect::<Vec<_>>()
    };
    assert_eq!(
        values("imagePNGFilter"),
        ["AllFilters", "None", "Sub", "Up", "Avg", "Paeth"]
    );
    assert_eq!(
        values("imageJPEGSubsampling"),
        ["Downsample420", "Downsample422", "Downsample444"]
    );
}

/// Ported: "capture: the shadow follows transparency; the preconfigured region stores a clamped .NET rectangle"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn the_shadow_follows_transparency_and_the_region_is_clamped() {
    let base = create_task_settings().unwrap();
    let off = with(&base, "CaptureSettings.CaptureTransparent", Value::from(false));
    let on = with(&base, "CaptureSettings.CaptureTransparent", Value::from(true));
    assert_eq!(
        [
            state_of("captureShadow", &off, "windows"),
            state_of("captureShadowOffset", &off, "windows"),
            state_of("captureShadowOffset", &on, "windows")
        ],
        [
            ControlState::Disabled(None),
            ControlState::Disabled(None),
            ControlState::Enabled
        ]
    );
    // The region keeps negative positions, clamps sizes at 0 and reads lower-case keys
    let region = control(Mode::Default, "captureCustomRegion");
    let wanted = object(&[
        ("X", Value::from(-50_i64)),
        ("Y", Value::from(20_i64)),
        ("Width", Value::from(-5_i64)),
        ("Height", Value::from(200_000_i64)),
    ]);
    let stored = coerce(&region, &wanted).unwrap();
    assert_eq!(region_of(&stored), [-50.0, 20.0, 0.0, 100_000.0]);
    assert_eq!(coerce(&region, &object(&[("X", Value::from(1_i64))])), None);
    assert_eq!(region_of(&Value::Null), [0.0; 4]);
}

/// The source of a list control.
fn source_of(id: &str) -> String {
    // Only a custom control names a source
    let ControlKind::Custom { editor } = control(Mode::Default, id).kind else {
        panic!("not custom: {id}");
    };
    editor.to_owned()
}

/// Ported: "recorder: device combos, the highlighter link and the OCR / time zone combos are run-time lists"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn the_device_combos_the_highlighter_link_and_the_zone_combo_are_runtime_lists() {
    let sources: Vec<String> = [
        "screenRecordSystemAudioDeviceId",
        "screenRecordMicrophoneDeviceId",
        "screenRecordCameraDeviceId",
        "ocrLanguage",
        "customTimeZone",
    ]
    .iter()
    .map(|id| source_of(id))
    .collect();
    assert_eq!(
        sources,
        [
            "list:system-audio",
            "list:microphones",
            "list:cameras",
            "list:ocr-languages",
            "list:time-zones"
        ]
    );
    assert_eq!(
        control(Mode::Default, "mouseHighlighterOptions").kind,
        ControlKind::Action {
            command: "navigate:tools-mouse-highlighter"
        }
    );
    // The time zone combo is greyed until "Use custom time zone" is on
    let base = create_task_settings().unwrap();
    let custom = with(&base, "UploadSettings.UseCustomTimeZone", Value::from(true));
    assert_eq!(
        [
            state_of("customTimeZone", &base, "macos"),
            state_of("customTimeZone", &custom, "macos")
        ],
        [ControlState::Disabled(None), ControlState::Enabled]
    );
}

fn entry(id: &str, name: &str) -> ListEntry {
    ListEntry {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

/// Ported: "listChoices: devices start with Default, a vanished device stays as unavailable, empty lists are disabled
/// with their placeholder"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn list_choices_default_first_unavailable_kept_and_empty_disabled() {
    let mics = list_choices(
        "microphones",
        &[entry("mic-a", "Mic A")],
        &Value::from("mic-gone"),
    );
    let pairs: Vec<(String, String)> = mics
        .options
        .iter()
        .map(|o| (o.value.clone(), o.label.clone()))
        .collect();
    assert_eq!(
        pairs,
        [
            (String::new(), "Default microphone".to_owned()),
            ("mic-a".to_owned(), "Mic A".to_owned()),
            (
                "mic-gone".to_owned(),
                "Unavailable microphone (mic-gone)".to_owned()
            )
        ]
    );
    assert!(!mics.empty);
    // No cameras / no OCR languages: disabled with the original's placeholder; OCR sorted by name
    let cameras = list_choices("cameras", &[], &Value::from(""));
    assert_eq!((cameras.empty, cameras.placeholder), (true, Some("No devices")));
    let ocr = list_choices("ocr-languages", &[], &Value::from("en"));
    assert_eq!(
        (ocr.empty, ocr.placeholder),
        (true, Some("OCR languages are unavailable"))
    );
    let sorted = list_choices(
        "ocr-languages",
        &[entry("fr", "French"), entry("en", "English")],
        &Value::from("en"),
    );
    assert_eq!(
        sorted
            .options
            .iter()
            .map(|o| o.value.as_str())
            .collect::<Vec<_>>(),
        ["en", "fr"]
    );
    // An old TimeZoneInfo object is read by its Id; the zone list starts with UTC
    assert_eq!(
        list_value_of(&object(&[("Id", Value::from("Europe/Paris"))])),
        "Europe/Paris"
    );
    assert_eq!(time_zone_entries()[0].id, "UTC");
}

/// Ported: "notifications: toast options need the toast; width and height have their own ranges; sounds are browse rows"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn toast_options_need_the_toast_and_the_size_is_clamped_per_side() {
    let base = create_task_settings().unwrap();
    let off = with(
        &base,
        "GeneralSettings.ShowToastNotificationAfterTaskCompleted",
        Value::from(false),
    );
    let states: Vec<ControlState> = [
        "toastDuration",
        "toastSize",
        "toastLeft",
        "toastButtonSize",
        "toastButtons",
    ]
    .iter()
    .map(|id| state_of(id, &off, "macos"))
    .collect();
    assert_eq!(states, vec![ControlState::Disabled(None); 5]);
    // Width 100–2000, height 50–2000 (clamped separately)
    let size = control(Mode::Default, "toastSize");
    let stored = coerce(
        &size,
        &object(&[("Width", Value::from(20_i64)), ("Height", Value::from(20_i64))]),
    )
    .unwrap();
    assert_eq!(region_of(&stored)[2..], [100.0, 50.0]);
    assert_eq!(source_of("customCaptureSoundPath"), "path:sound");
}

/// Ported: "mouse highlighter: colours per button with their checks, the always colour in Circle mode, ARGB storage"
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn highlighter_colours_follow_their_checks_and_store_argb() {
    let base = create_task_settings().unwrap();
    let path = "ToolsSettings.MouseHighlighterOptions";
    let circle = with(
        &with(&base, &format!("{path}.Mode"), Value::from("Circle")),
        &format!("{path}.HighlightSecondaryClicks"),
        Value::from(false),
    );
    let states: Vec<ControlState> = ["primaryColor", "secondaryColor", "middleColor", "alwaysColor"]
        .iter()
        .map(|id| state_of(id, &circle, "macos"))
        .collect();
    assert_eq!(
        states,
        [
            ControlState::Enabled,
            ControlState::Disabled(None),
            ControlState::Enabled,
            ControlState::Enabled
        ]
    );
    // Alpha colours store #AARRGGBB; six digits become opaque; argb_of splits them back
    let color = control(Mode::Default, "primaryColor");
    assert_eq!(
        coerce(&color, &Value::from("#36a9e1")),
        Some(Value::from("#FF36A9E1"))
    );
    assert_eq!(
        coerce(&color, &Value::from("#a636a9e1")),
        Some(Value::from("#A636A9E1"))
    );
    assert_eq!(
        argb_of(&Value::from("#A636A9E1"), "#FF000000"),
        ("#36A9E1".to_owned(), 166)
    );
    assert_eq!(argb_of(&Value::Null, "#00000000"), ("#000000".to_owned(), 0));
    assert_eq!(to_argb_hex("#36a9e1", 300.0), "#FF36A9E1");
}

/// Ported: the string list editor round trip ("png, jpg" ↔ ["png", "jpg"], blanks dropped)
/// Covers: [F-UI-19]
/// Covers: [S-SET-02]
#[test]
fn a_comma_list_drops_blank_items() {
    assert_eq!(parse_list("png, , webp,"), ["png", "webp"]);
}
