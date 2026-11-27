//! The desktop runtime settings host (flow 01 §5): which subsystem re-reads which setting after an edit.
//!
//! Ported from: `$TS apps/desktop/test/runtime-settings-host.test.ts`; the screenshots folder cases come from
//! `packages/core/test/services/history-notification-clipboard.test.ts` ("custom path with secondary fallback").

#![allow(clippy::expect_used, clippy::unwrap_used)]

use serde_json::{Value, json};
use sharex_desktop::runtime_settings::{Cause, Deps, Edit, RuntimeSettingsHost, Subsystem, screenshots_root};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The settings of a fresh install, as far as the host reads them.
fn defaults() -> Value {
    json!({
        "AutoCheckUpdate": true, "DisableHotkeys": false, "RecentTasksMaxCount": 10, "ShowTray": true,
        "UseCustomScreenshotsPath": false, "CustomScreenshotsPath": "", "CustomScreenshotsPath2": "",
        "SaveImageSubFolderPattern": "%y-%mo",
    })
}

/// A host whose every subsystem records its call, and the shared record.
fn setup(no_hotkeys: bool) -> (RuntimeSettingsHost, Rc<RefCell<Vec<String>>>) {
    let calls = Rc::new(RefCell::new(Vec::<String>::new()));
    // One recorder per subsystem
    let note = |calls: &Rc<RefCell<Vec<String>>>, text: &'static str| {
        let calls = Rc::clone(calls);
        Box::new(move || calls.borrow_mut().push(text.to_owned())) as Box<dyn FnMut()>
    };
    let hotkeys_calls = Rc::clone(&calls);
    let warn_calls = Rc::clone(&calls);
    let deps = Deps {
        tray: note(&calls, "tray"),
        menus: note(&calls, "menus"),
        updates: note(&calls, "updates"),
        hotkeys: Box::new(move |show_failed| {
            hotkeys_calls.borrow_mut().push(format!("hotkeys:{show_failed}"))
        }),
        recent_tasks: note(&calls, "recent"),
        screenshots: Box::new(|_| Ok(())),
        no_hotkeys,
        log: Box::new(move |message| warn_calls.borrow_mut().push(format!("warn:{message}"))),
    };
    (RuntimeSettingsHost::new(deps, defaults()), calls)
}

/// `defaults()` with `patch` laid over it.
fn edited(patch: &Value) -> Value {
    let mut config = defaults();
    // Each patched key replaces the default
    for (key, value) in patch.as_object().unwrap() {
        config[key] = value.clone();
    }
    config
}

/// Covers: [FS-01-10] AutoCheckUpdate reconfigures the updater; any edit refreshes the tray and the macOS menus
#[test]
fn auto_check_update_reconfigures_the_updater_and_any_edit_refreshes_the_tray_and_menus() {
    let (mut host, calls) = setup(false);
    host.on_edit(Edit::Application, &edited(&json!({ "AutoCheckUpdate": false })));
    assert_eq!(*calls.borrow(), ["updates", "tray", "menus"]);
}

/// Covers: [F-APP-14] DisableHotkeys re-registers silently, a lowered recent count trims the list
#[test]
fn disable_hotkeys_re_registers_silently_and_a_lowered_recent_count_trims_the_list() {
    let (mut host, calls) = setup(false);
    host.on_edit(
        Edit::Application,
        &edited(&json!({ "DisableHotkeys": true, "RecentTasksMaxCount": 2 })),
    );
    assert_eq!(*calls.borrow(), ["recent", "hotkeys:false", "tray", "menus"]);
}

