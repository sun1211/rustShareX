//! Copy-on-write transactions: begin, write, commit or drop to roll back.

use super::slice::{Slice, StoreError};
use super::state::{DocMeta, DocSource, Document, Entry, State, downcast};
use crate::blobs::BlobData;
use std::any::TypeId;
use std::sync::Arc;
use sx_contracts::ids::{BlobId, DocumentId};

/// A working copy of the store. Dropping it without committing is the rollback: the store never saw the changes.
pub struct Txn {
    pub(super) began: u64,
    pub(super) work: State,
}

impl Txn {
    pub(super) fn new(base: &State) -> Self {
        Self {
            began: base.version,
            work: base.clone(),
        }
    }

    /// Reads a slice on behalf of `reader` (owner, or any feature for shared slices).
    pub fn read<T: Slice>(&self, reader: &str) -> Result<&T, StoreError> {
        let entry = self
            .work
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

    /// Mutates a slice. Only its owner may; the slice is cloned, changed and swapped in (copy-on-write), so
    /// snapshots taken earlier keep the old value.
    pub fn write<T: Slice, R>(&mut self, writer: &str, f: impl FnOnce(&mut T) -> R) -> Result<R, StoreError> {
        let stamp = self.began + 1;
        let entry = self
            .work
            .slices
            .get_mut(&TypeId::of::<T>())
            .ok_or(StoreError::UnknownSlice(std::any::type_name::<T>()))?;
        // Ownership check: the runtime half of "only the owner's commands write it".
        if entry.owner != writer {
            return Err(StoreError::NotOwner {
                slice: entry.name,
                owner: entry.owner,
                writer: writer.to_owned(),
            });
        }
        let mut copy = downcast::<T>(entry)
            .cloned()
            .ok_or(StoreError::UnknownSlice(entry.name))?;
        let out = f(&mut copy);
        entry.value = Arc::new(copy);
        entry.changed_at = stamp;
        Ok(out)
    }

    /// Opens a document and makes it the active one.
    pub fn doc_create(&mut self, source: DocSource, title: impl Into<String>) -> DocumentId {
        // Ids start at 1 and are never reused within a run.
        self.work.next_doc += 1;
        let id = DocumentId(self.work.next_doc);
        self.work.docs.insert(
            id,
            Document {
                meta: DocMeta {
                    id,
                    source,
                    title: title.into(),
                    dirty: false,
                },
                slices: Default::default(),
            },
        );
        self.work.active = Some(id);
        id
    }

    /// Closes a document. The editor feature releases the blobs its slices held before calling this.
    pub fn doc_close(&mut self, id: DocumentId) -> Result<(), StoreError> {
        self.work
            .docs
            .remove(&id)
            .ok_or(StoreError::UnknownDocument(id))?;
        // Closing the active document falls back to the newest remaining one.
        if self.work.active == Some(id) {
            self.work.active = self.work.docs.keys().next_back().copied();
        }
        Ok(())
    }

    /// Chooses the active document.
    pub fn doc_activate(&mut self, id: DocumentId) -> Result<(), StoreError> {
        // Activating a missing document would leave `active` dangling.
        if !self.work.docs.contains_key(&id) {
            return Err(StoreError::UnknownDocument(id));
        }
        self.work.active = Some(id);
        Ok(())
    }

    /// Sets the unsaved-changes flag.
    pub fn doc_set_dirty(&mut self, id: DocumentId, dirty: bool) -> Result<(), StoreError> {
        self.work
            .docs
            .get_mut(&id)
            .ok_or(StoreError::UnknownDocument(id))?
            .meta
            .dirty = dirty;
        Ok(())
    }

    /// Stores (or replaces) a per-document slice owned by `owner`.
    pub fn doc_put<T: Slice>(
        &mut self,
        id: DocumentId,
        owner: &'static str,
        value: T,
    ) -> Result<(), StoreError> {
        let stamp = self.began + 1;
        let doc = self
            .work
            .docs
            .get_mut(&id)
            .ok_or(StoreError::UnknownDocument(id))?;
        // Replacing another feature's slice is the same violation as writing it.
        if let Some(existing) = doc.slices.get(&TypeId::of::<T>())
            && existing.owner != owner
        {
            // Report the real owner so the offending feature can be found.
            return Err(StoreError::NotOwner {
                slice: existing.name,
                owner: existing.owner,
                writer: owner.to_owned(),
            });
        }
        doc.slices.insert(
            TypeId::of::<T>(),
            Entry {
                owner,
                shared: false,
                name: std::any::type_name::<T>(),
                value: Arc::new(value),
                changed_at: stamp,
            },
        );
        Ok(())
    }

    /// Mutates a per-document slice (owner only, copy-on-write like [`Txn::write`]).
    pub fn doc_write<T: Slice, R>(
        &mut self,
        id: DocumentId,
        writer: &str,
        f: impl FnOnce(&mut T) -> R,
    ) -> Result<R, StoreError> {
        let stamp = self.began + 1;
        let doc = self
            .work
            .docs
            .get_mut(&id)
            .ok_or(StoreError::UnknownDocument(id))?;
        let entry = doc
            .slices
            .get_mut(&TypeId::of::<T>())
            .ok_or(StoreError::UnknownSlice(std::any::type_name::<T>()))?;
        // Same ownership rule as app slices.
        if entry.owner != writer {
            return Err(StoreError::NotOwner {
                slice: entry.name,
                owner: entry.owner,
                writer: writer.to_owned(),
            });
        }
        let mut copy = downcast::<T>(entry)
            .cloned()
            .ok_or(StoreError::UnknownSlice(entry.name))?;
        let out = f(&mut copy);
        entry.value = Arc::new(copy);
        entry.changed_at = stamp;
        Ok(out)
    }

    /// Puts a per-document slice entry back as it was (undo/redo); `None` removes it.
    pub(crate) fn doc_restore(
        &mut self,
        id: DocumentId,
        ty: TypeId,
        entry: Option<Entry>,
    ) -> Result<(), StoreError> {
        let stamp = self.began + 1;
        let doc = self
            .work
            .docs
            .get_mut(&id)
            .ok_or(StoreError::UnknownDocument(id))?;
        // Restoring counts as a change, so readers using `since` redraw.
        match entry {
            Some(mut e) => {
                e.changed_at = stamp;
                doc.slices.insert(ty, e);
            }
            None => {
                doc.slices.remove(&ty);
            }
        }
        Ok(())
    }

    /// Stores a blob with one reference.
    pub fn blob_insert(&mut self, data: BlobData) -> BlobId {
        self.work.blobs.insert(data)
    }

    /// Adds a reference to a blob.
    pub fn blob_retain(&mut self, id: BlobId) -> Result<(), StoreError> {
        // `retain` reports an unknown id instead of creating one.
        if self.work.blobs.retain(id) {
            Ok(())
        } else {
            Err(StoreError::UnknownBlob(id))
        }
    }

    /// Drops a reference; true when that freed the blob.
    pub fn blob_release(&mut self, id: BlobId) -> Result<bool, StoreError> {
        // Releasing a blob that is already gone is a bug in the caller, not a silent no-op.
        if self.work.blobs.refs(id) == 0 {
            return Err(StoreError::UnknownBlob(id));
        }
        Ok(self.work.blobs.release(id))
    }
}
