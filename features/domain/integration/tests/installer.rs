//! Installer tasks and uninstall cleanup (card R9-11; flow 03 §5, 18 §6).
//!
//! Original: `ShareX-setup.iss` ([Tasks], `IsUpdating`, `IsNoRun`, `uninsdeletekey`). Ported from:
//! `$TS apps/desktop/build/installer.nsh`. The installers themselves are packaging (lane D); the decisions they make
//! are logic and are tested here.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use sx_feature_integration::installer::{
    InstallerFlags, InstallerTask, installer_plan, parse_installer_flags, uninstall_cleanup,
};
use sx_feature_integration::{root_keys, windows_keys};

/// The six tasks the original offered.
const ALL: [InstallerTask; 6] = [
    InstallerTask::DesktopShortcut,
    InstallerTask::ContextMenu,
    InstallerTask::SendTo,
    InstallerTask::Startup,
    InstallerTask::BrowserSupport,
    InstallerTask::DisablePrintScreenKey,
];

/// Covers: [F-INT-13]
#[test]
fn a_fresh_install_runs_the_selected_tasks_and_starts_the_app() {
    // Scenario: every task selected, no flags.
    let plan = installer_plan(&ALL, false, InstallerFlags::default());
    assert_eq!(plan.tasks, ALL);
    assert!(plan.launch_after);
    // Only the selected ones run, in the original order.
    let some = installer_plan(
        &[InstallerTask::Startup, InstallerTask::DesktopShortcut],
        false,
        InstallerFlags::default(),
    );
    assert_eq!(
        some.tasks,
        [InstallerTask::DesktopShortcut, InstallerTask::Startup]
    );
}

/// Covers: [F-INT-13]
#[test]
fn update_mode_skips_every_task_and_norun_skips_the_launch() {
    // Scenario: `/UPDATE` keeps what the user chose before; `/NORUN` is for silent installs.
    let update = installer_plan(
        &ALL,
        false,
        InstallerFlags {
            update: true,
            no_run: false,
        },
    );
    assert!(update.tasks.is_empty());
    assert!(update.launch_after);
    let no_run = installer_plan(
        &ALL,
        false,
        InstallerFlags {
            update: false,
            no_run: true,
        },
    );
    assert_eq!(no_run.tasks.len(), 6);
    assert!(!no_run.launch_after);
}

/// Covers: [F-INT-13]
#[test]
fn an_existing_desktop_shortcut_is_not_offered_again() {
    let plan = installer_plan(&ALL, true, InstallerFlags::default());
    assert!(!plan.tasks.contains(&InstallerTask::DesktopShortcut));
    assert_eq!(plan.tasks.len(), 5);
}

/// Covers: [F-INT-13]
#[test]
fn the_flags_are_read_from_the_command_line_case_insensitively() {
    // Scenario: Inno's `CmdLineParamExists` ignores the case.
    let flags = parse_installer_flags(&["/silent".to_owned(), "/update".to_owned(), "/NoRun".to_owned()]);
    assert_eq!(
        flags,
        InstallerFlags {
            update: true,
            no_run: true
        }
    );
    // Edge: no flags, and an unrelated argument.
    assert_eq!(parse_installer_flags(&[]), InstallerFlags::default());
    assert_eq!(
        parse_installer_flags(&["/UPDATES".to_owned()]),
        InstallerFlags::default()
    );
}

/// Covers: [F-INT-10]
#[test]
fn uninstall_removes_every_key_the_integrations_can_write() {
    // Invariant: nothing the app registers survives an uninstall.
    let cleanup = uninstall_cleanup();
    let deleted: BTreeSet<String> = cleanup.registry_keys.iter().cloned().collect();
    let keys = windows_keys("C:\\a.exe", "c", "f");
    // Each integration, each of its root keys.
    for (id, list) in &keys {
        // A root key that the cleanup misses would survive an uninstall.
        for root in root_keys(list) {
            assert!(
                deleted.contains(&root),
                "{id}: {root} is not removed on uninstall"
            );
        }
    }
}

/// Covers: [F-INT-10]
#[test]
fn uninstall_also_restores_the_print_screen_key_and_removes_run_at_login_and_send_to() {
    let cleanup = uninstall_cleanup();
    assert!(cleanup.registry_values.contains(&(
        "HKCU\\Control Panel\\Keyboard".to_owned(),
        "PrintScreenKeyForSnippingEnabled".to_owned()
    )));
    assert!(cleanup.registry_values.contains(&(
        "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_owned(),
        "ShareX".to_owned()
    )));
    assert_eq!(
        cleanup.files,
        ["%APPDATA%\\Microsoft\\Windows\\SendTo\\ShareX.lnk"]
    );
    // Only the per-user hive is touched: no elevation, no machine-wide key.
    assert!(cleanup.registry_keys.iter().all(|k| k.starts_with("HKCU\\")));
}
