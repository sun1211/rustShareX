//! The read side: a cheap consistent snapshot of one store version.

use super::slice::{Slice, StoreError};
use super::state::Entry;
use super::state::{DocMeta, State, downcast};
use crate::blobs::{BlobData, BlobInfo};
use std::any::TypeId;
use std::collections::HashMap;
use std::sync::Arc;
use sx_contracts::ids::{BlobId, DocumentId};

/// A consistent, read-only snapshot. Cloning copies one `Arc`.
#[derive(Clone, Default)]
pub struct ReadView {
    state: Arc<State>,
}

impl std::fmt::Debug for ReadView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Slices are not necessarily Debug, so show only the version.
        f.debug_struct("ReadView")
            .field("version", &self.state.version)
            .finish()
    }
}

impl ReadView {
    pub(crate) fn new(state: Arc<State>) -> Self {
        Self { state }
    }

    /// The raw per-document slice entries; undo compares them by pointer.
    pub(crate) fn doc_entries(&self, id: DocumentId) -> Option<&HashMap<TypeId, Entry>> {
        self.state.docs.get(&id).map(|d| &d.slices)
    }

    /// Store version of this snapshot.
    pub fn version(&self) -> u64 {
        self.state.version
    }

    /// Any slice, unrestricted (UI, control and inspection read everything).
    pub fn get<T: Slice>(&self) -> Option<&T> {
        self.state.slices.get(&TypeId::of::<T>()).and_then(downcast::<T>)
    }

    /// A slice read on behalf of feature `reader`: allowed for the owner and for shared slices (architect §6).
    pub fn read_as<T: Slice>(&self, reader: &str) -> Result<&T, StoreError> {
        let entry = self
            .state
            .slices
            .get(&TypeId::of::<T>())
            .ok_or(StoreError::UnknownSlice(std::any::type_name::<T>()))?;
        // Private slices are readable only by their owner.
        if !entry.shared && entry.owner != reader {
            return Err(StoreError::PrivateSlice {
                slice: entry.name,
                owner: entry.owner,
                reader: reader.to_owned(),
            });
        }
        downcast::<T>(entry).ok_or(StoreError::UnknownSlice(entry.name))
    }

    /// Names of slices that changed after `version`, sorted (the UI redraws only these).
    pub fn since(&self, version: u64) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = self
            .state
            .slices
            .values()
            .filter(|e| e.changed_at > version)
            .map(|e| e.name)
            .collect();
        names.sort_unstable();
        names
    }

    /// Metadata of one document.
    pub fn doc(&self, id: DocumentId) -> Option<&DocMeta> {
        self.state.docs.get(&id).map(|d| &d.meta)
    }

    /// A per-document slice.
    pub fn doc_get<T: Slice>(&self, id: DocumentId) -> Option<&T> {
        let doc = self.state.docs.get(&id)?;
        doc.slices.get(&TypeId::of::<T>()).and_then(downcast::<T>)
    }

    /// All open documents in creation order.
    pub fn documents(&self) -> Vec<&DocMeta> {
        self.state.docs.values().map(|d| &d.meta).collect()
    }

    /// The active document, if any.
    pub fn active(&self) -> Option<DocumentId> {
        self.state.active
    }

    /// A blob's data.
    pub fn blob(&self, id: BlobId) -> Option<Arc<BlobData>> {
        self.state.blobs.get(id)
    }

    /// Reference count of a blob (0 when absent).
    pub fn blob_refs(&self, id: BlobId) -> u32 {
        self.state.blobs.refs(id)
    }

    /// Number of live blobs.
    pub fn blob_count(&self) -> usize {
        self.state.blobs.len()
    }

    /// Blob metadata, never bytes.
    pub fn blob_infos(&self) -> Vec<BlobInfo> {
        self.state.blobs.infos()
    }

    /// The `state.inspect` document: version, slices as JSON, documents and blob metadata (architect §6.2).
    pub fn inspect(&self) -> serde_json::Value {
        // Sort by name so the output is stable across runs.
        let mut slices: Vec<(&str, serde_json::Value)> = self
            .state
            .slices
            .values()
            .map(|e| (e.name, e.value.to_json()))
            .collect();
        slices.sort_by(|a, b| a.0.cmp(b.0));
        serde_json::json!({
            "version": self.state.version,
            "slices": slices.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<serde_json::Map<_, _>>(),
            "documents": self.state.docs.values().map(|d| &d.meta).collect::<Vec<_>>(),
            "active": self.state.active,
            "blobs": self.state.blobs.infos(),
        })
    }
}
