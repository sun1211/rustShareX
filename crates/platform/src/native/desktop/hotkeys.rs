//! `GlobalHotkeys` on the `global-hotkey` crate (Carbon `RegisterEventHotKey` on macOS, `RegisterHotKey` on Windows,
//! own X11 grabs on Linux). Original: `HotkeyManager` (RegisterHotKey) with its "already in use" report.
//!
//! The OS refusing a combination because another application owns it is `Conflict` (and `AlreadyExists`); the same
//! combination under a second own id is refused here before the OS is asked. Presses arrive on the crate's global
//! event handler (one per process), which maps the OS id back to our id and posts to the sink.

use crate::error::{PlatformError, PlatformResult};
use crate::input::{GlobalHotkeys, HotkeySink, HotkeyStatus};
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
use global_hotkey::GlobalHotKeyManager;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
// On Windows the manager works only on the thread that created it
#[cfg(target_os = "windows")]
use crate::native::windows::HotKeyThread as GlobalHotKeyManager;
// On Linux the manager of the crate wakes the processor 20 times a second
#[cfg(target_os = "linux")]
use crate::native::linux::HotKeyThread as GlobalHotKeyManager;
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::{Arc, Mutex, MutexGuard};

/// One own registration.
struct Entry {
    hotkey: HotKey,
    status: HotkeyStatus,
}

/// The callback of presses, shared with the process-wide handler.
type PressSink = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Default)]
struct Shared {
    entries: HashMap<String, Entry>,
    sink: Option<PressSink>,
}

/// System-wide hotkeys of this process.
pub struct NativeHotkeys {
    manager: GlobalHotKeyManager,
    shared: Arc<Mutex<Shared>>,
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    // The state is plain data; a poisoned lock is still usable
    shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl NativeHotkeys {
    /// Creates the manager and installs the process-wide press handler.
    pub fn new() -> PlatformResult<Self> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let handler_state = shared.clone();
        let handler = move |event: GlobalHotKeyEvent| {
            // Releases are not presses
            if event.state() != HotKeyState::Pressed {
                return;
            }
            // The sink is called outside the lock so it may call back into the hotkeys
            let (target, sink) = {
                let state = lock(&handler_state);
                let id = state
                    .entries
                    .iter()
                    .find(|(_, e)| e.hotkey.id() == event.id())
                    .map(|(id, _)| id.clone());
                (id, state.sink.clone())
            };
            // Presses of unknown ids or with no sink are ignored
            if let (Some(id), Some(sink)) = (target, sink) {
                sink(&id);
            }
        };
        // The own manager of Linux calls the handler itself
        #[cfg(target_os = "linux")]
        let manager = GlobalHotKeyManager::new(handler)?;
        #[cfg(not(target_os = "linux"))]
        let manager = {
            let manager =
                GlobalHotKeyManager::new().map_err(|e| PlatformError::Io(format!("hotkey manager: {e}")))?;
            GlobalHotKeyEvent::set_event_handler(Some(handler));
            manager
        };
        Ok(Self { manager, shared })
    }
}

impl GlobalHotkeys for NativeHotkeys {
    fn register(&self, id: &str, accelerator: &str) -> PlatformResult<()> {
        // The X11 grab would "succeed" and never see a key of a Wayland window
        #[cfg(target_os = "linux")]
        // No key would ever arrive, so the row must say so
        if crate::native::linux::is_wayland() {
            // The UI shows the row as failed
            return Err(PlatformError::Unsupported("hotkeys on Wayland"));
        }
        // An empty combination is a mistake of the caller
        if accelerator.trim().is_empty() {
            return Err(PlatformError::Invalid("empty hotkey".to_owned()));
        }
        let hotkey = HotKey::from_str(accelerator.trim())
            .map_err(|e| PlatformError::Invalid(format!("hotkey {accelerator}: {e}")))?;
        let mut state = lock(&self.shared);
        // The same combination under another own id is refused before the OS is asked
        if state
            .entries
            .iter()
            .any(|(other, e)| other != id && e.hotkey.id() == hotkey.id())
        {
            // Refused here: the OS would not tell this apart from our own registration
            return Err(PlatformError::AlreadyExists(format!("hotkey {accelerator}")));
        }
        // Re-registering an id replaces its combination
        if let Some(old) = state.entries.remove(id) {
            let _ = self.manager.unregister(old.hotkey);
        }
        // The plain grab does not notice a key the Linux desktop holds
        #[cfg(target_os = "linux")]
        let is_desktop_key = crate::native::linux::is_desktop_key(&hotkey);
        #[cfg(not(target_os = "linux"))]
        let is_desktop_key = false;
        // Known to be taken: the OS is not asked
        let answer = if is_desktop_key {
            Err(global_hotkey::Error::AlreadyRegistered(hotkey))
        } else {
            self.manager.register(hotkey)
        };
        // The OS decides: free, owned by another application, or refused
        match answer {
            Ok(()) => {
                state.entries.insert(
                    id.to_owned(),
                    Entry {
                        hotkey,
                        status: HotkeyStatus::Registered,
                    },
                );
                Ok(())
            }
            // Another application owns the combination
            Err(global_hotkey::Error::AlreadyRegistered(_)) => {
                state.entries.insert(
                    id.to_owned(),
                    Entry {
                        hotkey,
                        status: HotkeyStatus::Conflict,
                    },
                );
                Err(PlatformError::AlreadyExists(format!("hotkey {accelerator}")))
            }
            // Any other refusal is kept for the status and reported
            Err(e) => {
                let text = e.to_string();
                state.entries.insert(
                    id.to_owned(),
                    Entry {
                        hotkey,
                        status: HotkeyStatus::Failed(text.clone()),
                    },
                );
                Err(PlatformError::Io(format!("hotkey {accelerator}: {text}")))
            }
        }
    }

    fn unregister(&self, id: &str) -> PlatformResult<()> {
        let mut state = lock(&self.shared);
        // An unknown id is fine; a conflicting one was never registered with the OS
        if let Some(old) = state.entries.remove(id)
            && old.status == HotkeyStatus::Registered
        {
            self.manager
                .unregister(old.hotkey)
                .map_err(|e| PlatformError::Io(format!("unregister hotkey: {e}")))?;
        }
        Ok(())
    }

    fn status(&self, id: &str) -> HotkeyStatus {
        lock(&self.shared)
            .entries
            .get(id)
            .map_or(HotkeyStatus::Unregistered, |e| e.status.clone())
    }

    fn set_sink(&self, sink: HotkeySink) -> PlatformResult<()> {
        lock(&self.shared).sink = Some(Arc::from(sink));
        Ok(())
    }
}
