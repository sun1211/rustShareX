//! The store: typed slices, documents and blobs behind copy-on-write transactions (architect §6).
//!
//! Original: none (new architecture). Ported from: `$TS packages/core/src/stores/` (what the UI needs to read).

mod slice;
mod state;
mod txn;
mod view;

pub use slice::{Slice, StoreError};
pub use state::{DocMeta, DocSource};
pub use txn::Txn;
pub use view::ReadView;

pub(crate) use state::Entry;
use state::State;
use std::any::TypeId;
use std::sync::Arc;

/// All application state. Writes go through [`Txn`]; reads through [`ReadView`].
#[derive(Default)]
pub struct Store {
    state: Arc<State>,
}

impl Store {
    /// An empty store at version 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a slice type at install time. `owner` is the only feature allowed to write it; `shared` lets
    /// every feature read it (the type is declared in contracts for that).
    pub fn register<T: Slice>(
        &mut self,
        owner: &'static str,
        shared: bool,
        initial: T,
    ) -> Result<(), StoreError> {
        let key = TypeId::of::<T>();
        let name = std::any::type_name::<T>();
        // One slice per type: two owners for the same type would break the write rule.
        if self.state.slices.contains_key(&key) {
            return Err(StoreError::DuplicateSlice(name));
        }
        Arc::make_mut(&mut self.state).slices.insert(
            key,
            Entry {
                owner,
                shared,
                name,
                value: Arc::new(initial),
                changed_at: 0,
            },
        );
        Ok(())
    }

    /// Starts a transaction on a copy of the current state.
    pub fn begin(&self) -> Txn {
        Txn::new(&self.state)
    }

    /// Makes the transaction's changes the new state and bumps the version. Dropping the `Txn` instead rolls back.
    pub fn commit(&mut self, txn: Txn) -> Result<u64, StoreError> {
        // The dispatcher is serial; a stale transaction means two were open at once, which must never commit.
        if txn.began != self.state.version {
            return Err(StoreError::Stale {
                began: txn.began,
                current: self.state.version,
            });
        }
        let mut next = txn.work;
        next.version += 1;
        let version = next.version;
        self.state = Arc::new(next);
        Ok(version)
    }

    /// A consistent snapshot of the current state.
    pub fn view(&self) -> ReadView {
        ReadView::new(Arc::clone(&self.state))
    }

    /// Current version.
    pub fn version(&self) -> u64 {
        self.state.version
    }
}
