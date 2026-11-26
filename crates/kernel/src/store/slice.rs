//! Slice trait, type erasure and the store error (architect §6).

use serde::Serialize;
use std::any::Any;
use sx_contracts::ids::{BlobId, DocumentId};

/// A typed block of state owned by one feature. Anything cloneable and serializable qualifies.
pub trait Slice: Clone + Send + Sync + Serialize + 'static {}
impl<T: Clone + Send + Sync + Serialize + 'static> Slice for T {}

/// Object-safe view of a slice so the store can hold them side by side.
pub(crate) trait AnySlice: Send + Sync {
    /// The value as `Any`, for downcasting back to `T`.
    fn as_any(&self) -> &dyn Any;
    /// JSON for `state.inspect`.
    fn to_json(&self) -> serde_json::Value;
}

impl<T: Slice> AnySlice for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn to_json(&self) -> serde_json::Value {
        // A slice that cannot serialize shows as null instead of failing inspection.
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }
}

/// Why a store operation failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The slice type was never registered.
    #[error("slice `{0}` is not registered")]
    UnknownSlice(&'static str),
    /// A slice type was registered twice.
    #[error("slice `{0}` is already registered")]
    DuplicateSlice(&'static str),
    /// Only the owner may write a slice (architect §6).
    #[error("feature `{writer}` may not write slice `{slice}` owned by `{owner}`")]
    NotOwner {
        /// Slice type name.
        slice: &'static str,
        /// The owning feature.
        owner: &'static str,
        /// The feature that tried to write.
        writer: String,
    },
    /// A non-shared slice read by another feature.
    #[error("feature `{reader}` may not read private slice `{slice}` owned by `{owner}`")]
    PrivateSlice {
        /// Slice type name.
        slice: &'static str,
        /// The owning feature.
        owner: &'static str,
        /// The feature that tried to read.
        reader: String,
    },
    /// The document does not exist (or was closed).
    #[error("document {0:?} does not exist")]
    UnknownDocument(DocumentId),
    /// The blob does not exist (or was freed).
    #[error("blob {0:?} does not exist")]
    UnknownBlob(BlobId),
    /// The store changed since the transaction began.
    #[error("transaction is stale: began at version {began}, store is at {current}")]
    Stale {
        /// Version the transaction started from.
        began: u64,
        /// Version the store has now.
        current: u64,
    },
}
