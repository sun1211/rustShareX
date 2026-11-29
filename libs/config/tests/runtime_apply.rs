//! Runtime settings: which subsystem a settings change touches and in which order the appliers run.
//! Ported from: `$TS packages/core/test/settings/runtime-apply.test.ts`.

use std::cell::RefCell;
use std::rc::Rc;
use sx_config::application;
use sx_config::platform::Platform;
use sx_config::runtime_apply::{
    ApplyCause, ChangeKind, RuntimeApplier, Subsystem, browser_for_launch, browser_launch_argv,
    changed_runtime_subsystems,
};
use sx_sharex_json::Value;

/// A default `ApplicationConfig` tree with some keys replaced.
fn config(patch: &[(&str, Value)]) -> Value {
    let mut value = application::create().unwrap_or(Value::Null);
    // Each patch entry replaces one top-level key
    for (key, new) in patch {
        // Only an object has keys
        if let Some(object) = value.as_object_mut() {
            object.insert(*key, new.clone());
        }
    }
    value
}

/// Covers: [F-APP-14]
#[test]
fn maps_each_changed_key_to_its_subsystem_and_always_refreshes_the_menus() {
    // Scenario: proxy, tray and update keys change together; unrelated keys only refresh the menus
    let before = config(&[]);
    let after = config(&[
        ("ProxySettings", Value::from("changed")),
        ("ShowTray", Value::Bool(false)),
        ("AutoCheckUpdate", Value::Bool(false)),
    ]);
    assert_eq!(
        changed_runtime_subsystems(&before, &after),
        [
            Subsystem::Proxy,
            Subsystem::Tray,
            Subsystem::Updates,
            Subsystem::Menus
        ]
    );
    // A key no subsystem caches (upload limit) still rebuilds the menus, as the original's Apply does
    assert_eq!(
        changed_runtime_subsystems(&before, &config(&[("UploadLimit", Value::from(9_i64))])),
        [Subsystem::Menus]
    );
    // The very same snapshot is no change at all
    assert_eq!(changed_runtime_subsystems(&before, &before.clone()), []);
}

/// Covers: [F-APP-14]
#[test]
fn covers_the_helper_globals_of_apply_core() {
    // Scenario: clipboard, EXIF, browser, dev mode, recent tasks, hotkeys, url encoding, taskbar and recent colours
    let before = config(&[]);
    let after = config(&[
        ("UseAlternativeClipboardCopyImage", Value::Bool(true)),
        ("RotateImageByExifOrientationData", Value::Bool(false)),
        ("BrowserPath", Value::from("/usr/bin/firefox")),
        ("DevMode", Value::Bool(true)),
        ("RecentTasksMaxCount", Value::from(3_i64)),
        ("HotkeyRepeatLimit", Value::from(250_i64)),
        ("URLEncodeIgnoreEmoji", Value::Bool(false)),
        ("TaskbarProgressEnabled", Value::Bool(false)),
        ("RecentColors", Value::Array(vec![Value::from("#FF0000")])),
    ]);
    assert_eq!(
        changed_runtime_subsystems(&before, &after),
        [
            Subsystem::UrlEncoding,
            Subsystem::Clipboard,
            Subsystem::ExifRotation,
            Subsystem::Browser,
            Subsystem::RecentColors,
            Subsystem::DevMode,
            Subsystem::RecentTasks,
            Subsystem::Hotkeys,
            Subsystem::Taskbar,
            Subsystem::Menus,
        ]
    );
}

/// A settings source and appliers that record which subsystem ran, in order.
struct Rig {
    applier: RuntimeApplier,
    ran: Rc<RefCell<Vec<Subsystem>>>,
    causes: Rc<RefCell<Vec<ApplyCause>>>,
    current: Value,
}

impl Rig {
    fn new(subsystems: &[Subsystem]) -> Self {
        let ran = Rc::new(RefCell::new(Vec::new()));
        let causes = Rc::new(RefCell::new(Vec::new()));
        let mut applier = RuntimeApplier::new(config(&[]));
        // One recording applier per subsystem
        for &subsystem in subsystems {
            let (ran, causes) = (Rc::clone(&ran), Rc::clone(&causes));
            applier.on(subsystem, move |cause| {
                ran.borrow_mut().push(subsystem);
                causes.borrow_mut().push(cause);
                Ok(())
            });
        }
        Self {
            applier,
            ran,
            causes,
            current: config(&[]),
        }
    }

    /// Replaces the application config and announces it like the settings service does.
    fn update(&mut self, patch: &[(&str, Value)], kind: ChangeKind) {
        // Each patch entry replaces one top-level key
        for (key, new) in patch {
            // Only an object has keys
            if let Some(object) = self.current.as_object_mut() {
                object.insert(*key, new.clone());
            }
        }
        self.applier.on_changed(kind, &self.current);
    }

    fn take_ran(&self) -> Vec<Subsystem> {
        std::mem::take(&mut *self.ran.borrow_mut())
    }
}

/// Covers: [FS-01-10]
#[test]
fn re_applies_only_the_changed_subsystems_after_a_settings_save() {
    // Scenario: the settings window turns the tray off; only the tray and the menus are refreshed
    let mut rig = Rig::new(&[
        Subsystem::Proxy,
        Subsystem::Tray,
        Subsystem::Updates,
        Subsystem::Hotkeys,
        Subsystem::Menus,
    ]);
    rig.update(&[("ShowTray", Value::Bool(false))], ChangeKind::Application);
    assert_eq!(rig.take_ran(), [Subsystem::Tray, Subsystem::Menus]);
    // A second edit is diffed against the last applied snapshot, not the boot one
    rig.update(
        &[("UpdateChannel", Value::from("PreRelease"))],
        ChangeKind::Application,
    );
    assert_eq!(rig.take_ran(), [Subsystem::Updates, Subsystem::Menus]);
}

