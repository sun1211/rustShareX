//! A button on a toast notification.

use crate::flags::ToastClickAction;

/// Registers one toast action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToastAction {
    /// Unique id.
    pub id: &'static str,
    /// Translation key of the label.
    pub label_key: &'static str,
    /// The action it triggers.
    pub action: ToastClickAction,
}
