//! Contract suites for global hotkeys and the global mouse hook.

use crate::error::PlatformError;
use crate::input::{GlobalHotkeys, HotkeyStatus, InputHooks};

/// `first` and `second` are two different combinations nobody else owns on this machine.
///
/// Covers: [F-HOTKEYS-CONTRACT] register, status, replace, duplicate, invalid, unregister.
pub fn global_hotkeys(h: &dyn GlobalHotkeys, first: &str, second: &str) {
    // an id nobody registered is unregistered
    assert_eq!(h.status("contract-unknown"), HotkeyStatus::Unregistered);
    // an empty combination, or one with an empty part, is invalid and registers nothing
    for bad in ["", "Ctrl+"] {
        assert!(
            matches!(h.register("contract-a", bad), Err(PlatformError::Invalid(_))),
            "{bad:?}"
        );
    }
    assert_eq!(h.status("contract-a"), HotkeyStatus::Unregistered);
    // a free combination registers, and registering the same id again with it is fine
    h.register("contract-a", first).unwrap();
    assert_eq!(h.status("contract-a"), HotkeyStatus::Registered);
    h.register("contract-a", first).unwrap();
    // another id on the same combination is AlreadyExists and the owner keeps it
    assert!(matches!(
        h.register("contract-b", first),
        Err(PlatformError::AlreadyExists(_))
    ));
    assert_eq!(h.status("contract-a"), HotkeyStatus::Registered);
    // re-registering an id replaces its combination, which frees the old one
    h.register("contract-a", second).unwrap();
    h.register("contract-b", first).unwrap();
    assert_eq!(h.status("contract-b"), HotkeyStatus::Registered);
    // the sink can be set and replaced
    h.set_sink(Box::new(|_| {})).unwrap();
    h.set_sink(Box::new(|_| {})).unwrap();
    // unregistering twice, or an unknown id, is fine
    for id in ["contract-a", "contract-b", "contract-b", "contract-unknown"] {
        h.unregister(id).unwrap();
    }
    assert_eq!(h.status("contract-a"), HotkeyStatus::Unregistered);
    assert_eq!(h.status("contract-b"), HotkeyStatus::Unregistered);
}

/// Covers: [F-INPUT-HOOKS-CONTRACT] start replaces the sink, stop twice is fine, restart works.
pub fn input_hooks(h: &dyn InputHooks) {
    // stopping a hook that never started is fine
    h.stop().unwrap();
    // starting again replaces the earlier sink
    h.start(Box::new(|_| {})).unwrap();
    h.start(Box::new(|_| {})).unwrap();
    h.stop().unwrap();
    h.stop().unwrap();
    // a stopped hook can start again
    h.start(Box::new(|_| {})).unwrap();
    h.stop().unwrap();
}
