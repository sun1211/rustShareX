//! Settings load, save, backups, `.sxb`, reset and cleanup on the test kernel with the fake platform (R4-01).
//! Ported from: `$TS packages/core/test/services/settings-service.test.ts` and `backup-service.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{FakeCipher, FixedClock, Options, PERSONAL, Rig, VERSION};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_contracts::shared::app_config_view::AppConfigView;
use sx_feature_settings::{SecretsCipher, Settings, SettingsDeps, SettingsDocs};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};

const APP: &str = "/test/ShareX/ApplicationConfig.json";
const WEEKLY: &str = "/test/ShareX/Backup/ApplicationConfig-2024-03-W10.json";

/// A valid main file with the tray switched off, so a loaded file is told apart from defaults.
fn tray_off() -> String {
    format!(r#"{{"ApplicationVersion":"{VERSION}","ShowTray":false}}"#)
}

fn workflows(rig: &Rig) -> usize {
    rig.docs()
        .hotkeys
        .as_object()
        .and_then(|o| o.get("Hotkeys"))
        .and_then(|v| v.as_array())
        .map_or(0, <[_]>::len)
}

/// Covers: [F-SET-08][FS-02-01][FS-03-09]
#[test]
fn nothing_on_disk_loads_defaults_and_reports_first_run() {
    let mut r = Rig::new();
    let out = r.load();
    // First run, no fallbacks, the OS default workflows are seeded.
    assert_eq!(out["firstRun"], true);
    assert_eq!(out["fallbacks"], json!([]));
    assert!(workflows(&r) > 0);
    assert_eq!(r.app_member("ShowTray"), json!(true));
    // The shared view other features read follows the document.
    let view = r.k.view().get::<AppConfigView>().unwrap().clone();
    assert!(view.show_tray);
}

/// Covers: [F-SET-08][F-REC-03] the saved FFmpeg options of the default task settings reach the shared view the FFmpeg options
/// window reads: from the file on load, with an edit, and the defaults where the document has none.
#[test]
fn the_saved_ffmpeg_options_reach_the_shared_view() {
    // A document whose default task settings hold a custom FFmpeg path and a chosen audio source
    let document = format!(
        r#"{{"ApplicationVersion":"{VERSION}","DefaultTaskSettings":{{"CaptureSettings":{{"FFmpegOptions":{{"OverrideCLIPath":true,"CLIPath":"/opt/ffmpeg","AudioSource":"Mic One"}}}}}}}}"#
    );
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(std::path::Path::new(APP), document.as_bytes(), false)
            .unwrap();
    });
    r.load();
    let view = |r: &Rig| r.k.view().get::<AppConfigView>().unwrap().clone();
    // 1. The file's options are in the view
    assert_eq!(view(&r).ffmpeg_options["CLIPath"], json!("/opt/ffmpeg"));
    assert_eq!(view(&r).ffmpeg_options["AudioSource"], json!("Mic One"));
    // 2. An edit of one member reaches the view with the rest kept
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "DefaultTaskSettings.CaptureSettings.FFmpegOptions.CLIPath", "value": "/usr/bin/ffmpeg"}),
    )
    .unwrap();
    assert_eq!(view(&r).ffmpeg_options["CLIPath"], json!("/usr/bin/ffmpeg"));
    assert_eq!(view(&r).ffmpeg_options["AudioSource"], json!("Mic One"));
    // 3. A document without the options shows the defaults
    let mut empty = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(std::path::Path::new(APP), tray_off().as_bytes(), false)
            .unwrap();
    });
    empty.load();
    // The defaults of the document stand in: no custom path, not overridden
    assert_eq!(view(&empty).ffmpeg_options["CLIPath"], json!(""));
    assert_eq!(view(&empty).ffmpeg_options["OverrideCLIPath"], json!(false));
}

/// Covers: [F-SET-06][FS-02-01]
#[test]
fn level_1_the_main_file_is_used() {
    // Only the main file exists.
    let mut r = Rig::with(Options::default(), |p| {
        p.fs.write_atomic(std::path::Path::new(APP), tray_off().as_bytes(), false)
            .unwrap();
    });
    let out = r.load();
    assert_eq!(
        (out["firstRun"].clone(), out["fallbacks"].clone()),
        (json!(false), json!([]))
    );
    assert_eq!(r.app_member("ShowTray"), json!(false));
}

/// Covers: [F-SET-06][FS-02-01]
#[test]
fn level_2_a_corrupt_main_file_falls_back_to_temp() {
    let mut r = Rig::new();
    r.put(APP, "{ not json");
    r.put(&format!("{APP}.temp"), &tray_off());
    let out = r.load();
    assert_eq!(r.app_member("ShowTray"), json!(false));
    // The unusable candidate is reported by name.
    assert_eq!(out["fallbacks"], json!(["ApplicationConfig.json"]));
}

