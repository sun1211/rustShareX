//! The context a command runs in: its transaction, the follow-up queue and the outbox for effects, jobs, timers
//! and events (architect §7.3). Everything here is discarded when the command fails or panics.

use super::CommandError;
use crate::effects::Effect;
use crate::events::Emitted;
use crate::jobs::JobSpec;
use crate::scheduler::{TimerKey, TimerOp};
use crate::store::{Slice, Store, StoreError, Txn};
use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::collections::HashMap;
use std::time::Duration;
use sx_contracts::events::Event;
use sx_contracts::ids::DocumentId;
use sx_contracts::origin::Origin;

pub use crate::store::ReadView;

/// A command to run later: typed inside one feature, id plus JSON across features (architect §5.3).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandRequest {
    /// Command id.
    pub id: Cow<'static, str>,
    /// JSON params.
    pub params: serde_json::Value,
}

/// Typed items a command asks for that only happen after commit (effects, jobs, timers, events). Later cards
/// define the item types and the post-commit hooks that drain them.
#[derive(Default)]
pub struct Outbox {
    items: HashMap<TypeId, Vec<Box<dyn Any + Send>>>,
}

impl Outbox {
    /// Adds an item; items of one type keep their order.
    pub fn push<T: Any + Send>(&mut self, item: T) {
        self.items
            .entry(TypeId::of::<T>())
            .or_default()
            .push(Box::new(item));
    }

    /// Takes every item of type `T`, in order.
    pub fn take<T: Any + Send>(&mut self) -> Vec<T> {
        // Items are stored by type, so the downcast always succeeds; anything else is dropped.
        self.items
            .remove(&TypeId::of::<T>())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|b| b.downcast::<T>().ok().map(|b| *b))
            .collect()
    }

    /// Number of items of type `T` waiting.
    pub fn count<T: Any + Send>(&self) -> usize {
        self.items.get(&TypeId::of::<T>()).map_or(0, Vec::len)
    }

    /// True when nothing is waiting.
    pub fn is_empty(&self) -> bool {
        self.items.values().all(Vec::is_empty)
    }
}

impl From<StoreError> for CommandError {
    fn from(e: StoreError) -> Self {
        // A store error inside a command is a bug (wrong owner, missing slice); the text names the slice only.
        CommandError::Failed {
            key: "error.unknown".to_owned(),
            detail: e.to_string(),
        }
    }
}

/// What a running command may do; side effects take effect only at commit.
pub struct Ctx {
    origin: Origin,
    target: Option<DocumentId>,
    feature: &'static str,
    txn: Txn,
    queued: Vec<CommandRequest>,
    outbox: Outbox,
}

impl Ctx {
    /// A context with an empty transaction and no owning feature; for commands that touch no state.
    pub fn new(origin: Origin, target: Option<DocumentId>) -> Self {
        Self::begin("", Store::new().begin(), origin, target)
    }

    /// A context for a command of `feature` running inside `txn` (the dispatcher's step 6).
    pub fn begin(feature: &'static str, txn: Txn, origin: Origin, target: Option<DocumentId>) -> Self {
        Self {
            origin,
            target,
            feature,
            txn,
            queued: Vec::new(),
            outbox: Outbox::default(),
        }
    }

    /// Where the command came from.
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// The editor document the command targets.
    pub fn target(&self) -> Option<DocumentId> {
        self.target
    }

    /// The feature that owns the running command.
    pub fn feature(&self) -> &'static str {
        self.feature
    }

    /// Reads a slice (own, or shared by another feature).
    pub fn read<T: Slice>(&self) -> Result<&T, CommandError> {
        Ok(self.txn.read::<T>(self.feature)?)
    }

    /// Mutates a slice this feature owns.
    pub fn write<T: Slice, R>(&mut self, f: impl FnOnce(&mut T) -> R) -> Result<R, CommandError> {
        Ok(self.txn.write::<T, R>(self.feature, f)?)
    }

    /// The transaction, for documents and blobs.
    pub fn txn(&mut self) -> &mut Txn {
        &mut self.txn
    }

    /// The outbox for post-commit items.
    pub fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    /// Emits an event; it reaches subscribers only after this command commits.
    pub fn emit<E: Event>(&mut self, event: E) {
        self.outbox.push(Emitted::new(event));
    }

    /// Records a side effect to run after commit, in recorded order.
    pub fn effect(&mut self, effect: Effect) {
        self.outbox.push(effect);
    }

    /// Requests a background job to start after commit.
    pub fn request_job(&mut self, job: JobSpec) {
        self.outbox.push(job);
    }

    /// Schedules `then` to run after `after`; the same key replaces the earlier timer.
    pub fn schedule(&mut self, key: TimerKey, after: Duration, then: CommandRequest) {
        self.outbox.push(TimerOp::Schedule { key, after, then });
    }

    /// Cancels a timer after commit.
    pub fn cancel_timer(&mut self, key: TimerKey) {
        self.outbox.push(TimerOp::Cancel(key));
    }

    /// Queues a follow-up command that runs after this one commits (FIFO).
    pub fn enqueue(&mut self, next: CommandRequest) {
        self.queued.push(next);
    }

    /// Follow-ups queued so far, in order.
    pub fn queued(&self) -> &[CommandRequest] {
        &self.queued
    }

    /// Takes the queued follow-ups (the dispatcher does this at commit).
    pub fn take_queued(&mut self) -> Vec<CommandRequest> {
        std::mem::take(&mut self.queued)
    }

    /// Splits the context into what the dispatcher commits: transaction, follow-ups and outbox.
    pub fn into_parts(self) -> (Txn, Vec<CommandRequest>, Outbox) {
        (self.txn, self.queued, self.outbox)
    }
}
