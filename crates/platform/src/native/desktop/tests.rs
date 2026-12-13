//! Native R5-04 tests: the secure-store contract against the real Keychain, hotkey registration and conflict
//! reporting against the real OS, and the tray model. The real tray icon needs the main thread (see the handoff).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::HOTKEY_TESTS;
use super::hotkeys::NativeHotkeys;
use super::secure_store::NativeSecureStore;
use super::tray::{NativeTray, clickable_ids};
use crate::contract;
use crate::error::PlatformError;
use crate::input::{GlobalHotkeys, HotkeyStatus};
use crate::secure_store::SecureStore;
use crate::tray::{Tray, TrayEvent, TrayMenuItem};
use global_hotkey::GlobalHotKeyManager;
use global_hotkey::hotkey::HotKey;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

/// Covers: [F-SECURE-STORE-CONTRACT] against the OS credential store, under a service name of this run only.
#[test]
fn secure_store_contract_on_the_os_keychain() {
    let service = format!("org.sharex.test.{}", std::process::id());
    let store = NativeSecureStore::new(&service);
    contract::secure_store(&store);
    // clean up whatever the suite left
    for key in ["k", "empty", "absent"] {
        store.delete(key).unwrap();
    }
}

/// A value is private to its service name; an empty key is refused; deleting twice is fine.
#[test]
fn secure_store_isolates_services_and_validates_keys() {
    // two service names share nothing; keys are checked before the keychain is asked
    let pid = std::process::id();
    let a = NativeSecureStore::new(&format!("org.sharex.test.a{pid}"));
    let b = NativeSecureStore::new(&format!("org.sharex.test.b{pid}"));
    a.set("token", "one").unwrap();
    assert_eq!(b.get("token").unwrap(), None);
    a.set("token", "two").unwrap();
    assert_eq!(a.get("token").unwrap().as_deref(), Some("two"));
    assert!(matches!(a.set("", "x"), Err(PlatformError::Invalid(_))));
    a.delete("token").unwrap();
    a.delete("token").unwrap();
    assert_eq!(a.get("token").unwrap(), None);
}

/// The combination tests use rare combinations so a developer's own hotkeys are not touched.
#[test]
fn hotkeys_register_conflict_and_release() {
    let _serial = HOTKEY_TESTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let hotkeys = NativeHotkeys::new().unwrap();
    hotkeys.register("capture", "Ctrl+Alt+Shift+F13").unwrap();
    assert_eq!(hotkeys.status("capture"), HotkeyStatus::Registered);
    // the same combination under a second own id is refused without asking the OS
    assert!(matches!(
        hotkeys.register("other", "Ctrl+Alt+Shift+F13"),
        Err(PlatformError::AlreadyExists(_))
    ));
    assert_eq!(hotkeys.status("other"), HotkeyStatus::Unregistered);
    // re-registering an id replaces its combination, freeing the old one
    hotkeys.register("capture", "Ctrl+Alt+Shift+F14").unwrap();
    hotkeys.register("other", "Ctrl+Alt+Shift+F13").unwrap();
    // empty and unparsable combinations are invalid
    assert!(matches!(
        hotkeys.register("bad", "  "),
        Err(PlatformError::Invalid(_))
    ));
    assert!(matches!(
        hotkeys.register("bad", "Ctrl+Nope"),
        Err(PlatformError::Invalid(_))
    ));
    assert_eq!(hotkeys.status("bad"), HotkeyStatus::Unregistered);
    // unregister frees; unknown ids are fine
    hotkeys.unregister("other").unwrap();
    hotkeys.unregister("never-registered").unwrap();
    assert_eq!(hotkeys.status("other"), HotkeyStatus::Unregistered);
    hotkeys.unregister("capture").unwrap();
}

/// Covers: [F-HOTKEYS-CONTRACT] on the real hotkey manager (rare combinations; nothing is pressed).
#[test]
fn hotkeys_pass_the_generic_contract() {
    let _serial = HOTKEY_TESTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let hotkeys = NativeHotkeys::new().unwrap();
    crate::contract::global_hotkeys(&hotkeys, "Ctrl+Alt+Shift+F16", "Ctrl+Alt+Shift+F17");
}

