//! Editor events.

use super::Event;
use crate::ids::DocumentId;

/// An editor document was opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentOpened {
    /// The document.
    pub document: DocumentId,
}

/// An editor document was closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DocumentClosed {
    /// The document.
    pub document: DocumentId,
}

impl Event for DocumentOpened {}
impl Event for DocumentClosed {}