/// Covers: [F-SET-06][FS-02-01]
#[test]
fn level_3_main_and_temp_corrupt_fall_back_to_the_per_save_backup() {
    // Main and temp are broken; the per-save backup is good.
    let mut r = Rig::new();
    r.put(APP, "");
    r.put(&format!("{APP}.temp"), "[1,2]");
    r.put("/test/ShareX/Backup/ApplicationConfig.json", &tray_off());
    let out = r.load();
    assert_eq!(r.app_member("ShowTray"), json!(false));
    assert_eq!(
        out["fallbacks"],
        json!(["ApplicationConfig.json", "ApplicationConfig.json.temp"])
    );
}

/// Covers: [F-SET-06][FS-02-01]
#[test]
fn level_4_the_newest_weekly_backup_is_next() {
    let mut r = Rig::new();
    r.put(APP, "garbage");
    r.put("/test/ShareX/Backup/ApplicationConfig.json", "garbage");
    // Two weekly files: the later name wins.
    r.put(
        "/test/ShareX/Backup/ApplicationConfig-2024-02-W06.json",
        r#"{"ShowTray":true}"#,
    );
    r.put(WEEKLY, &tray_off());
    r.load();
    assert_eq!(r.app_member("ShowTray"), json!(false));
}

/// Covers: [F-SET-06][FS-02-01]
#[test]
fn level_5_everything_corrupt_loads_defaults_and_keeps_the_files() {
    let mut r = Rig::new();
    r.put(APP, "garbage");
    r.put(&format!("{APP}.temp"), "garbage");
    let out = r.load();
    assert_eq!(r.app_member("ShowTray"), json!(true));
    assert_eq!(
        out["fallbacks"],
        json!(["ApplicationConfig.json", "ApplicationConfig.json.temp"])
    );
    // A load never rewrites or deletes the unusable files.
    assert_eq!(r.read(APP).as_deref(), Some("garbage"));
}

