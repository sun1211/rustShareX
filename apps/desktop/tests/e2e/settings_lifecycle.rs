//! Port of `$TS` `apps/desktop/e2e/settings-lifecycle.test.ts` (flow 02): the built app loads hand-written config files and
//! saves them back as the flow says. Every case launches its own app on a personal folder seeded with raw files.
//!
//! The cases that need a native file dialog answer, the Settings pages or the machine-specific files are `#[ignore]`d with
//! the step that owns the missing piece.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use serde_json::{Value, json};
use std::time::Duration;
use sx_e2e_client::harness::{read_application_config, trigger_job, wait_for};
use sx_e2e_client::session::{Session, SessionOptions};

/// The app launch of this file, seeded with raw files.
fn seeded(files: &[(&str, Value)]) -> SessionOptions {
    SessionOptions {
        app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
        seed: files
            .iter()
            .map(|(name, content)| ((*name).to_owned(), content.to_string()))
            .collect(),
        ..SessionOptions::default()
    }
}

/// Forces an ApplicationConfig.json save and waits until `check` holds for the file (`$TS` `saveAndRead`).
fn save_and_read(s: &mut Session, check: impl Fn(&Value) -> bool, label: &str) -> Result<Value, String> {
    trigger_job(&mut s.client, "settings.save", json!({}))?;
    let folder = s.personal_folder.clone();
    wait_for(Duration::from_secs(15), label, || {
        // A read racing the rename of the save is retried on the next poll
        read_application_config(&folder)
            .ok()
            .flatten()
            .filter(|json| check(json))
    })
}

/// Covers: [FS-02-08][F-SET-01][F-SET-08][F-HK-07] CheckPreReleaseUpdates becomes UpdateChannel PreRelease; [FS-02-11] HotkeyRepeatLimit 50 loads as 200; the save stamps the version
#[test]
fn fs_02_08_f_set_01_f_set_08_f_hk_07_checkprereleaseupdates_becomes_updatechannel_prerelease_fs_02_11_hotkeyrepeatlimit_50_loads_as_200_the_save_stamps_the_version()
 {
    // Scenario: 16.0.0 with the pre-release checkbox on and a repeat limit below the floor
    let options = seeded(&[(
        "ApplicationConfig.json",
        json!({
            "ApplicationVersion": "16.0.0",
            "CheckPreReleaseUpdates": true,
            "UpdateChannel": "Release",
            "HotkeyRepeatLimit": 50
        }),
    )]);
    let mut s = Session::start(&options).unwrap();
    // 1. The save rewrites the file: the version is no longer the old one
    let saved = save_and_read(
        &mut s,
        |j| j["ApplicationVersion"] != "16.0.0",
        "the file was saved again",
    );
    let outcome = saved.map(|json| {
        // 2. The migration moved the checkbox to the channel and the floor raised the limit
        assert_eq!(json["UpdateChannel"], "PreRelease", "{json}");
        assert_eq!(json["HotkeyRepeatLimit"], 200, "{json}");
        // 3. The rebuild marks its own files so the next load is not an upgrade (FS-02-09)
        assert!(json["RebuildVersion"].is_string(), "{json}");
    });
    s.close();
    outcome.unwrap();
}

/// Covers: [FS-02-09] no migration: UpdateChannel stays Release; [FS-02-11] the repeat limit floor still applies
#[test]
fn fs_02_09_no_migration_updatechannel_stays_release_fs_02_11_the_repeat_limit_floor_still_applies() {
    // Scenario: a file the rebuild wrote (version 21.0.0, RebuildVersion set) with the old checkbox and a low limit
    let options = seeded(&[(
        "ApplicationConfig.json",
        json!({
            "ApplicationVersion": "21.0.0",
            "RebuildVersion": "0.1.0",
            "CheckPreReleaseUpdates": true,
            "UpdateChannel": "Release",
            "HotkeyRepeatLimit": 50
        }),
    )]);
    let mut s = Session::start(&options).unwrap();
    let saved = save_and_read(
        &mut s,
        |j| j["HotkeyRepeatLimit"] == 200,
        "the file was saved again",
    );
    let outcome = saved.map(|json| {
        // No migration ran, so the channel stays; the floor still raises the limit
        assert_eq!(json["UpdateChannel"], "Release", "{json}");
        assert_eq!(json["HotkeyRepeatLimit"], 200, "{json}");
    });
    s.close();
    outcome.unwrap();
}

