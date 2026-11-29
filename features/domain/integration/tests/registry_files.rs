//! Registry arguments, Linux files, the files adapter and the login item state (card R9-09).
//!
//! Original: `IntegrationHelpers`, `StartupManager`. Ported from: `$TS integration-service.test.ts` (registry and
//! Linux sections) and `$TS apps/desktop/test/login-item.test.ts`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::path::Path;
use std::sync::Arc;
use support::FakeReg;
use sx_feature_integration::login_item::{LoginSettings, MacStatus, launched_at_login, login_item_state};
use sx_feature_integration::{
    Adapter, FilesAdapter, IntegrationState as State, Os, RegKey, RegValue, RegistryAdapter,
    autostart_desktop, import_handler_desktop, mime_xml, reg_add_args, reg_delete_args, reg_query_args,
    root_keys, windows_keys,
};
use sx_platform::fake::MemoryFileSystem;
use sx_platform::fs::FileSystem;

/// A `Vec<String>` from literals.
fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// Covers: [F-INT-06][F-INT-07][F-INT-09]
#[test]
fn reg_arguments_set_the_default_value_or_a_named_one_and_always_overwrite() {
    // Scenario: default, named, delete, query.
    let default = RegValue {
        name: None,
        value: "v".into(),
    };
    let named = RegValue {
        name: Some("Icon".into()),
        value: "x".into(),
    };
    assert_eq!(
        reg_add_args("HKCU\\K", &default),
        v(&["add", "HKCU\\K", "/ve", "/t", "REG_SZ", "/d", "v", "/f"])
    );
    assert_eq!(
        reg_add_args("HKCU\\K", &named),
        v(&["add", "HKCU\\K", "/v", "Icon", "/t", "REG_SZ", "/d", "x", "/f"])
    );
    assert_eq!(reg_delete_args("HKCU\\K"), v(&["delete", "HKCU\\K", "/f"]));
    assert_eq!(reg_query_args("HKCU\\K"), v(&["query", "HKCU\\K"]));
}

/// Covers: [F-INT-06][F-INT-07][F-INT-09][FS-18-12]
#[test]
fn windows_integrations_use_the_original_keys_and_open_commands_and_root_keys_drop_children() {
    // Scenario: keys for an exe path with spaces.
    let keys = windows_keys(
        "C:\\Program Files\\ShareX\\ShareX.exe",
        "C:\\h\\chrome.json",
        "C:\\h\\firefox.json",
    );
    let paths = |id: &str| -> Vec<String> { keys[id].iter().map(|k| k.path.clone()).collect() };
    assert!(
        paths("shellUpload")
            .contains(&"HKCU\\Software\\Classes\\Directory\\shell\\ShareX\\command".to_owned())
    );
    assert_eq!(
        keys["shellUpload"][1].values[0].value,
        "\"C:\\Program Files\\ShareX\\ShareX.exe\" \"%1\""
    );
    assert_eq!(
        keys["shellEdit"][1].values[0].value,
        "\"C:\\Program Files\\ShareX\\ShareX.exe\" -ImageEditor \"%1\""
    );
    assert!(
        keys["fileTypeSxcu"][3].values[0]
            .value
            .contains("-CustomUploader \"%1\"")
    );
    assert!(
        keys["fileTypeSxie"][3].values[0]
            .value
            .contains("-ImageEffect \"%1\"")
    );
    assert_eq!(
        keys["chrome"][0].path,
        "HKCU\\SOFTWARE\\Google\\Chrome\\NativeMessagingHosts\\com.getsharex.sharex"
    );
    assert_eq!(keys["firefox"][0].values[0].value, "C:\\h\\firefox.json");
    assert_eq!(
        root_keys(&keys["shellUpload"]),
        v(&[
            "HKCU\\Software\\Classes\\*\\shell\\ShareX",
            "HKCU\\Software\\Classes\\Directory\\shell\\ShareX"
        ])
    );
}

/// Covers: [F-INT-09]
#[test]
fn the_registry_adapter_is_on_when_every_root_key_exists_writes_every_value_and_deletes_roots() {
    // Scenario: a fake reg.exe with a key set.
    let reg = Arc::new(FakeReg::default());
    let keys: Vec<RegKey> = windows_keys("C:\\a.exe", "c", "f")
        .remove("fileTypeSxcu")
        .unwrap();
    let adapter = RegistryAdapter::new(keys, reg.clone());
    assert_eq!(adapter.check().unwrap(), State::Disabled);
    adapter.create().unwrap();
    assert_eq!(adapter.check().unwrap(), State::Enabled);
    adapter.remove().unwrap();
    assert_eq!(adapter.check().unwrap(), State::Disabled);
    let adds = reg
        .calls
        .lock()
        .unwrap()
        .iter()
        .filter(|c| c.starts_with("add"))
        .count();
    assert!(adds >= 4, "{adds}");
}

