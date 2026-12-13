//! `Tray`: notification-area icon, tooltip, menu and click events (architect §7.11).
//!
//! Original: `NotifyIcon` in `ShareX.TrayIcon`. Menu structure comes from the menu model library; this trait only
//! shows what it is given.

use crate::error::PlatformResult;

/// One row of the tray menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayMenuItem {
    /// Stable id sent back in [`TrayEvent::MenuItem`].
    pub id: String,
    /// Label, already translated.
    pub label: String,
    /// False shows the row greyed out.
    pub enabled: bool,
    /// Nested rows (a submenu).
    pub children: Vec<TrayMenuItem>,
}

/// A user action on the tray icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// Left click.
    Click,
    /// Double click.
    DoubleClick,
    /// Middle click.
    MiddleClick,
    /// A menu row was chosen.
    MenuItem(String),
}

/// Receives tray events; it must only post to the inbox.
pub type TraySink = Box<dyn Fn(TrayEvent) + Send + Sync>;

/// The tray icon.
pub trait Tray: Send + Sync {
    /// Shows or hides the icon.
    fn set_visible(&self, visible: bool) -> PlatformResult<()>;
    /// Sets the hover text.
    fn set_tooltip(&self, text: &str) -> PlatformResult<()>;
    /// Replaces the menu.
    fn set_menu(&self, items: Vec<TrayMenuItem>) -> PlatformResult<()>;
    /// Sets where events go.
    fn set_sink(&self, sink: TraySink) -> PlatformResult<()>;
    /// Pops the menu up at the cursor now, as a click on the icon does (the `ToggleTrayMenu` job). Several asks before the
    /// OS draws it are one menu.
    fn show_menu(&self) -> PlatformResult<()>;
}
