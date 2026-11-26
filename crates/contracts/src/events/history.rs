//! History events.

use super::Event;

/// An item was added to the history database.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryItemAdded {
    /// Row id in the history database.
    pub row: u64,
}

impl Event for HistoryItemAdded {}