/// Covers: [FS-01-10][FS-03-04] a workflow edit re-registers silently; a reload warns about refused keys unless -NoHotkeys
#[test]
fn a_workflow_edit_re_registers_silently_and_a_reload_warns_unless_no_hotkeys() {
    // 1. An edit in the hotkey window: no message
    let (mut normal, calls) = setup(false);
    normal.on_edit(Edit::Hotkeys, &defaults());
    assert_eq!(*calls.borrow(), ["hotkeys:false", "tray", "menus"]);
    // 2. A reload (import, reset) re-registers with the warning
    normal.apply(&[Subsystem::Hotkeys], Cause::Boot, &defaults());
    assert!(calls.borrow().contains(&"hotkeys:true".to_owned()));
    // 3. -NoHotkeys: registered, but the warning stays suppressed
    let (mut quiet, calls) = setup(true);
    quiet.apply(&[Subsystem::Hotkeys], Cause::Boot, &defaults());
    assert_eq!(calls.borrow()[0], "hotkeys:false");
}

/// Covers: [FS-01-10] an uploaders edit refreshes nothing and an unchanged application document applies nothing new
#[test]
fn an_uploaders_edit_applies_nothing_and_an_unchanged_document_only_rebuilds_the_menus() {
    let (mut host, calls) = setup(false);
    host.on_edit(Edit::Uploaders, &defaults());
    assert!(calls.borrow().is_empty());
    // Nothing differs: only the menus (the original refreshes them after every apply)
    host.on_edit(Edit::Application, &defaults());
    assert_eq!(*calls.borrow(), ["tray", "menus"]);
}

/// Covers: [FS-01-10] a failing subsystem is logged and the others still get the new settings
#[test]
fn a_failing_subsystem_is_logged_and_the_others_still_run() {
    // Build a host whose tray applier fails
    // Apply every subsystem
    // The failure is logged and the other subsystems still ran
    let calls = Rc::new(RefCell::new(Vec::<String>::new()));
    let (menus_calls, log_calls) = (Rc::clone(&calls), Rc::clone(&calls));
    let deps = Deps {
        tray: Box::new(|| {}),
        menus: Box::new(move || menus_calls.borrow_mut().push("menus".to_owned())),
        updates: Box::new(|| {}),
        hotkeys: Box::new(|_| {}),
        recent_tasks: Box::new(|| {}),
        screenshots: Box::new(|_| Err("boom".to_owned())),
        no_hotkeys: false,
        log: Box::new(move |message| log_calls.borrow_mut().push(format!("warn:{message}"))),
    };
    let mut host = RuntimeSettingsHost::new(deps, defaults());
    host.on_edit(
        Edit::Application,
        &edited(&json!({ "SaveImageSubFolderPattern": "x" })),
    );
    assert_eq!(calls.borrow().len(), 2);
    assert!(calls.borrow()[0].starts_with("warn:Applying runtime settings failed (screenshots)"));
    assert_eq!(calls.borrow()[1], "menus");
}

/// The folders that exist in the screenshots-root cases.
fn exists(path: &Path) -> bool {
    ["/mnt/first", "/mnt/second"].iter().any(|p| Path::new(p) == path)
}

/// Covers: [F-PIPE-28] custom path with secondary fallback
#[test]
fn the_screenshots_root_is_the_custom_path_the_secondary_when_it_is_missing_else_the_default() {
    let personal = Path::new("/home/me/Documents/ShareX");
    let default = PathBuf::from("/home/me/Documents/ShareX/Screenshots");
    let custom = |first: &str, second: &str| {
        screenshots_root(
            &json!({ "UseCustomScreenshotsPath": true, "CustomScreenshotsPath": first, "CustomScreenshotsPath2": second }),
            personal,
            &exists,
        )
    };
    // 1. Custom path off: the default folder
    assert_eq!(screenshots_root(&defaults(), personal, &exists), default);
    // 2. The primary is missing, the secondary exists: the secondary
    assert_eq!(
        custom("/mnt/missing", "/mnt/second"),
        PathBuf::from("/mnt/second")
    );
    // 3. Both exist: the primary wins
    assert_eq!(custom("/mnt/first", "/mnt/second"), PathBuf::from("/mnt/first"));
    // 4. No secondary: the primary even though it is missing
    assert_eq!(custom("/mnt/missing", ""), PathBuf::from("/mnt/missing"));
    // 5. Neither exists: the default
    assert_eq!(custom("/mnt/missing", "/nowhere"), default);
    // 6. An empty primary: the default
    assert_eq!(custom("", ""), default);
}
