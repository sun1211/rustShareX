//! `GlobalHotkeys`, `InputSynthesizer` and `InputHooks` (architect §7.11).
//!
//! Original: `HotkeyManager` / `HotkeyForm` (RegisterHotKey), `InputManager` and `LowLevelMouseHook`.
//! Ported from: `$TS packages/core/src/interfaces/interaction.ts` and the hotkey registration of `system.ts`.

use crate::error::PlatformResult;
use sx_geometry::{Physical, Point};

/// Whether a registered hotkey is active.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotkeyStatus {
    /// Not registered.
    Unregistered,
    /// Registered and active.
    Registered,
    /// Another application owns the combination.
    Conflict,
    /// The OS refused (missing permission, invalid combination); the text is for the log.
    Failed(String),
}

/// Receives the id of a pressed hotkey; it must only post to the inbox.
pub type HotkeySink = Box<dyn Fn(&str) + Send + Sync>;

/// System-wide hotkeys. A combination is text such as `Ctrl+Shift+4`; the hotkeys model library parses it.
pub trait GlobalHotkeys: Send + Sync {
    /// Registers `accelerator` under `id`. Re-registering an id replaces its combination; an empty combination is
    /// `Invalid`; a combination already owned by another id is `AlreadyExists`.
    fn register(&self, id: &str, accelerator: &str) -> PlatformResult<()>;
    /// Removes a registration; an unknown id is fine.
    fn unregister(&self, id: &str) -> PlatformResult<()>;
    /// The state of `id`.
    fn status(&self, id: &str) -> HotkeyStatus;
    /// Sets where presses go.
    fn set_sink(&self, sink: HotkeySink) -> PlatformResult<()>;
}

/// Sends input to other applications (scrolling capture).
pub trait InputSynthesizer: Send + Sync {
    /// Scrolls by `delta_y` lines (positive scrolls down) at `at`.
    fn scroll(&self, at: Point<Physical>, delta_y: i32) -> PlatformResult<()>;
    /// Presses a key combination.
    fn key(&self, accelerator: &str) -> PlatformResult<()>;
}

/// A global mouse event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MouseEvent {
    /// The pointer moved.
    Move(Point<Physical>),
    /// A button went down (1 left, 2 right, 3 middle).
    Down(u8, Point<Physical>),
    /// A button went up.
    Up(u8, Point<Physical>),
}

/// Receives mouse events; it must only post to the inbox.
pub type MouseSink = Box<dyn Fn(MouseEvent) + Send + Sync>;

/// Global mouse hook (mouse highlighter, auto-capture triggers).
pub trait InputHooks: Send + Sync {
    /// Starts delivering events to `sink`; replaces an earlier sink.
    fn start(&self, sink: MouseSink) -> PlatformResult<()>;
    /// Stops delivering; stopping twice is fine.
    fn stop(&self) -> PlatformResult<()>;
}
