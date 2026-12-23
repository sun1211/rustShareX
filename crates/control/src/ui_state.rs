//! The state of the UI stack as the control channel reports it (plan v7 card K7-09 step 1; v6 card B5).
//!
//! Original: none. The lifecycle of design B writes its state here; `ui.state` reads it, and a `ui.*` method that needs a window
//! says `ui_down` while the stack is Down. The cell is shared, not global, so each test and each router has its own.

use std::sync::atomic::{AtomicU8, Ordering};

/// The code a `ui.*` method answers while the UI is Down.
pub const UI_DOWN: &str = "ui_down";

/// Where the UI stack is in its life: nothing, being built, built, or kept for a while after the last window closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiState {
    /// No window, no GPU, no egui context: the tray-only app.
    Down,
    /// The stack is being built because a window is wanted.
    Warming,
    /// The stack is built and a window is wanted.
    Up,
    /// The last window closed; the stack stays for the linger time.
    Linger,
}

impl UiState {
    /// The name on the wire.
    #[must_use]
    pub fn name(self) -> &'static str {
        // One name per state
        match self {
            Self::Down => "down",
            Self::Warming => "warming",
            Self::Up => "up",
            Self::Linger => "linger",
        }
    }

    /// The number the cell stores.
    fn code(self) -> u8 {
        // The order of the enum, written out so a new state cannot shift the others
        match self {
            Self::Down => 0,
            Self::Warming => 1,
            Self::Up => 2,
            Self::Linger => 3,
        }
    }

    /// The state a stored number means; anything else reads as Up, the state of an app with no lifecycle.
    fn from_code(code: u8) -> Self {
        // The inverse of `code`
        match code {
            0 => Self::Down,
            1 => Self::Warming,
            3 => Self::Linger,
            _ => Self::Up,
        }
    }
}

/// The state, shared between the host that changes it and the router that reports it.
#[derive(Debug)]
pub struct UiStateCell(AtomicU8);

impl UiStateCell {
    /// A cell that starts in `state`.
    #[must_use]
    pub fn new(state: UiState) -> Self {
        Self(AtomicU8::new(state.code()))
    }

    /// The state now.
    #[must_use]
    pub fn get(&self) -> UiState {
        UiState::from_code(self.0.load(Ordering::SeqCst))
    }

    /// The host moved to `state`.
    pub fn set(&self, state: UiState) {
        self.0.store(state.code(), Ordering::SeqCst);
    }
}

impl Default for UiStateCell {
    /// An app with no lifecycle is always Up.
    fn default() -> Self {
        Self::new(UiState::Up)
    }
}