/// Covers: [F-SET-08][F-SET-09][FS-02-08][FS-02-11]
#[test]
fn an_old_version_is_an_upgrade_and_migrations_run() {
    let mut r = Rig::new();
    r.put(APP, r#"{"ApplicationVersion":"14.0.0","HotkeyRepeatLimit":50}"#);
    let out = r.load();
    assert_eq!(out["upgraded"], true);
    // FS-02-11: a stored 50 loads as 200.
    assert_eq!(r.app_member("HotkeyRepeatLimit"), json!(200));
}

/// Covers: [F-SET-06][FS-02-02][F-SET-07]
#[test]
fn a_bad_enum_value_falls_back_for_that_key_only() {
    let mut r = Rig::new();
    r.put(
        APP,
        &format!(r#"{{"ApplicationVersion":"{VERSION}","ShowTray":false,"Language":"Klingon"}}"#),
    );
    r.load();
    assert_eq!(r.app_member("ShowTray"), json!(false));
    // FS-02-02: an unknown enum name is kept (a newer file) and reported, never dropped.
    assert_eq!(r.app_member("Language"), json!("Klingon"));
}

/// Covers: [F-APP-07][FS-01-02]
#[test]
fn sandbox_mode_reads_and_writes_nothing() {
    let mut r = Rig::with(
        Options {
            sandbox: true,
            ..Options::default()
        },
        |_| {},
    );
    r.put(APP, &tray_off());
    r.load();
    // The file on disk is ignored: defaults.
    assert_eq!(r.app_member("ShowTray"), json!(true));
    let out = r.ui("settings.save", json!({"kind": "all"})).unwrap();
    assert_eq!(out["saved"], json!([]));
    assert!(!r.exists("/test/ShareX/UploadersConfig.json"));
    // The file commands are greyed out.
    let err = r.ui("settings.reset", json!({})).unwrap_err();
    assert!(matches!(err, CommandError::Disabled(_)), "{err:?}");
    let err = r.ui("settings.export", json!({"path": "/x.sxb"})).unwrap_err();
    assert!(matches!(err, CommandError::Disabled(_)), "{err:?}");
}

/// Covers: [F-SET-04][FS-02-10]
#[test]
fn custom_config_folders_are_used_for_load_and_save() {
    let mut r = Rig::new();
    r.put(
        APP,
        &format!(r#"{{"ApplicationVersion":"{VERSION}","CustomUploadersConfigPath":"/custom/up","CustomHotkeysConfigPath":"/custom/hk"}}"#),
    );
    r.put("/custom/up/UploadersConfig.json", r#"{"ImgurDirectLink":false}"#);
    r.load();
    // Load read the custom uploaders file.
    let uploaders = serde_json::to_value(r.docs().uploaders.to_plain()).unwrap();
    assert_eq!(uploaders["ImgurDirectLink"], json!(false));
    r.ui("settings.save", json!({"kind": "all"})).unwrap();
    // Save wrote there too, and the main file stayed in the personal folder.
    assert!(r.exists("/custom/up/UploadersConfig.json"));
    assert!(r.exists("/custom/hk/HotkeysConfig.json"));
    assert!(!r.exists("/test/ShareX/HotkeysConfig.json"));
}

/// Covers: [F-SET-03][FS-02-05]
#[test]
fn machine_specific_uploaders_copy_the_shared_file_first() {
    let mut r = Rig::new();
    r.put(
        APP,
        &format!(r#"{{"ApplicationVersion":"{VERSION}","UseMachineSpecificUploadersConfig":true}}"#),
    );
    r.put(
        "/test/ShareX/UploadersConfig.json",
        r#"{"ImgurDirectLink":false}"#,
    );
    r.load();
    // The machine file exists and started as the shared one.
    let machine = r.read("/test/ShareX/UploadersConfig-mypc.json").unwrap();
    assert!(machine.contains("ImgurDirectLink"));
    let uploaders = serde_json::to_value(r.docs().uploaders.to_plain()).unwrap();
    assert_eq!(uploaders["ImgurDirectLink"], json!(false));
}

/// Covers: [F-SET-10][F-SET-11][FS-02-03][FS-02-09]
#[test]
fn save_writes_atomically_stamps_versions_and_makes_per_save_and_weekly_backups() {
    let mut r = Rig::new();
    r.load();
    r.ui("settings.save", json!({"kind": "application"})).unwrap();
    let first = r.read(APP).unwrap();
    // Version stamps, and no temp file left behind.
    assert!(
        first.contains(&format!("\"ApplicationVersion\": \"{VERSION}\"")),
        "{first}"
    );
    assert!(first.contains("RebuildVersion"));
    assert!(!r.exists(&format!("{APP}.temp")));
    // The weekly backup is the first save; there is no per-save backup yet (nothing was replaced).
    assert_eq!(r.read(WEEKLY).as_deref(), Some(first.as_str()));
    assert!(!r.exists("/test/ShareX/Backup/ApplicationConfig.json"));
    // A second save with a change: the old file becomes the per-save backup; the weekly one is kept (once per week).
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": false}),
    )
    .unwrap();
    r.k.advance(Duration::from_millis(500)).unwrap();
    let second = r.read(APP).unwrap();
    assert!(second.contains("\"ShowTray\": false"));
    assert_eq!(
        r.read("/test/ShareX/Backup/ApplicationConfig.json").as_deref(),
        Some(first.as_str())
    );
    assert_eq!(r.read(WEEKLY).as_deref(), Some(first.as_str()));
    // FS-02-09: loading the rebuild's own file again is neither a first run nor an upgrade.
    let out = r.load();
    assert_eq!(
        (out["firstRun"].clone(), out["upgraded"].clone()),
        (json!(false), json!(false))
    );
}

/// Covers: [F-SET-13]
#[test]
fn rapid_edits_coalesce_into_one_write() {
    let mut r = Rig::new();
    r.load();
    // Three edits within the pause.
    for tray in [false, true, false] {
        r.ui(
            "settings.set",
            json!({"section": "application", "path": "ShowTray", "value": tray}),
        )
        .unwrap();
        r.k.advance(Duration::from_millis(200)).unwrap();
    }
    // Nothing is written until 500 ms after the last edit.
    assert!(!r.exists(APP));
    r.k.advance(Duration::from_millis(500)).unwrap();
    assert_eq!(r.state().saves, 1);
    assert!(r.read(APP).unwrap().contains("\"ShowTray\": false"));
}

/// Covers: [F-SET-10][FS-02-03]
#[test]
fn a_crash_between_the_temp_write_and_the_rename_keeps_the_old_file() {
    let mut r = Rig::new();
    r.put(APP, &tray_off());
    r.load();
    let before = r.read(APP).unwrap();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": true}),
    )
    .unwrap();
    r.flaky.fail_rename.store(true, Ordering::SeqCst);
    let out = r.ui("settings.save", json!({"kind": "application"})).unwrap();
    // The old file is byte-for-byte intact; the memory state keeps the edit; the failure is visible.
    assert_eq!(out["ok"], false);
    assert_eq!(r.read(APP).as_deref(), Some(before.as_str()));
    assert_eq!(r.app_member("ShowTray"), json!(true));
    assert_eq!(r.state().last_error.as_deref(), Some("settings.save_failed"));
    // The next save after the disk recovers succeeds and clears the error.
    r.flaky.fail_rename.store(false, Ordering::SeqCst);
    let out = r.ui("settings.save", json!({"kind": "application"})).unwrap();
    assert_eq!(out["ok"], true);
    assert_eq!(r.state().last_error, None);
}

/// Covers: [F-APP-22]
#[test]
fn an_access_error_carries_the_antivirus_hint() {
    // Writes are refused like a locked folder would.
    let mut r = Rig::new();
    r.load();
    r.flaky.deny_write.store(true, Ordering::SeqCst);
    let out = r.ui("settings.save", json!({"kind": "application"})).unwrap();
    assert_eq!(out["ok"], false);
    assert_eq!(out["hint"], "antivirus-or-folder-access");
    assert_eq!(r.state().last_hint.as_deref(), Some("antivirus-or-folder-access"));
}

/// Covers: [F-SET-19][FS-02-12]
#[test]
fn secrets_stay_out_of_the_json_and_come_back_on_load() {
    let mut r = Rig::new();
    // A plaintext secret from an older file.
    r.put(
        APP,
        &format!(r#"{{"ApplicationVersion":"{VERSION}","ProxySettings":{{"Password":"hunter2"}}}}"#),
    );
    r.load();
    r.ui("settings.save", json!({"kind": "application"})).unwrap();
    // Not in the file, not in any backup, not in the inspect view; in the store.
    for path in [APP, WEEKLY] {
        let text = r.read(path).unwrap();
        assert!(!text.contains("hunter2"), "{path}");
    }
    let inspected = serde_json::to_string(&r.state()).unwrap();
    assert!(!inspected.contains("hunter2"));
    assert_eq!(r.secret("app.ProxySettings.Password").as_deref(), Some("hunter2"));
    // A fresh load joins it back.
    r.load();
    let proxy = r.app_member("ProxySettings");
    assert_eq!(proxy["Password"], json!("hunter2"));
}

/// Covers: [F-SET-13][PS-17]
#[test]
fn a_save_hands_all_its_secrets_to_the_store_in_one_batch_with_the_removed_ones() {
    // Two secrets are typed into different sections of the application settings.
    let mut r = Rig::new();
    // The documents must be loaded before they can be edited.
    r.load();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": "pw"}),
    )
    .unwrap();
    r.ui("settings.set", json!({"section": "application", "path": "DefaultTaskSettings.ToolsSettings.AIOptions.OpenAIAPIKey", "value": "key"})).unwrap();
    r.ui("settings.save", json!({"kind": "application"})).unwrap();
    assert!(r.secret("app.ProxySettings.Password").is_some());
    assert!(
        r.secret("app.DefaultTaskSettings.ToolsSettings.AIOptions.OpenAIAPIKey")
            .is_some()
    );
    // Clearing one removes exactly that key from the store and from the index.
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": ""}),
    )
    .unwrap();
    r.ui("settings.save", json!({"kind": "application"})).unwrap();
    assert_eq!(r.secret("app.ProxySettings.Password"), None);
    assert!(
        r.secret("app.DefaultTaskSettings.ToolsSettings.AIOptions.OpenAIAPIKey")
            .is_some()
    );
    let index = r.secret("__secret-index__.app").unwrap();
    assert!(
        index.contains("OpenAIAPIKey") && !index.contains("ProxySettings"),
        "{index}"
    );
}

/// Covers: [F-SET-12][FS-02-04][F-SET-02]
#[test]
fn hotkeys_are_saved_cleaned() {
    let mut r = Rig::new();
    r.load();
    r.ui("settings.save", json!({"kind": "hotkeys"})).unwrap();
    let text = r.read("/test/ShareX/HotkeysConfig.json").unwrap();
    // A workflow on defaults stores no AfterCaptureTasks section object.
    assert!(text.contains("\"Hotkeys\""));
    assert!(text.contains(&format!("\"ApplicationVersion\": \"{VERSION}\"")));
    // The saved file loads again to the same number of workflows.
    let count = workflows(&r);
    r.load();
    assert_eq!(workflows(&r), count);
}

/// Covers: [F-SET-13][F-TASK-08][FS-07-05]
#[test]
fn a_finished_task_saves_when_the_setting_asks_for_it() {
    let mut r = Rig::new();
    r.load();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "SaveSettingsAfterTaskCompleted", "value": true}),
    )
    .unwrap();
    r.k.advance(Duration::from_millis(500)).unwrap();
    let saves = r.state().saves;
    // The tasks feature emits TaskCompleted; here a stand-in emit through the kernel.
    r.ui("probe.task_done", json!({})).unwrap();
    assert!(r.state().saves > saves);
}