/// Covers: [F-INT-08][F-INT-09]
#[test]
fn autostart_starts_hidden_handlers_pass_the_file_and_mime_globs_match_the_extension() {
    // Scenario: the generated texts.
    assert!(autostart_desktop("/opt/ShareX/sharex").contains("Exec=/opt/ShareX/sharex -silent"));
    // A path with a space is quoted.
    assert!(autostart_desktop("/opt/Share X/sharex").contains("Exec=\"/opt/Share X/sharex\" -silent"));
    assert!(import_handler_desktop("/x/sharex", "sxcu").contains("Exec=/x/sharex -CustomUploader %f"));
    assert!(import_handler_desktop("/x/sharex", "sxie").contains("MimeType=application/x-sxie;"));
    assert!(mime_xml("sxcu").contains("<glob pattern=\"*.sxcu\"/>"));
}

/// Covers: [F-INT-03][F-INT-09][FS-18-12]
#[test]
fn the_files_adapter_is_on_only_with_every_file_current_create_writes_remove_deletes() {
    // Scenario: a manifest file, then stale content.
    let fs = MemoryFileSystem::new();
    let path = "/n/chrome.json";
    let adapter = FilesAdapter::new(Arc::new(fs.clone()), vec![(path.into(), "{}".into())]);
    assert_eq!(adapter.check().unwrap(), State::Disabled);
    adapter.create().unwrap();
    assert_eq!(adapter.check().unwrap(), State::Enabled);
    // A stale manifest counts as off so that it is rewritten.
    fs.seed(Path::new(path), b"stale");
    assert_eq!(adapter.check().unwrap(), State::Disabled);
    adapter.create().unwrap();
    adapter.remove().unwrap();
    assert!(fs.read(Path::new(path)).is_err());
    // Removing again is not an error.
    adapter.remove().unwrap();
}

/// Covers: [F-INT-08]
#[test]
fn macos_13_the_service_status_decides_on_off_and_switched_off_by_the_user() {
    // The approval wait keeps open_at_login false, so the status is read first.
    let with = |status| LoginSettings {
        open_at_login: false,
        status: Some(status),
        ..LoginSettings::default()
    };
    assert_eq!(
        login_item_state(&with(MacStatus::Enabled), Os::Macos),
        State::Enabled
    );
    assert_eq!(
        login_item_state(&with(MacStatus::RequiresApproval), Os::Macos),
        State::DisabledByUser
    );
    assert_eq!(
        login_item_state(&with(MacStatus::NotRegistered), Os::Macos),
        State::Disabled
    );
    assert_eq!(
        login_item_state(&with(MacStatus::NotFound), Os::Macos),
        State::Disabled
    );
}

/// Covers: [F-INT-08]
#[test]
fn windows_and_older_macos_use_the_entry_and_its_approval_flag() {
    // No status field before macOS 13 and on Windows.
    let on = LoginSettings {
        open_at_login: true,
        ..LoginSettings::default()
    };
    assert_eq!(login_item_state(&on, Os::Macos), State::Enabled);
    let approved = LoginSettings {
        executable_will_launch: Some(true),
        launch_items: vec![true],
        ..LoginSettings::default()
    };
    assert_eq!(login_item_state(&approved, Os::Windows), State::Enabled);
    let denied = LoginSettings {
        launch_items: vec![false],
        ..LoginSettings::default()
    };
    assert_eq!(login_item_state(&denied, Os::Windows), State::DisabledByUser);
    assert_eq!(
        login_item_state(&LoginSettings::default(), Os::Windows),
        State::Disabled
    );
}

/// Covers: [F-INT-08]
#[test]
fn a_login_launch_is_known_on_macos_only() {
    // 1. macOS: the answer of the OS decides. 2. A missing field is not a login launch. 3. Other systems never say so.
    assert!(launched_at_login(Some(true), Os::Macos));
    assert!(!launched_at_login(Some(false), Os::Macos));
    assert!(!launched_at_login(None, Os::Macos));
    assert!(!launched_at_login(Some(true), Os::Windows));
    assert!(!launched_at_login(Some(true), Os::Linux));
}

/// Covers: [F-INT-09]
#[test]
fn reg_exe_runs_through_the_process_runner_without_a_shell() {
    use sx_feature_integration::{ProcessRegistry, RegistryRunner};
    use sx_platform::fake::{FakeProcessRunner, ProcessRule};
    use sx_platform::process::ProcessOutput;
    let runner = FakeProcessRunner::new();
    // `reg query` of a missing key exits 1; every other call exits 0.
    runner.rule(ProcessRule {
        program: Some("reg".into()),
        arg: Some("query".into()),
        output: ProcessOutput {
            code: Some(1),
            ..ProcessOutput::default()
        },
        ..ProcessRule::default()
    });
    runner.rule(ProcessRule {
        program: Some("reg".into()),
        output: ProcessOutput {
            code: Some(0),
            ..ProcessOutput::default()
        },
        ..ProcessRule::default()
    });
    let reg = ProcessRegistry(Arc::new(runner.clone()));
    assert_eq!(reg.run(&v(&["query", "HKCU\\K"])), 1);
    assert_eq!(reg.run(&v(&["delete", "HKCU\\K", "/f"])), 0);
    // The arguments reach the program one by one.
    assert_eq!(runner.spawned()[1].args, v(&["delete", "HKCU\\K", "/f"]));
    // Edge: a program that cannot start is a failure.
    assert_eq!(
        ProcessRegistry(Arc::new(FakeProcessRunner::new())).run(&v(&["query", "k"])),
        1
    );
}
