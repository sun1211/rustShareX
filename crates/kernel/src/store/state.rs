//! The data a store version consists of. Cloning it is cheap, which makes transactions copy-on-write.

use super::slice::{AnySlice, Slice};
use crate::blobs::BlobTable;
use std::any::TypeId;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use sx_contracts::ids::{DocumentId, TaskId};

/// Where an editor document came from.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub enum DocSource {
    /// Annotating the image of a task.
    Task(TaskId),
    /// A file opened in the standalone editor.
    File(String),
    /// An image taken from the clipboard.
    Clipboard,
}

/// Document metadata (architect §6).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DocMeta {
    /// The document id.
    pub id: DocumentId,
    /// Origin of the image.
    pub source: DocSource,
    /// Window title.
    pub title: String,
    /// Unsaved changes.
    pub dirty: bool,
}

/// One slice value with its bookkeeping.
#[derive(Clone)]
pub(crate) struct Entry {
    pub owner: &'static str,
    pub shared: bool,
    pub name: &'static str,
    pub value: Arc<dyn AnySlice>,
    pub changed_at: u64,
}

/// An editor session: meta plus its own slices.
#[derive(Clone)]
pub(crate) struct Document {
    pub meta: DocMeta,
    pub slices: HashMap<TypeId, Entry>,
}

/// One consistent version of everything.
#[derive(Clone, Default)]
pub(crate) struct State {
    pub version: u64,
    pub slices: HashMap<TypeId, Entry>,
    pub docs: BTreeMap<DocumentId, Document>,
    pub active: Option<DocumentId>,
    pub next_doc: u64,
    pub blobs: BlobTable,
}

/// Reads `T` out of an entry; `None` when the stored type differs.
pub(crate) fn downcast<T: Slice>(entry: &Entry) -> Option<&T> {
    // Deref the Arc so the call lands on the slice value, not on the Arc.
    (*entry.value).as_any().downcast_ref::<T>()
}