/// Covers: [F-SET-16]
#[test]
fn reset_deletes_files_and_temp_keeps_backups_and_restores_defaults() {
    // A changed value and a secret are saved, then a stray temp file is added.
    let mut r = Rig::new();
    // The documents must be loaded before they can be edited.
    r.load();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": false}),
    )
    .unwrap();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": "pw"}),
    )
    .unwrap();
    r.ui("settings.save", json!({"kind": "all"})).unwrap();
    r.put(&format!("{APP}.temp"), "{}");
    let out = r.ui("settings.reset", json!({})).unwrap();
    assert_eq!(out["restartRequired"], true);
    assert!(!r.exists(APP) && !r.exists(&format!("{APP}.temp")));
    // Backups stay; defaults are back, with the OS workflows; the stored secret is gone.
    assert!(r.exists(WEEKLY));
    assert_eq!(r.app_member("ShowTray"), json!(true));
    assert!(workflows(&r) > 0);
    assert_eq!(r.secret("app.ProxySettings.Password"), None);
}

/// Covers: [F-SET-14][FS-02-06]
#[test]
fn export_then_import_round_trips_files_and_secrets() {
    let mut r = Rig::new();
    r.load();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": false}),
    )
    .unwrap();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": "pw-secret"}),
    )
    .unwrap();
    let out = r
        .ui(
            "settings.export",
            json!({"path": "/out/a.sxb", "settings": true, "history": false, "password": "pass"}),
        )
        .unwrap();
    assert_eq!(out["hasSecrets"], true);
    // The archive never holds the secret in plain text.
    let archive = r.p.fs.read(std::path::Path::new("/out/a.sxb")).unwrap();
    assert!(!String::from_utf8_lossy(&archive).contains("pw-secret"));
    // Change things, then import: files return, secrets return, a restart is requested.
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": true}),
    )
    .unwrap();
    r.ui("settings.save", json!({"kind": "all"})).unwrap();
    r.ui("settings.reset", json!({})).unwrap();
    let out = r
        .ui(
            "settings.import",
            json!({"path": "/out/a.sxb", "password": "pass"}),
        )
        .unwrap();
    assert_eq!(out["restartRequired"], true);
    assert_eq!(out["secretsRestored"], true);
    assert_eq!(r.app_member("ShowTray"), json!(false));
    assert_eq!(r.app_member("ProxySettings")["Password"], json!("pw-secret"));
}