/// The "other application": a child process (this test binary, started on `hotkey_holder_child`) that owns the
/// combination until its stdin closes. macOS allows one hotkey manager per process, so a rival cannot live in-process.
#[test]
fn hotkey_holder_child() {
    // Only the parent test starts this one with the variable set; a normal run does nothing
    if std::env::var_os("SX_HOTKEY_HOLDER").is_none() {
        return;
    }
    let manager = GlobalHotKeyManager::new().unwrap();
    manager
        .register(HotKey::from_str("Ctrl+Alt+Shift+F15").unwrap())
        .unwrap();
    println!("HOLDING");
    // Held until the parent closes our stdin
    let mut rest = String::new();
    let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut rest);
}

/// "Another application" owns the combination: the registration is refused and reported as Conflict, and the
/// combination is usable once the other owner lets go.
#[test]
fn hotkey_owned_by_another_process_is_a_conflict() {
    use std::io::BufRead;
    let _serial = HOTKEY_TESTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "native::desktop::tests::hotkey_holder_child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("SX_HOTKEY_HOLDER", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    // wait until the child really holds the combination
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    // libtest prints "test <name> ... " before the child's own line
    while !lines.next().unwrap().unwrap().ends_with("HOLDING") {}
    let hotkeys = NativeHotkeys::new().unwrap();
    let result = hotkeys.register("capture", "Ctrl+Alt+Shift+F15");
    assert!(
        matches!(result, Err(PlatformError::AlreadyExists(_))),
        "{result:?}"
    );
    assert_eq!(hotkeys.status("capture"), HotkeyStatus::Conflict);
    // unregistering a conflicting id is fine and leaves it unregistered
    hotkeys.unregister("capture").unwrap();
    assert_eq!(hotkeys.status("capture"), HotkeyStatus::Unregistered);
    // the other owner exits: the combination is free again
    drop(child.stdin.take());
    child.wait().unwrap();
    hotkeys.register("capture", "Ctrl+Alt+Shift+F15").unwrap();
    assert_eq!(hotkeys.status("capture"), HotkeyStatus::Registered);
    hotkeys.unregister("capture").unwrap();
}

/// Covers: [F-TRAY-CONTRACT] on the model (no display needed).
#[test]
fn tray_contract_on_the_model() {
    contract::tray(&NativeTray::new());
}

fn row(id: &str, children: Vec<TrayMenuItem>) -> TrayMenuItem {
    TrayMenuItem {
        id: id.into(),
        label: id.into(),
        enabled: true,
        children,
    }
}

#[test]
fn tray_model_keeps_state_validates_ids_and_emits() {
    let tray = NativeTray::new();
    tray.set_tooltip("ShareX 1").unwrap();
    tray.set_menu(vec![
        row("a", vec![row("a1", vec![]), row("a2", vec![])]),
        row("b", vec![]),
    ])
    .unwrap();
    assert_eq!(tray.tooltip(), "ShareX 1");
    assert_eq!(clickable_ids(&tray.menu()), ["a1", "a2", "b"]);
    assert!(!tray.visible());
    // a duplicate or empty id could not be told apart in events: the old menu stays
    assert!(matches!(
        tray.set_menu(vec![row("x", vec![]), row("x", vec![])]),
        Err(PlatformError::Invalid(_))
    ));
    assert!(matches!(
        tray.set_menu(vec![row("", vec![])]),
        Err(PlatformError::Invalid(_))
    ));
    assert_eq!(tray.menu().len(), 2);
    // events go to the latest sink; with none they are dropped
    tray.emit(TrayEvent::Click);
    let got: Arc<Mutex<Vec<TrayEvent>>> = Arc::default();
    let sink = got.clone();
    tray.set_sink(Box::new(move |e| sink.lock().unwrap().push(e)))
        .unwrap();
    tray.emit(TrayEvent::MenuItem("b".into()));
    tray.emit(TrayEvent::DoubleClick);
    assert_eq!(
        *got.lock().unwrap(),
        [TrayEvent::MenuItem("b".into()), TrayEvent::DoubleClick]
    );
}

/// Covers: [FS-04-01] `ToggleTrayMenu`: `show_menu` is one request the icon's host takes (the host owns the OS object and
/// pops the menu up on the UI thread), and a request is not remembered after it was taken.
#[test]
fn show_menu_is_one_request_for_the_host() {
    let tray = NativeTray::new();
    // 1. Nobody asked yet
    assert!(!tray.take_menu_request());
    // 2. Two asks before the host looks are one menu, not two stacked menus
    tray.show_menu().unwrap();
    tray.show_menu().unwrap();
    assert!(tray.take_menu_request());
    // 3. The host took it: the next look finds nothing
    assert!(!tray.take_menu_request());
}