/// Covers: [FS-02-13] path and device values written by Windows survive the load → save cycle untouched
#[test]
fn fs_02_13_path_and_device_values_written_by_windows_survive_the_load_save_cycle_untouched() {
    // Windows-only values: a drive-letter folder, a DirectShow audio device and a gdigrab video source
    let options = seeded(&[(
        "ApplicationConfig.json",
        json!({
            "ApplicationVersion": "21.0.0",
            "RebuildVersion": "0.1.0",
            "UseCustomScreenshotsPath": true,
            "CustomScreenshotsPath": "C:\\Users\\me\\Pictures\\ShareX",
            "DefaultTaskSettings": { "CaptureSettings": { "FFmpegOptions": {
                "AudioSource": "virtual-audio-capturer", "VideoSource": "gdigrab"
            } } }
        }),
    )]);
    let mut s = Session::start(&options).unwrap();
    // 1. The app starts normally and writes the file back
    let saved = save_and_read(
        &mut s,
        |j| j["CustomScreenshotsPath"].is_string(),
        "the file was saved again",
    );
    let outcome = saved.map(|json| {
        // 2. The Windows values are kept as they were, so the file still works on Windows
        assert_eq!(json["CustomScreenshotsPath"], "C:\\Users\\me\\Pictures\\ShareX");
        let ffmpeg = &json["DefaultTaskSettings"]["CaptureSettings"]["FFmpegOptions"];
        assert_eq!(ffmpeg["AudioSource"], "virtual-audio-capturer", "{json}");
        assert_eq!(ffmpeg["VideoSource"], "gdigrab", "{json}");
    });
    s.close();
    outcome.unwrap();
}

/// Covers: [FS-02-02] the wrong-typed PlaySoundAfterCapture falls back to its default alone; [FS-02-14] unknown values are written back
#[test]
fn fs_02_02_the_wrong_typed_playsoundaftercapture_falls_back_to_its_default_alone_fs_02_14_unknown_values_are_written_back()
 {
    // Scenario: one hand-edited file with a wrong-typed value, its neighbour, an unknown enum name and an unknown key
    let options = seeded(&[(
        "ApplicationConfig.json",
        json!({
            "ApplicationVersion": "21.0.0",
            "RebuildVersion": "0.1.0",
            "HotkeyRepeatLimit": 50,
            "DefaultTaskSettings": { "GeneralSettings": { "PlaySoundAfterCapture": "maybe", "ToastWindowDuration": 7.5 } },
            "TrayMiddleClickAction": "FutureJob",
            "FutureSetting": { "a": [1, 2] }
        }),
    )]);
    let mut s = Session::start(&options).unwrap();
    let saved = save_and_read(
        &mut s,
        |j| j["HotkeyRepeatLimit"] == 200,
        "the file was saved again",
    );
    let outcome = saved.map(|json| {
        // Only the wrong-typed value fell back; its neighbour kept the seeded 7.5
        let general = &json["DefaultTaskSettings"]["GeneralSettings"];
        assert_eq!(general["PlaySoundAfterCapture"], true, "{general}");
        assert_eq!(general["ToastWindowDuration"], 7.5, "{general}");
        // Unknown values survived the save
        assert_eq!(json["TrayMiddleClickAction"], "FutureJob");
        assert_eq!(json["FutureSetting"], json!({ "a": [1, 2] }));
    });
    s.close();
    outcome.unwrap();
}