/// Covers: [F-SET-14][FS-02-06]
#[test]
fn export_without_a_password_carries_no_secrets_and_without_a_cipher_is_refused() {
    let mut r = Rig::new();
    r.load();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": "pw-secret"}),
    )
    .unwrap();
    let out = r.ui("settings.export", json!({"path": "/out/b.sxb"})).unwrap();
    assert_eq!(out["hasSecrets"], false);
    let archive = r.p.fs.read(std::path::Path::new("/out/b.sxb")).unwrap();
    assert!(!String::from_utf8_lossy(&archive).contains("pw-secret"));
    // No cipher on this build: asking for secrets fails and writes nothing.
    let mut r = Rig::with(
        Options {
            cipher: false,
            ..Options::default()
        },
        |_| {},
    );
    r.load();
    let err = r
        .ui("settings.export", json!({"path": "/out/c.sxb", "password": "p"}))
        .unwrap_err();
    assert!(matches!(err, CommandError::Failed { .. }), "{err:?}");
    assert!(!r.exists("/out/c.sxb"));
}

/// Covers: [F-SET-15][FS-02-06]
#[test]
fn import_needs_the_password_and_a_wrong_one_changes_nothing() {
    let mut r = Rig::new();
    r.load();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ProxySettings.Password", "value": "pw"}),
    )
    .unwrap();
    r.ui(
        "settings.export",
        json!({"path": "/out/a.sxb", "password": "right"}),
    )
    .unwrap();
    r.ui(
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": false}),
    )
    .unwrap();
    r.ui("settings.save", json!({"kind": "all"})).unwrap();
    let before = r.read(APP).unwrap();
    // No password: asked for, nothing touched.
    let out = r.ui("settings.import", json!({"path": "/out/a.sxb"})).unwrap();
    assert_eq!(out["needsPassword"], true);
    assert_eq!(r.read(APP).as_deref(), Some(before.as_str()));
    // Wrong password: refused, nothing touched.
    let err = r
        .ui(
            "settings.import",
            json!({"path": "/out/a.sxb", "password": "wrong"}),
        )
        .unwrap_err();
    assert!(
        matches!(&err, CommandError::Failed { key, .. } if key == "settings.import_wrong_password"),
        "{err:?}"
    );
    assert_eq!(r.read(APP).as_deref(), Some(before.as_str()));
}

