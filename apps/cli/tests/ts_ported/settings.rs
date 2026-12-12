//! What the desktop's settings files decide for the command line: the workflow's upload settings (file-name cleaning,
//! extension filters, the custom uploader index), its actions, the default sharing service and the favourite rows of the
//! history.
//!
//! Not ported from a `$TS` test: every expectation is read from the `$TS` sources named on each case (a mutation run of
//! the Rust program found these behaviours untested).

use crate::support::{Cli, EXIT_OK, body_of, calls_of, json_reply, mock, png};
use serde_json::{Value, json};
use sx_e2e_client::mock_http::MockServer;
use sx_platform::history_db::{FAVORITE_TAG, HistoryDb, HistoryItem};
use sx_platform::native::shell::history_db::NativeHistoryDb;

/// A mock host with two upload endpoints: `/one` and `/two`, each answering its own link.
fn two_endpoints() -> MockServer {
    let host = mock();
    host.reply("POST /one", json_reply(r#"{"link":"https://cdn.example/one"}"#));
    host.reply("POST /two", json_reply(r#"{"link":"https://cdn.example/two"}"#));
    host
}

/// The desktop's `UploadersConfig` with two custom uploaders (item 0 posts to `/one`, item 1 to `/two`); images go to
/// item 0 and the file destination to item 1 unless a workflow says otherwise.
fn uploaders_config(base: &str) -> Value {
    let item = |name: &str, path: &str| {
        json!({
            "Version": "17.0.0", "Name": name, "DestinationType": "ImageUploader, FileUploader",
            "RequestMethod": "POST", "RequestURL": format!("{base}/{path}"), "Body": "MultipartFormData",
            "FileFormName": "file", "URL": "{json:link}"
        })
    };
    json!({
        "CustomUploadersList": [item("First", "one"), item("Second", "two")],
        "CustomImageUploaderSelected": 0,
        "CustomFileUploaderSelected": 1
    })
}

/// A workflow that sends images to the custom image uploader; `extra` adds or replaces keys of its task settings.
fn workflow(description: &str, extra: &Value) -> Value {
    let mut task = json!({
        "Description": description, "Job": "ClipboardUpload",
        "UseDefaultDestinations": false, "ImageDestination": "CustomImageUploader"
    });
    // Each extra key replaces the one of the same name
    if let (Some(target), Some(changes)) = (task.as_object_mut(), extra.as_object()) {
        // Each extra key replaces the same key of the base settings
        for (key, value) in changes {
            target.insert(key.clone(), value.clone());
        }
    }
    json!({ "HotkeyInfo": { "Hotkey": "None" }, "TaskSettings": task })
}

/// The task settings of a workflow that owns its upload settings (it does not take the application's).
fn upload_settings(own: &Value) -> Value {
    json!({ "UseDefaultUploadSettings": false, "UploadSettings": own })
}

/// Covers: [F-HK-13]
/// Spec: `$TS` packages/core/src/services/upload-service.ts:173 (`prepareUploadFileName`) and
/// packages/core/src/features/pipeline/plan-upload.ts:86-92 (reserved URL characters become `_` when the setting is on).
#[test]
fn a_workflow_replaces_problematic_characters_of_the_file_name_only_when_its_upload_settings_say_so() {
    let host = two_endpoints();
    let cli = Cli::new();
    // Setup: two workflows with their own upload settings, one with the setting off and one on
    cli.write_personal(&[
        ("UploadersConfig.json", uploaders_config(&host.url())),
        (
            "HotkeysConfig.json",
            json!({ "Hotkeys": [
                workflow("keep", &upload_settings(&json!({ "FileUploadReplaceProblematicCharacters": false }))),
                workflow("clean", &upload_settings(&json!({ "FileUploadReplaceProblematicCharacters": true })))
            ] }),
        ),
    ]);
    cli.write("my pic&x (1).png", png(1, 1, 255, 0, 0));
    cli.run(&["upload", "my pic&x (1).png", "--workflow", "keep"])
        .exits(EXIT_OK);
    cli.run(&["upload", "my pic&x (1).png", "--workflow", "clean"])
        .exits(EXIT_OK);
    // Off: the name goes out as it is
    assert!(
        body_of(&host, 0).contains("filename=\"my pic&x (1).png\""),
        "{}",
        body_of(&host, 0)
    );
    // On: every character outside letters, digits and `-._~` became an underscore
    let cleaned = body_of(&host, 1);
    assert!(cleaned.contains("filename=\"my_pic_x__1_.png\""), "{cleaned}");
    assert!(!cleaned.contains("my pic"), "{cleaned}");
}

/// Covers: [F-HK-13]
/// Spec: `$TS` packages/core/src/features/uploaders/filters.ts:10-21,28-38 (the first filter whose extension list holds
/// the file's extension, dots and case ignored, names the destination) and upload-service.ts:112-115 (`destinationIdFor`).
#[test]
fn a_workflow_filter_routes_the_listed_extensions_to_its_uploader_and_the_others_to_the_normal_one() {
    let host = two_endpoints();
    let cli = Cli::new();
    // Setup: images normally go to /one; the filter sends .png and .gif files to the file uploader (/two)
    cli.write_personal(&[
        ("UploadersConfig.json", uploaders_config(&host.url())),
        (
            "HotkeysConfig.json",
            json!({ "Hotkeys": [workflow("by extension", &upload_settings(&json!({
                "UploaderFilters": [{ "Uploader": "CustomFileUploader", "Extensions": [".PNG", "gif"] }]
            })))] }),
        ),
    ]);
    // One upload per file; each goes where its extension sends it
    for name in ["a.png", "b.gif", "c.jpg"] {
        cli.write(name, png(1, 1, 255, 0, 0));
        cli.run(&["upload", name, "--workflow", "by extension"])
            .exits(EXIT_OK);
    }
    // The listed extensions (written with a dot and upper case, or bare) go to /two, the .jpg stays on /one
    assert_eq!(calls_of(&host), ["POST /two", "POST /two", "POST /one"]);
}

/// Covers: [F-HK-13]
/// Spec: `$TS` packages/core/src/services/upload-service.ts:145 (the override passes its index on),
/// packages/core/src/features/custom-uploader/uploaders.ts:126-129 (`pickItem`: the index is clamped to the list).
#[test]
fn a_workflow_picks_its_custom_uploader_by_index_only_when_it_overrides_and_clamps_the_index() {
    let host = two_endpoints();
    let cli = Cli::new();
    // Each workflow: (description, OverrideCustomUploader, CustomUploaderIndex, the endpoint that must answer)
    let rows = [
        ("second", true, 1, "POST /two"),
        ("first", true, 0, "POST /one"),
        // Off: the index is ignored and the uploader selected in the settings (item 0) is used
        ("off", false, 1, "POST /one"),
        // Past the end the last uploader is taken, below zero the first
        ("past the end", true, 99, "POST /two"),
        ("below zero", true, -4, "POST /one"),
    ];
    let workflows: Vec<Value> = rows
        .iter()
        .map(|(description, on, index, _)| {
            workflow(
                description,
                &json!({ "OverrideCustomUploader": on, "CustomUploaderIndex": index }),
            )
        })
        .collect();
    cli.write_personal(&[
        ("UploadersConfig.json", uploaders_config(&host.url())),
        ("HotkeysConfig.json", json!({ "Hotkeys": workflows })),
    ]);
    cli.write("a.png", png(1, 1, 255, 0, 0));
    // One upload per workflow, in order; each must reach the endpoint of its row
    for (description, _, _, _) in rows {
        cli.run(&["upload", "a.png", "--workflow", description])
            .exits(EXIT_OK);
    }
    let expected: Vec<&str> = rows.iter().map(|row| row.3).collect();
    assert_eq!(calls_of(&host), expected);
}

/// Covers: [F-UP-18]
/// Spec: `$TS` apps/cli/src/commands/share.ts:49-51 (the sharing service of `taskSettingsOf`: the default task
/// settings, or the workflow's, unless `--service` names one).
#[test]
fn share_uses_the_sharing_service_of_the_default_task_settings_or_of_the_workflow() {
    let cli = Cli::new();
    // Setup: the application's default is Tumblr (the program's own default, Email, would fail), one workflow uses LinkedIn
    cli.write_personal(&[
        (
            "ApplicationConfig.json",
            json!({ "DefaultTaskSettings": { "URLSharingServiceDestination": "Tumblr" } }),
        ),
        (
            "HotkeysConfig.json",
            json!({ "Hotkeys": [{
                "HotkeyInfo": { "Hotkey": "None" },
                "TaskSettings": {
                    "Description": "on linkedin", "Job": "ShareURL",
                    "UseDefaultDestinations": false, "URLSharingServiceDestination": "LinkedIn"
                }
            }] }),
        ),
    ]);
    // No flag: the default task settings' service, named in the JSON too
    let default = cli.run(&["share", "https://example.com/", "--json"]);
    default.exits(EXIT_OK).json_matches(&json!({
        "ok": true, "service": "Tumblr",
        "opened": ["https://www.tumblr.com/share?v=3&u=https%3A%2F%2Fexample.com%2F"]
    }));
    // A workflow: its own service
    cli.run(&["share", "https://example.com/", "--workflow", "on linkedin"])
        .exits(EXIT_OK)
        .stdout_is("https://www.linkedin.com/shareArticle?url=https%3A%2F%2Fexample.com%2F\n");
}

/// Covers: [F-T-32]
/// Spec: `$TS` apps/cli/src/commands/action.ts:20,28,30-35 (`--workflow` picks the task settings whose actions are listed;
/// text rows are `name TAB path` and `TAB (extensions)` when the action has a filter).
#[test]
fn action_list_with_a_workflow_lists_the_actions_of_that_workflow() {
    let cli = Cli::new();
    // Setup: the application has one action, the workflow owns another with an extension filter
    cli.write_personal(&[
        (
            "ApplicationConfig.json",
            json!({ "DefaultTaskSettings": { "ExternalPrograms": [
                { "IsActive": true, "Name": "Default action", "Path": "/bin/default", "Args": "", "Extensions": "" }
            ] } }),
        ),
        (
            "HotkeysConfig.json",
            json!({ "Hotkeys": [{
                "HotkeyInfo": { "Hotkey": "None" },
                "TaskSettings": {
                    "Description": "own actions", "Job": "ClipboardUpload", "UseDefaultActions": false,
                    "ExternalPrograms": [
                        { "IsActive": true, "Name": "Resize", "Path": "/bin/resize", "Args": "", "Extensions": "png, jpg" }
                    ]
                }
            }] }),
        ),
    ]);
    // No workflow: the default actions, a row without a filter has no third column
    cli.run(&["action", "list"])
        .exits(EXIT_OK)
        .stdout_is("Default action\t/bin/default\n");
    // The workflow: only its own action, with its filter in parentheses
    cli.run(&["action", "list", "--workflow", "own actions"])
        .exits(EXIT_OK)
        .stdout_is("Resize\t/bin/resize\t(png, jpg)\n");
}

/// Covers: [F-HIST-01][FS-17-01]
/// Spec: `$TS` apps/cli/src/commands/history.ts:21,38 (`--favorites` sets `filterFavorites`) and
/// packages/core/src/features/history/filter.ts:25-29 (favorites short-circuit the other filters).
#[test]
fn history_list_with_favorites_keeps_only_the_favourite_rows_whatever_the_type_filter() {
    let cli = Cli::new();
    // Setup: three rows, only the middle one carries the favourite tag
    let personal = cli.personal();
    std::fs::create_dir_all(&personal).expect("the personal folder");
    let db = NativeHistoryDb::open(&personal.join("History.db")).expect("the database opens");
    // One row per history entry, with its type, date and whether it is a favourite
    for (name, kind, date, favorite) in [
        ("holiday.png", "Image", "2026-01-01 10:00:00", false),
        ("notes.txt", "Text", "2026-01-02 10:00:00", true),
        ("report.pdf", "File", "2026-01-03 10:00:00", false),
    ] {
        let mut item = HistoryItem {
            file_name: name.to_owned(),
            file_path: format!("/p/{name}"),
            date_time: date.to_owned(),
            item_type: kind.to_owned(),
            host: "Host".to_owned(),
            url: format!("https://files.example/{name}"),
            ..HistoryItem::default()
        };
        // The favourite is a tag with no value
        if favorite {
            item.tags.insert(FAVORITE_TAG.to_owned(), None);
        }
        db.add(&item).expect("a row is added");
    }
    // Only the favourite; the type filter of another type does not remove it (the original lets favourites win)
    for args in [
        ["history", "list", "--favorites", "--json"].as_slice(),
        ["history", "list", "--favorites", "--type", "Image", "--json"].as_slice(),
    ] {
        let run = cli.run(args);
        run.exits(EXIT_OK);
        let names: Vec<String> = run.json().as_array().map_or_else(Vec::new, |rows| {
            rows.iter()
                .map(|row| row["fileName"].as_str().unwrap_or_default().to_owned())
                .collect()
        });
        assert_eq!(names, ["notes.txt"], "{}", run.describe());
    }
}
