//! The X11 hotkey manager: key grabs on a connection of its own, read by a thread that sleeps until a key arrives.
//!
//! Original: `HotkeyManager` (`RegisterHotKey`). The manager of the `global-hotkey` crate looks for keys every 50 ms, which
//! wakes the processor 20 times a second while nothing happens (T2b allows 1); this one blocks on the connection. Its answers are
//! the ones of the crate, so `NativeHotkeys` treats both alike.

use super::desktop_keys::{modifier_mask, symbol};
use super::input::key_code;
use super::x11::{X11, lost, refused};
use crate::error::PlatformResult;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{Error, GlobalHotKeyEvent, HotKeyState};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use x11rb::connection::Connection as _;
use x11rb::errors::ReplyError;
use x11rb::protocol::xkb::{ConnectionExt as _, ID, PerClientFlag};
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask, Window};
use x11rb::protocol::{ErrorKind, Event};

/// One grabbed combination.
struct Grab {
    id: u32,
    key: u8,
    mods: ModMask,
    /// Whether the key is down: the repeats of a held key are not presses.
    pressed: bool,
}

/// The grabs, shared by the callers and the thread.
type Grabs = Arc<Mutex<Vec<Grab>>>;

/// Locks the grabs; they are plain data, so a poisoned lock is still usable.
fn lock(grabs: &Mutex<Vec<Grab>>) -> MutexGuard<'_, Vec<Grab>> {
    grabs.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The states of Num Lock and Caps Lock a hotkey works in: a grab holds for exactly one state, so each combination needs four.
fn lock_states() -> [ModMask; 4] {
    [
        ModMask::default(),
        ModMask::M2,
        ModMask::LOCK,
        ModMask::M2 | ModMask::LOCK,
    ]
}

/// The events of a key that went down (`Some(held modifiers)`) or up (`None`), and the new state of its grabs.
fn key_events(grabs: &mut [Grab], key: u8, down: Option<ModMask>) -> Vec<GlobalHotKeyEvent> {
    let mut events = Vec::new();
    // Every combination of this key; the same key may have several with different modifiers
    for grab in grabs.iter_mut().filter(|g| g.key == key) {
        // Whether this grab changes, and to what
        let state = match down {
            // The first press of exactly this combination
            Some(mods) if mods == grab.mods && !grab.pressed => HotKeyState::Pressed,
            // The key of a pressed combination went up, whatever modifiers are still held
            None if grab.pressed => HotKeyState::Released,
            // A repeat, other modifiers, or a release nobody waits for
            _ => continue,
        };
        grab.pressed = state == HotKeyState::Pressed;
        events.push(GlobalHotKeyEvent { id: grab.id, state });
    }
    events
}

/// Reads keys until the mailbox gets a message or the server goes away.
fn listen(x: &X11, mailbox: Window, grabs: &Mutex<Vec<Grab>>, handler: impl Fn(GlobalHotKeyEvent)) {
    // The server also reports Num Lock, Caps Lock and the mouse buttons as held; only these four are part of a hotkey
    let of_hotkeys = ModMask::CONTROL | ModMask::SHIFT | ModMask::M4 | ModMask::M1;
    // Blocks while no hotkey is pressed
    while let Ok(event) = x.conn.wait_for_event() {
        // The manager was dropped
        if matches!(&event, Event::ClientMessage(m) if m.window == mailbox) {
            return;
        }
        // Which key it is, and the modifiers held when it went down
        let (key, down) = if let Event::KeyPress(e) = &event {
            (e.detail, Some(ModMask::from(e.state.bits()) & of_hotkeys))
        } else if let Event::KeyRelease(e) = &event {
            (e.detail, None)
        } else {
            // Nothing else was asked for
            continue;
        };
        let events = key_events(&mut lock(grabs), key, down);
        // Called without the lock, so the handler may register or release hotkeys
        for event in events {
            handler(event);
        }
    }
}

/// The hotkeys of this process on the X server.
pub struct HotKeyThread {
    x: Arc<X11>,
    grabs: Grabs,
    mailbox: Window,
}

impl HotKeyThread {
    /// Connects and starts the thread that calls `handler` for each press and release.
    pub fn new(handler: impl Fn(GlobalHotKeyEvent) + Send + 'static) -> PlatformResult<Self> {
        let x = Arc::new(X11::connect()?);
        x.conn
            .xkb_use_extension(1, 0)
            .map_err(lost)?
            .reply()
            .map_err(refused)?;
        // A held key then sends presses only; without this each repeat looks like a release and a new press
        let repeat = PerClientFlag::DETECTABLE_AUTO_REPEAT;
        x.conn
            .xkb_per_client_flags(
                ID::USE_CORE_KBD.into(),
                repeat,
                repeat,
                Default::default(),
                Default::default(),
                Default::default(),
            )
            .map_err(lost)?
            .reply()
            .map_err(refused)?;
        let mailbox = x.mailbox()?;
        let grabs = Grabs::default();
        let (connection, table) = (x.clone(), grabs.clone());
        std::thread::Builder::new()
            .name("sx-hotkeys".to_owned())
            .spawn(move || listen(&connection, mailbox, &table, handler))
            .map_err(|e| {
                crate::error::PlatformError::Io(format!("the hotkey thread could not start: {e}"))
            })?;
        Ok(Self { x, grabs, mailbox })
    }

