//! A page in the settings window.

/// Registers one settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsPage {
    /// Unique id.
    pub id: &'static str,
    /// Translation key of the page title.
    pub label_key: &'static str,
    /// Sort position in the page list.
    pub order: u32,
}
