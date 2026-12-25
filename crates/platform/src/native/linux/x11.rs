//! The shared X11 connection, the atoms the backends use, and small readers of window properties.
//!
//! Original: none (Win32 needs no connection). One connection serves the whole process; the event threads (display changes,
//! mouse hook) have their own, because they block on it.

use crate::error::{PlatformError, PlatformResult};
use std::sync::{Arc, Mutex, PoisonError};
use x11rb::connection::Connection;
use x11rb::errors::{ConnectionError, ReplyError};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    /// The names of the window-manager protocol (EWMH, ICCCM, Motif) used here.
    pub(super) Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST_STACKING,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_SUPPORTED,
        _NET_WM_DESKTOP,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_OPACITY,
        _NET_WORKAREA,
        _GTK_FRAME_EXTENTS,
        _MOTIF_WM_HINTS,
        UTF8_STRING,
    }
}

/// An open connection with its root window and atoms.
pub(super) struct X11 {
    pub conn: RustConnection,
    pub root: Window,
    /// The number of the screen, part of the compositor's name.
    pub screen: usize,
    pub atoms: Atoms,
}

/// The connection every call shares; empty until the first call and after the server went away.
static SHARED: Mutex<Option<Arc<X11>>> = Mutex::new(None);

impl X11 {
    /// A connection of its own to the display named by `DISPLAY`.
    pub fn connect() -> PlatformResult<Self> {
        let (conn, screen) =
            x11rb::connect(None).map_err(|e| PlatformError::Io(format!("X11 display: {e}")))?;
        let root = conn
            .setup()
            .roots
            .get(screen)
            .ok_or_else(|| PlatformError::Io("the X11 display has no screen".into()))?
            .root;
        let atoms = Atoms::new(&conn).map_err(lost)?.reply().map_err(refused)?;
        Ok(Self {
            conn,
            root,
            screen,
            atoms,
        })
    }

    /// The shared connection, opened on first use.
    pub fn shared() -> PlatformResult<Arc<Self>> {
        // The slot holds a whole connection or nothing, so a poisoned lock is still usable
        let mut slot = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
        // Opened before
        if let Some(open) = slot.as_ref() {
            return Ok(open.clone());
        }
        let open = Arc::new(Self::connect()?);
        *slot = Some(open.clone());
        Ok(open)
    }

    /// The 32-bit values of a property; empty when the window has no such property (or no longer exists).
    pub fn values(&self, window: Window, property: Atom) -> PlatformResult<Vec<u32>> {
        let cookie = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, u32::MAX / 4)
            .map_err(lost)?;
        // A window that closed meanwhile has no properties
        match cookie.reply() {
            Ok(reply) => Ok(reply.value32().map(Iterator::collect).unwrap_or_default()),
            Err(ReplyError::X11Error(_)) => Ok(Vec::new()),
            Err(e) => Err(refused(e)),
        }
    }

    /// The text of a property, `None` when it is missing or empty.
    pub fn text(&self, window: Window, property: Atom) -> PlatformResult<Option<String>> {
        let cookie = self
            .conn
            .get_property(false, window, property, AtomEnum::ANY, 0, u32::MAX / 4)
            .map_err(lost)?;
        // The same rule as above: a closed window has no text
        match cookie.reply() {
            Ok(reply) if !reply.value.is_empty() => {
                Ok(Some(String::from_utf8_lossy(&reply.value).into_owned()))
            }
            Ok(_) | Err(ReplyError::X11Error(_)) => Ok(None),
            Err(e) => Err(refused(e)),
        }
    }

    /// Whether the window manager says it understands `atom` (`_NET_SUPPORTED`).
    pub fn manager_supports(&self, atom: Atom) -> PlatformResult<bool> {
        Ok(self.values(self.root, self.atoms._NET_SUPPORTED)?.contains(&atom))
    }

    /// Sends what is still buffered and waits until the server handled it, so the effect is visible to the next call.
    pub fn sync(&self) -> PlatformResult<()> {
        self.conn
            .get_input_focus()
            .map_err(lost)?
            .reply()
            .map_err(refused)?;
        Ok(())
    }

    /// An invisible window of this connection. A thread that blocks on the connection ends when [`X11::wake`] writes to it.
    pub fn mailbox(&self) -> PlatformResult<Window> {
        let mailbox = self
            .conn
            .generate_id()
            .map_err(|e| PlatformError::Io(format!("X11 id: {e}")))?;
        // Never shown: it only has an address
        self.conn
            .create_window(
                0,
                mailbox,
                self.root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &CreateWindowAux::new(),
            )
            .map_err(lost)?
            .check()
            .map_err(refused)?;
        Ok(mailbox)
    }

    /// Sends the thread that owns `mailbox` a message, on whichever connection.
    pub fn wake(&self, mailbox: Window) -> PlatformResult<()> {
        let message = ClientMessageEvent::new(32, mailbox, self.atoms.UTF8_STRING, [0u32; 5]);
        // Without a mask the event goes to the client that created the window: the thread
        self.conn
            .send_event(false, mailbox, EventMask::NO_EVENT, message)
            .map_err(lost)?;
        self.sync()
    }
}

/// The connection broke: the next call opens a new one.
pub(super) fn lost(error: ConnectionError) -> PlatformError {
    // Dropping the shared handle is enough; whoever still uses the old one fails on its own
    *SHARED.lock().unwrap_or_else(PoisonError::into_inner) = None;
    PlatformError::Io(format!("X11 connection: {error}"))
}

/// A request without an answer: a broken connection, or the server refused it.
pub(super) fn refused(error: ReplyError) -> PlatformError {
    match error {
        ReplyError::ConnectionError(e) => lost(e),
        // The kind of the error is enough for the log
        ReplyError::X11Error(e) => PlatformError::Io(format!("X11 request: {:?}", e.error_kind)),
    }
}