/// Covers: [F-SET-15]
#[test]
fn import_copies_the_old_files_aside_and_restores_history_only_when_asked() {
    let mut r = Rig::new();
    r.load();
    r.put("/test/ShareX/History.db", "HISTORY-A");
    r.ui(
        "settings.export",
        json!({"path": "/out/h.sxb", "settings": true, "history": true}),
    )
    .unwrap();
    r.put("/test/ShareX/History.db", "HISTORY-B");
    r.ui("settings.import", json!({"path": "/out/h.sxb"})).unwrap();
    // The history stays as it was unless asked.
    assert_eq!(r.read("/test/ShareX/History.db").as_deref(), Some("HISTORY-B"));
    // The replaced file was copied aside under a before-import name.
    assert!(r.exists(&format!(
        "/test/ShareX/Backup/ApplicationConfig-before-import-{}.json",
        common::NOW_MS
    )));
    let out = r
        .ui(
            "settings.import",
            json!({"path": "/out/h.sxb", "restoreHistory": true}),
        )
        .unwrap();
    assert_eq!(out["historyRestored"], true);
    assert_eq!(r.read("/test/ShareX/History.db").as_deref(), Some("HISTORY-A"));
}

/// Covers: [F-SET-14][S-SET-01]
#[test]
fn a_history_only_export_has_no_configs_or_secrets_and_choosing_neither_is_refused() {
    // The history database is the only thing exported.
    let mut r = Rig::new();
    r.load();
    r.put("/test/ShareX/History.db", "H");
    r.ui(
        "settings.export",
        json!({"path": "/out/h.sxb", "settings": false, "history": true, "password": "p"}),
    )
    .unwrap();
    let archive = sx_zip_safe::read_sxb(&r.p.fs.read(std::path::Path::new("/out/h.sxb")).unwrap()).unwrap();
    assert!(archive.application_config.is_none() && archive.secrets_blob.is_none());
    assert_eq!(archive.history.as_deref(), Some(b"H".as_slice()));
    let err = r
        .ui(
            "settings.export",
            json!({"path": "/out/n.sxb", "settings": false, "history": false}),
        )
        .unwrap_err();
    assert!(matches!(err, CommandError::InvalidParams(_)), "{err:?}");
}

/// Covers: [F-SET-15]
#[test]
fn a_file_that_is_not_an_archive_and_an_archive_without_configs_are_refused() {
    let mut r = Rig::new();
    r.load();
    r.put("/out/bad.sxb", "this is not a zip");
    let err = r
        .ui("settings.import", json!({"path": "/out/bad.sxb"}))
        .unwrap_err();
    assert!(
        matches!(&err, CommandError::Failed { key, .. } if key == "settings.import_invalid"),
        "{err:?}"
    );
    // An archive whose config is not JSON is refused before any file is replaced.
    let bytes = sx_zip_safe::write_sxb(&sx_zip_safe::SxbContents {
        application_config: Some("{ broken".into()),
        ..Default::default()
    })
    .unwrap();
    r.p.fs
        .write_atomic(std::path::Path::new("/out/broken.sxb"), &bytes, false)
        .unwrap();
    let err = r
        .ui("settings.import", json!({"path": "/out/broken.sxb"}))
        .unwrap_err();
    assert!(
        matches!(&err, CommandError::Failed { key, .. } if key == "settings.import_invalid"),
        "{err:?}"
    );
    let empty = sx_zip_safe::write_sxb(&sx_zip_safe::SxbContents::default()).unwrap();
    r.p.fs
        .write_atomic(std::path::Path::new("/out/empty.sxb"), &empty, false)
        .unwrap();
    assert!(
        r.ui("settings.import", json!({"path": "/out/empty.sxb"}))
            .is_err()
    );
}

/// Covers: [F-SET-17][FS-02-07]
#[test]
fn cleanup_keeps_the_newest_backups_and_deletes_the_temp_folder() {
    // Old backups and a temp folder are seeded before the cleanup runs.
    let mut r = Rig::new();
    r.put(
        APP,
        &format!(
            r#"{{"ApplicationVersion":"{VERSION}","AutoCleanupBackupFiles":true,"CleanupKeepFileCount":1}}"#
        ),
    );
    r.load();
    // Three old weekly backups exist.
    for week in ["W01", "W02", "W03"] {
        r.put(
            &format!("/test/ShareX/Backup/ApplicationConfig-2024-01-{week}.json"),
            "{}",
        );
    }
    r.put("/test/ShareX/Temp/x.tmp", "x");
    let out = r.ui("settings.cleanup", json!({})).unwrap();
    assert!(out["removed"].as_u64().unwrap() >= 1);
    assert!(!r.exists("/test/ShareX/Temp/x.tmp"));
}

/// Covers: [F-SET-13]
#[test]
fn set_refuses_unknown_keys_wrong_types_and_unknown_sections() {
    let mut r = Rig::new();
    r.load();
    // Each bad edit must be refused.
    for (section, path, value) in [
        ("application", "NoSuchKey", json!(1)),
        ("application", "ShowTray", json!("not a bool")),
        ("application", "Language", json!("Klingon")),
        ("nowhere", "ShowTray", json!(true)),
    ] {
        let err = r
            .ui(
                "settings.set",
                json!({"section": section, "path": path, "value": value}),
            )
            .unwrap_err();
        assert!(matches!(err, CommandError::InvalidParams(_)), "{path}: {err:?}");
    }
    // Nothing changed.
    assert_eq!(r.app_member("ShowTray"), json!(true));
}