    /// The key number of the hotkey on the keyboard layout in use.
    fn key(&self, hotkey: HotKey) -> Result<u8, Error> {
        let refusal = |why: String| Error::FailedToRegister(format!("{}: {why}", hotkey.key));
        let symbol = symbol(&hotkey).ok_or_else(|| refusal("not a key of this system".to_owned()))?;
        key_code(&self.x, symbol).map_err(|e| refusal(e.to_string()))
    }

    /// Gives up the grabs of a combination; one that is not held is not an error for the server.
    fn release(&self, key: u8, mods: ModMask) {
        // One grab per state of the lock keys
        for state in lock_states() {
            // A broken connection has no grabs left
            if let Ok(request) = self.x.conn.ungrab_key(key, self.x.root, mods | state) {
                request.ignore_error();
            }
        }
        // The other programs may use the combination as soon as this returns
        let _ = self.x.sync();
    }

    /// Grabs the combination; `AlreadyRegistered` when another program or this one has it.
    pub fn register(&self, hotkey: HotKey) -> Result<(), Error> {
        let (key, mods) = (self.key(hotkey)?, modifier_mask(&hotkey));
        // The server lets one client grab the same key twice
        if lock(&self.grabs).iter().any(|g| g.key == key && g.mods == mods) {
            return Err(Error::AlreadyRegistered(hotkey));
        }
        // One grab per state of the lock keys
        for state in lock_states() {
            let answer = self
                .x
                .conn
                .grab_key(
                    false,
                    self.x.root,
                    mods | state,
                    key,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .map_err(ReplyError::from)
                .and_then(|request| request.check());
            // A refusal takes the grabs of the other states back, so the key is wholly free or wholly ours
            if let Err(error) = answer {
                self.release(key, mods);
                // "Access" is the server's word for "another program has it"
                let taken = matches!(&error, ReplyError::X11Error(e) if e.error_kind == ErrorKind::Access);
                // The hotkey row shows the two differently
                return Err(if taken {
                    Error::AlreadyRegistered(hotkey)
                } else {
                    Error::FailedToRegister(refused(error).to_string())
                });
            }
        }
        lock(&self.grabs).push(Grab {
            id: hotkey.id(),
            key,
            mods,
            pressed: false,
        });
        Ok(())
    }

    /// Releases the combination; one that is not held is fine.
    pub fn unregister(&self, hotkey: HotKey) -> Result<(), Error> {
        // The key number of the grab counts: the keyboard layout may have changed since
        let held = {
            let mut grabs = lock(&self.grabs);
            let index = grabs.iter().position(|g| g.id == hotkey.id());
            index.map(|i| grabs.swap_remove(i))
        };
        // Nothing to give back for an unknown one
        if let Some(grab) = held {
            self.release(grab.key, grab.mods);
        }
        Ok(())
    }
}

impl Drop for HotKeyThread {
    fn drop(&mut self) {
        // The thread ends, and with it the connection and every grab; a server that is gone has ended it already
        let _ = self.x.wake(self.mailbox);
    }
}

#[cfg(test)]
mod tests {
    use super::{Grab, key_events};
    use global_hotkey::HotKeyState::{Pressed, Released};
    use x11rb::protocol::xproto::ModMask;

    /// Covers: [F-HOTKEYS-CONTRACT] a held key is one press and one release, only of the combination whose modifiers are held; the
    /// release counts even when the modifiers went up first.
    #[test]
    fn a_held_key_is_one_press_and_one_release() {
        let grab = |id, mods| Grab {
            id,
            key: 40,
            mods,
            pressed: false,
        };
        let mut grabs = [grab(1, ModMask::CONTROL), grab(2, ModMask::SHIFT)];
        let mut step = |key, down| -> Vec<_> {
            let events = key_events(&mut grabs, key, down);
            events.iter().map(|e| (e.id, e.state)).collect()
        };
        assert_eq!(step(40, Some(ModMask::CONTROL)), [(1, Pressed)]);
        // The repeats of the held key
        assert_eq!(step(40, Some(ModMask::CONTROL)), []);
        // Another key, and the same key with modifiers nobody registered
        assert_eq!(step(41, Some(ModMask::CONTROL)), []);
        assert_eq!(step(40, Some(ModMask::M1)), []);
        assert_eq!(step(40, None), [(1, Released)]);
        assert_eq!(step(40, None), []);
        // It can be pressed again
        assert_eq!(step(40, Some(ModMask::CONTROL)), [(1, Pressed)]);
    }
}