/// Covers: [FS-02-12] the plaintext proxy password leaves the JSON for the secret store and is still in use
#[test]
#[ignore = "needs a secret-store read hook: B-19 follow-up (control hook `platform.fake.secrets`)"]
fn fs_02_12_the_plaintext_proxy_password_leaves_the_json_for_the_secret_store_and_is_still_in_use() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-02-05][F-SET-03] UseMachineSpecificUploadersConfig: UploadersConfig-<machine>.json is created from the shared file
#[test]
#[ignore = "needs the machine name of the e2e platform: B-29"]
fn fs_02_05_f_set_03_usemachinespecificuploadersconfig_uploadersconfig_machine_json_is_created_from_the_shared_file()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-02-10][F-SET-04][F-SET-02] the custom hotkeys folder is loaded and saved; [FS-02-04] a default-using section is written as null
#[test]
#[ignore = "needs the hotkey settings document written by the app: B-17"]
fn fs_02_10_f_set_04_f_set_02_the_custom_hotkeys_folder_is_loaded_and_saved_fs_02_04_a_default_using_section_is_written_as_null()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-02-03][F-SET-10][F-SET-11] saves go through a temp file and keep a per-save backup and one weekly backup
#[test]
#[ignore = "needs the backup naming of the settings store checked end to end: B-16 follow-up"]
fn fs_02_03_f_set_10_f_set_11_saves_go_through_a_temp_file_and_keep_a_per_save_backup_and_one_weekly_backup()
{
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-02-06][F-SET-15] Export writes the archive; after a change, Import restores the exported file, keeps the old one and asks for a restart
#[test]
#[ignore = "needs a native file dialog answer hook (R5-13 gap): B-19 follow-up"]
fn fs_02_06_f_set_15_export_writes_the_archive_after_a_change_import_restores_the_exported_file_keeps_the_old_one_and_asks_for_a_restart()
 {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [FS-02-01][F-SET-06] a corrupt file falls back to .temp, then the per-save backup, then the newest weekly backup, then defaults
#[test]
fn fs_02_01_f_set_06_a_corrupt_file_falls_back_to_temp_then_the_per_save_backup_then_the_newest_weekly_backup_then_defaults()
 {
    let corrupt = Value::String("{ this is not json".into());
    // A readable file whose repeat limit tells which source was used
    let with_limit = |limit: u32| json!({ "ApplicationVersion": "21.0.0", "RebuildVersion": "0.1.0", "HotkeyRepeatLimit": limit });
    // One launch per link of the chain: (seeded files as raw text, the limit the load must end with)
    let raw = |name: &str, value: &Value| {
        (
            name.to_owned(),
            value.as_str().map_or_else(|| value.to_string(), str::to_owned),
        )
    };
    let cases = vec![
        // 1. The interrupted save left a good .temp next to the corrupt file
        (
            vec![
                raw("ApplicationConfig.json", &corrupt),
                raw("ApplicationConfig.json.temp", &with_limit(321)),
            ],
            321,
            ".temp used",
        ),
        // 2. No .temp: the per-save backup is next
        (
            vec![
                raw("ApplicationConfig.json", &corrupt),
                raw("Backup/ApplicationConfig.json", &with_limit(333)),
            ],
            333,
            "per-save backup used",
        ),
        // 3. Only weekly backups: the newest week wins
        (
            vec![
                raw("ApplicationConfig.json", &corrupt),
                raw("Backup/ApplicationConfig-2024-01-W02.json", &with_limit(411)),
                raw("Backup/ApplicationConfig-2024-05-W20.json", &with_limit(422)),
            ],
            422,
            "newest weekly backup used",
        ),
        // 4. Nothing readable: defaults (the repeat limit default is 500)
        (
            vec![raw("ApplicationConfig.json", &corrupt)],
            500,
            "defaults used",
        ),
    ];
    // One launch per corruption level, each falling back one step further.
    for (seed, limit, label) in cases {
        let options = SessionOptions {
            app: env!("CARGO_BIN_EXE_sharex-desktop").into(),
            seed,
            ..SessionOptions::default()
        };
        let mut s = Session::start(&options).unwrap();
        let saved = save_and_read(&mut s, |j| j["HotkeyRepeatLimit"] == limit, label);
        s.close();
        saved.unwrap();
    }
}

/// Covers: [FS-02-07][F-SET-17] the temp folder is deleted and only the newest N backups and logs are kept
#[test]
#[ignore = "needs the start-up cleanup run on the seeded folder: B-16 follow-up"]
fn fs_02_07_f_set_17_the_temp_folder_is_deleted_and_only_the_newest_n_backups_and_logs_are_kept() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [F-SET-16] Reset settings deletes the files and loads the defaults
#[test]
fn f_set_16_reset_settings_deletes_the_files_and_loads_the_defaults() {
    // Scenario: a stored repeat limit of 400
    let options = seeded(&[(
        "ApplicationConfig.json",
        json!({ "ApplicationVersion": "21.0.0", "RebuildVersion": "0.1.0", "HotkeyRepeatLimit": 400 }),
    )]);
    let mut s = Session::start(&options).unwrap();
    // 1. The reset command deletes the files and loads the defaults
    let reset = trigger_job(&mut s.client, "settings.reset", json!({}));
    // 2. The next save carries the defaults, not the 400 that was stored
    let outcome = reset.and_then(|_| {
        save_and_read(
            &mut s,
            |j| j["HotkeyRepeatLimit"] == 500,
            "the defaults after reset",
        )
    });
    s.close();
    outcome.unwrap();
}
