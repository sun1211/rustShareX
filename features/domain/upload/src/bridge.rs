//! The link between the upload feature's document and the settings feature's (convention: features never depend on each
//! other, so the two meet in the shared slices `UploadersDocument` and `UploadersDraft` of the contracts).
//!
//! Original: none. Ported from: `$TS` `UploaderConfigService` over `settings.uploaders`. Before each command the newer
//! settings document is taken over; after it, an edit is handed back as a draft and announced with `UploadersEdited`.

use crate::config::UploadersStore;
use crate::state::UploadDeps;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::events::settings::UploadersEdited;
use sx_contracts::shared::uploaders_document::{UploadersDocument, UploadersDraft};
use sx_kernel::{CommandError, Ctx, ReadView};
use sx_sharex_json::{Value, WriteOptions, read_json, write_json};

/// The document store of the feature, with the bookkeeping the bridge needs.
pub struct SyncedStore {
    doc: Mutex<Value>,
    /// Saves the services asked for.
    saves: AtomicU64,
    /// Saves already handed to the settings feature.
    pushed: AtomicU64,
    /// The settings revision last taken over.
    seen: AtomicU64,
}

impl SyncedStore {
    /// A store holding `doc` until the settings document arrives.
    pub fn new(doc: Value) -> Self {
        Self {
            doc: Mutex::new(doc),
            saves: AtomicU64::new(0),
            pushed: AtomicU64::new(0),
            seen: AtomicU64::new(0),
        }
    }

    /// Takes over a document from settings without counting it as an edit.
    fn load(&self, doc: Value, revision: u64) {
        // A poisoned lock drops the write; the next pull retries it
        if let Ok(mut slot) = self.doc.lock() {
            *slot = doc;
            self.seen.store(revision, Ordering::SeqCst);
        }
    }

    /// Whether services asked for a save that was not handed over yet.
    fn dirty(&self) -> bool {
        self.saves.load(Ordering::SeqCst) != self.pushed.load(Ordering::SeqCst)
    }
}

impl UploadersStore for SyncedStore {
    fn get(&self) -> Value {
        // A poisoned lock reads as an empty document
        self.doc
            .lock()
            .map(|d| d.clone())
            .unwrap_or_else(|_| Value::Object(sx_sharex_json::Object::new()))
    }

    fn replace(&self, doc: Value) {
        // A poisoned lock drops the write
        if let Ok(mut slot) = self.doc.lock() {
            *slot = doc;
        }
    }

    fn save_soon(&self) {
        self.saves.fetch_add(1, Ordering::SeqCst);
    }
}

/// Takes the settings document over when it is newer than the one this feature last saw.
pub fn pull(ctx: &Ctx, deps: &UploadDeps) {
    // Without a bridge (a custom store) the services own the document.
    let Some(store) = &deps.bridge else {
        return;
    };
    // Settings may not be installed: the feature then keeps its own document.
    let Ok(shared) = ctx.read::<UploadersDocument>() else {
        return;
    };
    take_over(store, shared);
}

/// The same takeover from an event handler's view (a new document announced by `SettingsChanged`).
pub fn pull_view(view: &ReadView, store: &SyncedStore) {
    // Settings may not be installed: the feature then keeps its own document.
    if let Some(shared) = view.get::<UploadersDocument>() {
        take_over(store, shared);
    }
}

/// Loads `shared` into the store when it is newer and no edit is waiting.
fn take_over(store: &SyncedStore, shared: &UploadersDocument) {
    // An unloaded or unchanged document leaves ours alone, and so does one with edits not handed over yet.
    if shared.text.is_empty() || shared.revision == store.seen.load(Ordering::SeqCst) || store.dirty() {
        return;
    }
    // An unreadable text keeps the current document rather than losing it.
    if let Ok(doc) = read_json(&shared.text) {
        store.load(doc, shared.revision);
    }
}

/// Hands an edit back to the settings feature as a draft and announces it.
pub fn push(ctx: &mut Ctx, deps: &UploadDeps) -> Result<(), CommandError> {
    // Without a bridge nothing is handed over.
    let Some(store) = &deps.bridge else {
        return Ok(());
    };
    // Reads and refusals leave the document as it was.
    if !store.dirty() {
        return Ok(());
    }
    let text = write_json(&store.get(), WriteOptions::default())
        .map_err(|e| CommandError::InvalidParams(e.to_string()))?;
    let revision = ctx.read::<UploadersDraft>()?.revision + 1;
    ctx.write::<UploadersDraft, _>(|d| {
        d.text = text;
        d.revision = revision;
    })?;
    ctx.emit(UploadersEdited { revision });
    store
        .pushed
        .store(store.saves.load(Ordering::SeqCst), Ordering::SeqCst);
    Ok(())
}