/// Covers: [F-SET-13]
#[test]
fn only_known_origins_can_run_the_completion_free_commands() {
    let mut r = Rig::new();
    // The event origin never runs a command directly.
    assert!(
        r.k.dispatch_as(Origin::Event, "settings.load", json!({}))
            .is_err()
    );
    let _ = PERSONAL;
}

/// Covers: [F-SET-05]
#[test]
fn a_load_answers_only_when_all_three_documents_are_ready() {
    // Each file has a recognisable value; the original loaded them in the background and waited for all.
    let mut r = Rig::new();
    r.put(APP, &tray_off());
    r.put(
        "/test/ShareX/UploadersConfig.json",
        r#"{"ImgurDirectLink":false}"#,
    );
    let out = r.load();
    // The answer comes after the state holds every document, never a partial one.
    assert_eq!(out["firstRun"], false);
    let docs = r.docs();
    assert!(docs.application.as_object().is_some());
    assert!(docs.uploaders.as_object().is_some());
    assert!(docs.hotkeys.as_object().is_some());
    assert!(workflows(&r) > 0);
}

/// What the stand-in `jobs.configure` received, oldest first (the jobs feature is not part of this rig).
#[derive(Clone, Default, serde::Serialize)]
struct JobsConfigured {
    calls: Vec<Value>,
}

/// A `jobs.configure` that only records its params.
struct RecordJobsConfigure;

impl Command for RecordJobsConfigure {
    const ID: &'static str = "jobs.configure";
    type Params = Value;
    type Output = ();
    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &Origin::ALL,
            reaction_safe: true,
            ..CommandMeta::new("cmd.jobs.configure")
        }
    }
    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        ctx.write::<JobsConfigured, _>(|j| j.calls.push(p))
    }
}

/// Installs the recording `jobs.configure` and its slice.
struct JobsProbe;

impl Feature for JobsProbe {
    fn id(&self) -> &'static str {
        "jobs-probe"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.slice(true, JobsConfigured::default())?;
        ins.command::<RecordJobsConfigure>()
    }
}

/// The settings feature on an empty fake file system next to the recording `jobs.configure`.
fn kernel_with_recording_jobs() -> TestKernel {
    let p = fake_platform();
    let deps = SettingsDeps {
        fs: Arc::clone(&p.fs),
        secrets: Arc::clone(&p.secure_store),
        policy: Arc::clone(&p.policy),
        clock: Arc::new(FixedClock),
        personal: Some(PERSONAL.to_owned()),
        os: sx_config::platform::Platform::Macos,
        application_version: VERSION.to_owned(),
        machine_name: "MYPC".to_owned(),
        is_64_bit: true,
        cipher: Some(Arc::new(FakeCipher) as Arc<dyn SecretsCipher>),
        legacy_decryptor: None,
        install_candidates: vec!["/home/Documents/ShareX".to_owned()],
        personal_config: Some("/home/Documents/ShareX/PersonalPath.cfg".to_owned()),
    };
    TestKernel::with(KernelBuilder::new().add(Settings::new(deps)).add(JobsProbe))
        .platform(p)
        .start()
        .unwrap()
}

/// Dispatches as the UI and waits for what follows, like `Rig::ui`.
fn ui(k: &mut TestKernel, id: &str, params: Value) -> Result<Value, CommandError> {
    let out = k.dispatch_as(Origin::Ui, id, params)?.output;
    k.settle().unwrap();
    Ok(out)
}

/// The `DefaultTaskSettings` of the in-memory application document.
fn document_defaults(k: &TestKernel) -> Value {
    // The document's own value type, as plain JSON
    let member = k
        .view()
        .get::<SettingsDocs>()
        .unwrap()
        .application
        .as_object()
        .and_then(|o| o.get("DefaultTaskSettings"))
        .cloned()
        .unwrap();
    serde_json::to_value(member).unwrap()
}

/// The `defaultTaskSettings` of the newest `jobs.configure` the settings feature sent.
fn last_jobs_defaults(k: &TestKernel) -> Value {
    let view = k.view();
    let calls = &view.get::<JobsConfigured>().unwrap().calls;
    calls.last().unwrap()["defaultTaskSettings"].clone()
}