/// Covers: [FS-01-10]
#[test]
fn applies_everything_at_boot_hotkeys_edits_re_register_uploader_edits_do_nothing() {
    // Scenario: appliers registered out of order run in the original's order
    let mut rig = Rig::new(&[
        Subsystem::Menus,
        Subsystem::Hotkeys,
        Subsystem::Tray,
        Subsystem::Proxy,
    ]);
    // 1. Boot: every applier, helpers first, menus last
    let current = rig.current.clone();
    rig.applier.apply_all(&current);
    assert_eq!(
        rig.take_ran(),
        [
            Subsystem::Proxy,
            Subsystem::Hotkeys,
            Subsystem::Tray,
            Subsystem::Menus
        ]
    );
    // 2. HotkeysConfig changed: hotkeys and menus (Original: ReloadAsync); 3. UploadersConfig: nothing
    rig.update(&[], ChangeKind::Hotkeys);
    rig.update(&[], ChangeKind::Uploaders);
    assert_eq!(rig.take_ran(), [Subsystem::Hotkeys, Subsystem::Menus]);
    // 4. The applier is told why it runs (a workflow edit shows refused hotkeys, a DisableHotkeys edit does not)
    rig.causes.borrow_mut().clear();
    rig.update(&[], ChangeKind::Hotkeys);
    rig.update(&[("DisableHotkeys", Value::Bool(true))], ChangeKind::Application);
    let hotkey_causes: Vec<ApplyCause> = rig.causes.borrow().iter().copied().collect();
    assert!(hotkey_causes.contains(&ApplyCause::Hotkeys) && hotkey_causes.contains(&ApplyCause::Application));
    // 5. After dispose no change reaches the appliers
    rig.take_ran();
    rig.applier.dispose();
    rig.update(&[("ShowTray", Value::Bool(false))], ChangeKind::Application);
    assert_eq!(rig.take_ran(), []);
}

/// Covers: [FS-01-10]
#[test]
fn a_failing_applier_is_reported_and_the_others_still_run() {
    // Scenario: the tray applier fails; the updater and the menus must still be refreshed
    let ran = Rc::new(RefCell::new(Vec::new()));
    let errors = Rc::new(RefCell::new(Vec::new()));
    let mut applier = RuntimeApplier::new(config(&[]));
    applier.on(Subsystem::Tray, |_| Err("no tray host".to_owned()));
    // The two healthy appliers record themselves
    for subsystem in [Subsystem::Updates, Subsystem::Menus] {
        let ran = Rc::clone(&ran);
        applier.on(subsystem, move |_| {
            ran.borrow_mut().push(subsystem);
            Ok(())
        });
    }
    let sink = Rc::clone(&errors);
    applier.on_error(move |subsystem, message| sink.borrow_mut().push((subsystem, message)));
    applier.on_changed(
        ChangeKind::Application,
        &config(&[
            ("ShowTray", Value::Bool(false)),
            ("AutoCheckUpdate", Value::Bool(false)),
        ]),
    );
    assert_eq!(*ran.borrow(), [Subsystem::Updates, Subsystem::Menus]);
    assert_eq!(*errors.borrow(), [(Subsystem::Tray, "no tray host".to_owned())]);
}

/// Covers: [F-APP-14]
#[test]
fn browser_path_opens_links_in_the_chosen_browser_read_on_every_request() {
    // Scenario: the setting is empty, then set (with blanks), an explicit browser keeps winning, paths are untouched
    assert_eq!(browser_for_launch(true, None, ""), None);
    assert_eq!(
        browser_for_launch(true, None, " /Applications/Firefox.app ").as_deref(),
        Some("/Applications/Firefox.app")
    );
    assert_eq!(
        browser_for_launch(true, Some("/other"), "/Applications/Firefox.app"),
        None
    );
    assert_eq!(browser_for_launch(false, None, "/Applications/Firefox.app"), None);
}

/// Covers: [F-APP-14]
#[test]
fn browser_path_argv_passes_the_url_alone_and_opens_macos_bundles_through_open_a() {
    let argv = |path: &str, url: &str, platform| browser_launch_argv(path, url, platform);
    assert_eq!(
        argv("C:\\Firefox\\firefox.exe", "https://a b", Platform::Windows),
        (
            "C:\\Firefox\\firefox.exe".to_owned(),
            vec!["https://a b".to_owned()]
        )
    );
    assert_eq!(
        argv("/Applications/Firefox.app", "https://a", Platform::Macos),
        (
            "open".to_owned(),
            vec![
                "-a".to_owned(),
                "/Applications/Firefox.app".to_owned(),
                "https://a".to_owned()
            ]
        )
    );
    // An executable inside the bundle runs directly
    assert_eq!(
        argv(
            "/Applications/Firefox.app/Contents/MacOS/firefox",
            "https://a",
            Platform::Macos
        ),
        (
            "/Applications/Firefox.app/Contents/MacOS/firefox".to_owned(),
            vec!["https://a".to_owned()]
        )
    );
    // A bundle path with a trailing slash, and the same path on Linux (no bundles there)
    assert_eq!(argv("/Applications/Firefox.app/", "u", Platform::Macos).0, "open");
    assert_eq!(argv("/opt/x.app", "u", Platform::Linux).0, "/opt/x.app");
}
