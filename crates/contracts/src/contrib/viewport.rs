//! A secondary window (egui viewport).

/// Declares a window a feature can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewportDecl {
    /// Unique id.
    pub id: &'static str,
    /// Translation key of the window title.
    pub title_key: &'static str,
    /// Default size in UI units.
    pub default_size: (u32, u32),
}