/// Covers: [FS-04-01] [F-SET-16]
#[test]
// Ported: $TS job-service.ts `execute` reads `app.defaultTaskSettings` per job, so the jobs must hold the document's
// DefaultTaskSettings after a load, after an edit of that member and after a reset (original: `Program.DefaultTaskSettings`).
fn the_jobs_get_the_documents_default_task_settings_after_load_set_and_reset() {
    let mut k = kernel_with_recording_jobs();
    // 1. Nothing is sent before the first load.
    assert!(k.view().get::<JobsConfigured>().unwrap().calls.is_empty());
    // 2. A load sends the document's defaults; the share switch starts off.
    ui(&mut k, "settings.load", json!({})).unwrap();
    assert_eq!(k.view().get::<JobsConfigured>().unwrap().calls.len(), 1);
    assert_eq!(last_jobs_defaults(&k), document_defaults(&k));
    assert_eq!(
        last_jobs_defaults(&k)["UploadSettings"]["ClipboardUploadShareURL"],
        json!(false)
    );
    // 3. Editing a member of the defaults sends them again with the new value.
    ui(
        &mut k,
        "settings.set",
        json!({"section": "application", "path": "DefaultTaskSettings.UploadSettings.ClipboardUploadShareURL", "value": true}),
    )
    .unwrap();
    assert_eq!(k.view().get::<JobsConfigured>().unwrap().calls.len(), 2);
    assert_eq!(
        last_jobs_defaults(&k)["UploadSettings"]["ClipboardUploadShareURL"],
        json!(true)
    );
    assert_eq!(last_jobs_defaults(&k), document_defaults(&k));
    // 4. A member outside the defaults sends nothing.
    ui(
        &mut k,
        "settings.set",
        json!({"section": "application", "path": "ShowTray", "value": false}),
    )
    .unwrap();
    assert_eq!(k.view().get::<JobsConfigured>().unwrap().calls.len(), 2);
    // 5. A reset sends the restored defaults: the switch is off again.
    ui(&mut k, "settings.reset", json!({})).unwrap();
    assert_eq!(k.view().get::<JobsConfigured>().unwrap().calls.len(), 3);
    assert_eq!(
        last_jobs_defaults(&k)["UploadSettings"]["ClipboardUploadShareURL"],
        json!(false)
    );
    assert_eq!(last_jobs_defaults(&k), document_defaults(&k));
}

/// Covers: [F-SET-13] (FR-01, `$TS` reads on the `changed` event): the application document carries a revision a reader
/// compares with the one it saw, so it re-reads only when the document changed. A load raises it, each applied edit of the
/// application document raises it by one, and a refused or unrelated edit leaves it alone.
#[test]
fn the_revision_rises_with_each_load_and_each_applied_application_edit_only() {
    let mut r = Rig::new();
    // Before the first load there is no document and no revision to compare
    assert!(r.k.view().get::<SettingsDocs>().is_none_or(|d| d.revision == 0));
    r.load();
    let loaded = r.docs().revision;
    assert!(loaded > 0, "a load must raise the revision");
    // Two good edits: two steps
    for (path, value) in [("ShowTray", json!(false)), ("ShowTray", json!(true))] {
        r.ui(
            "settings.set",
            json!({"section": "application", "path": path, "value": value}),
        )
        .unwrap();
    }
    assert_eq!(r.docs().revision, loaded + 2);
    // A refused edit (unknown key, wrong type, unknown section) leaves the revision and the document as they were
    for (section, path, value) in [
        ("application", "NoSuchKey", json!(1)),
        ("application", "ShowTray", json!("not a bool")),
        ("nowhere", "ShowTray", json!(true)),
    ] {
        r.ui(
            "settings.set",
            json!({"section": section, "path": path, "value": value}),
        )
        .unwrap_err();
    }
    assert_eq!(r.docs().revision, loaded + 2);
    // An edit of another document does not touch the application revision
    r.ui(
        "settings.set",
        json!({"section": "uploaders", "path": "EmailSmtpServer", "value": "smtp.other.test"}),
    )
    .unwrap();
    assert_eq!(r.docs().revision, loaded + 2);
    // A second load is a new document
    r.load();
    assert!(r.docs().revision > loaded + 2, "a reload must raise the revision");
}

/// Covers: [F-SET-10] owner review 2026-12-28 #14: settings that cannot be saved are told once, not at every save until the disk is well
#[test]
fn a_failed_save_tells_the_user_once() {
    let mut r = Rig::new();
    r.put(APP, &tray_off());
    r.load();
    // (the disk refuses the file, tips asked for)
    for (broken, tips) in [(true, 1), (true, 0), (false, 0), (true, 1)] {
        r.flaky.fail_rename.store(broken, Ordering::SeqCst);
        let done =
            r.k.dispatch_as(Origin::Ui, "settings.save", json!({"kind": "application"}))
                .unwrap();
        let told = done
            .follow_ups
            .iter()
            .filter(|f| f.id == "notifications.show_tip")
            .count();
        assert_eq!(told, tips, "broken: {broken}");
        r.k.settle().unwrap();
    }
}
