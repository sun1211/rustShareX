//! The viewport registry: which OS windows the shell shows (architect §8, plan R5-06a).
//!
//! Original: none (WinForms forms). Ported from: `$TS` window manager. Only `main` exists in the walking skeleton;
//! screens add their own kinds one at a time.

/// A window the shell can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ViewportKind {
    /// The main window (the root viewport).
    Main,
}

impl ViewportKind {
    /// The stable id of the window, used by E2E tests and the control channel.
    pub fn id(self) -> &'static str {
        // One arm per window
        match self {
            Self::Main => "main",
        }
    }

    /// The stable accessibility id of the window's root node.
    pub fn root_a11y_id(self) -> &'static str {
        // One arm per window
        match self {
            Self::Main => "s-main-root",
        }
    }
}

/// The open windows, in the order they were opened.
#[derive(Clone, Debug)]
pub struct Viewports {
    open: Vec<ViewportKind>,
}

impl Default for Viewports {
    fn default() -> Self {
        // The main window is open from the start
        Self {
            open: vec![ViewportKind::Main],
        }
    }
}

impl Viewports {
    /// The open windows.
    pub fn open(&self) -> &[ViewportKind] {
        &self.open
    }

    /// Whether `kind` is open.
    pub fn is_open(&self, kind: ViewportKind) -> bool {
        self.open.contains(&kind)
    }
}
