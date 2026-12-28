//! The dispatcher: the only way state changes (architect §9.3, invariants I1–I3, I8).
//!
//! Original: none (new architecture). Ported from: the `$TS` command bus.

mod observe;
mod policy;

pub use observe::{Observation, Observer, TracingObserver, outcome_of};
pub use policy::{AllowAll, SystemPolicy, check as check_policy, origin_allowed};

use crate::command::Registry;
use crate::command::{CommandError, CommandRequest, Ctx, Outbox, ReadView};
use crate::events::{Emitted, EventBus};
use crate::runtime::Runtime;
use crate::scheduler::{Clock, SystemClock};
use crate::store::Store;
use crate::undo::{UndoConfig, UndoManager, UndoState};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Instant;
use sx_contracts::ids::DocumentId;
use sx_contracts::origin::Origin;

/// Longest chain of follow-ups started by follow-ups. A longer chain is cut off and reported.
pub const MAX_CHAIN_DEPTH: usize = 16;
/// Most follow-ups one dispatch may run, so a fan-out loop cannot run forever.
pub const MAX_FOLLOW_UPS: usize = 256;

/// One request to run a command.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// Command id.
    pub id: String,
    /// JSON params (`null` for none).
    pub params: serde_json::Value,
    /// Where it came from.
    pub origin: Origin,
    /// Explicit editor document; `None` uses the active one.
    pub target: Option<DocumentId>,
    /// Confirms a destructive command.
    pub force: bool,
}

impl Request {
    /// A request for `id` from `origin` with no params, target or force.
    pub fn new(id: impl Into<String>, origin: Origin) -> Self {
        Self {
            id: id.into(),
            params: serde_json::Value::Null,
            origin,
            target: None,
            force: false,
        }
    }

    /// Sets the params.
    #[must_use]
    pub fn params(mut self, params: serde_json::Value) -> Self {
        self.params = params;
        self
    }

    /// Sets the target document.
    #[must_use]
    pub fn target(mut self, target: DocumentId) -> Self {
        self.target = Some(target);
        self
    }

    /// Confirms a destructive command.
    #[must_use]
    pub fn force(mut self) -> Self {
        self.force = true;
        self
    }
}

/// The result of a follow-up command.
#[derive(Debug, PartialEq)]
pub struct FollowUp {
    /// Command id.
    pub id: String,
    /// Who asked for it: the origin of the first request, or [`Origin::Event`] for what an event handler queued.
    pub origin: Origin,
    /// Its output or error. A failing follow-up never undoes the command that queued it.
    pub result: Result<serde_json::Value, CommandError>,
}

/// What one dispatch produced.
#[derive(Debug, PartialEq)]
pub struct Dispatch {
    /// The requested command's output.
    pub output: serde_json::Value,
    /// Store version after the command and all its follow-ups.
    pub version: u64,
    /// Follow-ups in the order they ran.
    pub follow_ups: Vec<FollowUp>,
}

/// What a post-commit hook sees (steps 9–13).
pub struct Committed<'a> {
    /// The command that committed.
    pub command: &'a str,
    /// Its origin.
    pub origin: Origin,
    /// The store version it committed.
    pub version: u64,
    /// The state after the commit.
    pub view: ReadView,
    /// What the command put in its outbox; hooks take the items they own.
    pub outbox: &'a mut Outbox,
}

/// Work done only after a successful commit: undo, effects, jobs, timers, events (invariant I8).
pub trait PostCommit: Send {
    /// Called once per committed command, in registration order. Never called for a failed command.
    fn after_commit(&mut self, committed: &mut Committed<'_>);
}

/// What a successful pipeline run hands back.
struct Executed {
    output: serde_json::Value,
    queued: Vec<(CommandRequest, Origin)>,
}

/// Owns the registry and the store and runs every command through the pipeline.
pub struct Dispatcher {
    registry: Registry,
    store: Store,
    policy: Box<dyn SystemPolicy>,
    hooks: Vec<Box<dyn PostCommit>>,
    observer: Box<dyn Observer>,
    runtime: Option<Runtime>,
    events: EventBus,
    undo: UndoManager,
    clock: Arc<dyn Clock>,
}

/// One inbox message after it went through the pipeline.
#[derive(Debug)]
pub struct Pumped {
    /// The command id.
    pub id: String,
    /// Job, Timer or another origin.
    pub origin: Origin,
    /// What the dispatch returned.
    pub result: Result<Dispatch, CommandError>,
}

impl Dispatcher {
    /// A dispatcher over `registry` and `store` with no system policy and the tracing observer.
    pub fn new(mut registry: Registry, store: Store) -> Self {
        // The bus moves out of the registry: only the dispatcher delivers events.
        let events = registry.take_events();
        Self {
            registry,
            store,
            policy: Box::new(AllowAll),
            hooks: Vec::new(),
            observer: Box::new(TracingObserver),
            runtime: None,
            events,
            undo: UndoManager::new(UndoConfig::default()),
            clock: Arc::new(SystemClock::default()),
        }
    }

    /// Replaces the undo limits (the editor uses the defaults: 50 steps, 5 canvas snapshots).
    pub fn set_undo_config(&mut self, config: UndoConfig) {
        self.undo = UndoManager::new(config);
    }

    /// Replaces the clock used for undo coalescing.
    pub fn set_clock(&mut self, clock: Arc<dyn Clock>) {
        self.clock = clock;
    }

    /// How many steps `doc` can undo and redo.
    pub fn undo_state(&self, doc: DocumentId) -> UndoState {
        self.undo.state(doc)
    }

    /// Undoes the newest step of `doc`; false when there is nothing to undo. Commits a new version and marks
    /// the document as changed.
    pub fn undo(&mut self, doc: DocumentId) -> Result<bool, CommandError> {
        self.step(doc, true)
    }

    /// Redoes the last undone step of `doc`; false when there is nothing to redo.
    pub fn redo(&mut self, doc: DocumentId) -> Result<bool, CommandError> {
        self.step(doc, false)
    }

    fn step(&mut self, doc: DocumentId, undoing: bool) -> Result<bool, CommandError> {
        // The document must exist; its history may still be empty.
        if self.store.view().doc(doc).is_none() {
            return Err(CommandError::NoDocument);
        }
        // Without a document there is nothing to undo.
        let taken = if undoing {
            self.undo.take_undo(doc)
        } else {
            self.undo.take_redo(doc)
        };
        // Empty stack: nothing to do, nothing committed.
        let Some(step) = taken else {
            return Ok(false);
        };
        // Empty stack: report false.
        let entries = if undoing {
            step.undo_entries()
        } else {
            step.redo_entries()
        };
        let mut txn = self.store.begin();
        // Put every touched slice back, then flag the document as modified.
        let applied = entries
            .iter()
            .try_for_each(|(ty, entry)| txn.doc_restore(doc, *ty, entry.clone()))
            .and_then(|()| txn.doc_set_dirty(doc, true));
        // A failed restore leaves the store untouched and the step where it was.
        if applied.is_err() || self.store.commit(txn).is_err() {
            if undoing {
                self.undo.push_undo(doc, step);
            } else {
                self.undo.push_redo(doc, step);
            }
            // Roll the step back where it came from.
            return Err(CommandError::Internal);
        }
        // The step moves to the opposite stack.
        if undoing {
            self.undo.push_redo(doc, step);
        } else {
            self.undo.push_undo(doc, step);
        }
        Ok(true)
    }

    /// Replaces the system policy.
    pub fn set_policy(&mut self, policy: Box<dyn SystemPolicy>) {
        self.policy = policy;
    }

    /// Replaces the observer.
    pub fn set_observer(&mut self, observer: Box<dyn Observer>) {
        self.observer = observer;
    }

    /// Adds a post-commit hook; hooks run in the order they were added.
    pub fn add_hook(&mut self, hook: Box<dyn PostCommit>) {
        self.hooks.push(hook);
    }

    /// Attaches the runtime and registers its hooks (effects, jobs, timers) after the ones already added, so
    /// undo hooks added earlier keep running first.
    pub fn attach_runtime(&mut self, runtime: Runtime) {
        // Registration order is pipeline order: steps 10, 11, 12.
        self.hooks.extend(runtime.hooks());
        self.runtime = Some(runtime);
    }

    /// The attached runtime.
    pub fn runtime(&self) -> Option<&Runtime> {
        self.runtime.as_ref()
    }

    /// Runs what arrived from other threads: due timers, job and effect completions, watcher events. At most
    /// `max` messages per call (one frame's batch). Outdated or cancelled job completions are discarded.
    pub fn pump(&mut self, max: usize) -> Vec<Pumped> {
        // Without a runtime there is nothing to pump.
        let Some(runtime) = &self.runtime else {
            return Vec::new();
        };
        // Timers first, so due ones are part of this batch.
        runtime.fire_due_timers();
        let items = runtime.drain(max);
        let jobs = runtime.jobs.clone();
        let mut done = Vec::new();
        // Handle the batch in arrival order.
        for item in items {
            // A completion of a replaced, cancelled or already accepted job is dropped without running.
            if let Some(stamp) = item.stamp
                && !jobs.accept(&stamp)
            {
                continue;
            }
            let id = item.request.id.clone().into_owned();
            let request = Request {
                id: id.clone(),
                params: item.request.params,
                origin: item.origin,
                target: None,
                force: false,
            };
            done.push(Pumped {
                id,
                origin: item.origin,
                result: self.dispatch(request),
            });
        }
        done
    }

    /// A snapshot of the current state.
    pub fn view(&self) -> ReadView {
        self.store.view()
    }

    /// The command registry.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Runs `request` through the pipeline, then drains the follow-up queue through the same pipeline (step 15).
    pub fn dispatch(&mut self, request: Request) -> Result<Dispatch, CommandError> {
        let root = self.execute(&request, 0)?;
        let mut follow_ups = Vec::new();
        // Generation 1 is what the request queued; each follow-up's own queue is one generation deeper.
        let mut queue: VecDeque<(CommandRequest, Origin, usize)> =
            root.queued.into_iter().map(|(r, o)| (r, o, 1)).collect();
        // FIFO: the oldest follow-up runs first.
        while let Some((next, origin, depth)) = queue.pop_front() {
            // A runaway chain or fan-out is cut off, reported once, and the rest of the queue is dropped.
            if depth > MAX_CHAIN_DEPTH || follow_ups.len() >= MAX_FOLLOW_UPS {
                tracing::error!(target: "sx::command", command = %next.id, depth, "follow-up chain cut off");
                follow_ups.push(FollowUp {
                    id: next.id.into_owned(),
                    origin,
                    result: Err(CommandError::Failed {
                        key: "error.unknown".to_owned(),
                        detail: "follow-up limit reached".to_owned(),
                    }),
                });
                break;
            }
            // Follow-ups keep the origin (events: Origin::Event), so the same policy applies (I3); `force` is never inherited.
            let sub = Request {
                id: next.id.clone().into_owned(),
                params: next.params,
                origin,
                target: request.target,
                force: false,
            };
            // A failed follow-up is reported in the result list and does not stop the queue.
            let result = match self.execute(&sub, depth) {
                Ok(done) => {
                    // Its own follow-ups go to the back of the queue.
                    queue.extend(done.queued.into_iter().map(|(r, o)| (r, o, depth + 1)));
                    Ok(done.output)
                }
                Err(e) => Err(e),
            };
            follow_ups.push(FollowUp {
                id: sub.id,
                origin,
                result,
            });
        }
        Ok(Dispatch {
            output: root.output,
            version: self.store.version(),
            follow_ups,
        })
    }

    /// One command through steps 1–14, with the observation taken around all of it.
    fn execute(&mut self, request: &Request, depth: usize) -> Result<Executed, CommandError> {
        let started = Instant::now();
        let result = self.pipeline(request);
        self.observer.observe(&Observation {
            command: request.id.clone(),
            origin: request.origin,
            duration: started.elapsed(),
            outcome: outcome_of(&result),
            depth,
        });
        result
    }

    /// Steps 1–13.
    fn pipeline(&mut self, request: &Request) -> Result<Executed, CommandError> {
        let view = self.store.view();
        // 1. resolve
        let command = self
            .registry
            .get(&request.id)
            .cloned()
            .ok_or_else(|| CommandError::Unknown(request.id.clone()))?;
        let feature = self.registry.feature_of(&request.id).unwrap_or("");
        let meta = command.meta();
        // 2. decode params
        command.validate_params(&request.params)?;
        // 3. policy
        policy::check(
            &request.id,
            &meta,
            request.origin,
            request.force,
            self.policy.as_ref(),
            &view,
        )?;
        // 4. target: an explicit document must exist, otherwise the active one; undoable commands need one.
        let target = match request.target {
            Some(id) if view.doc(id).is_none() => return Err(CommandError::NoDocument),
            Some(id) => Some(id),
            None => view.active(),
        };
        // A command that pushes undo steps belongs to a document.
        if meta.undoable && target.is_none() {
            return Err(CommandError::NoDocument);
        }
        // 5. enabled
        command
            .enabled(&view, &request.params)
            .map_err(CommandError::Disabled)?;
        // 6. begin txn, 7. run guarded against panics. Dropping the context on failure is the rollback of the
        // slices, blobs, outbox (effects, jobs, timers, events) and follow-up queue at once.
        let mut ctx = Ctx::begin(feature, self.store.begin(), request.origin, target);
        let ran = catch_unwind(AssertUnwindSafe(|| command.run(&mut ctx, request.params.clone())));
        // A caught panic is an internal error; dropping the context rolls everything back.
        let output = match ran {
            Ok(result) => result?,
            // The panic payload may hold user content, so it is dropped, never logged.
            Err(_) => return Err(CommandError::Internal),
        };
        // 8. commit
        let (txn, queued, mut outbox) = ctx.into_parts();
        let version = self.store.commit(txn).map_err(|_| CommandError::Internal)?;
        let after = self.store.view();
        // 9. undo: editor documents only, and only when the command changed something in its document.
        if meta.undoable
            && let Some(doc) = target
        {
            self.undo
                .record(doc, &view, &after, meta.undo_coalesce_key, self.clock.now());
        }
        // Histories of closed documents go away with them.
        self.undo.prune(&after);
        // 10-12. effects, jobs, timers: hooks, only after the commit (I8).
        // Each hook sees the same committed state and shares the outbox.
        for hook in &mut self.hooks {
            let mut committed = Committed {
                command: &request.id,
                origin: request.origin,
                version,
                view: after.clone(),
                outbox: &mut outbox,
            };
            // A panicking hook must not take the dispatcher down; the commit already happened.
            if catch_unwind(AssertUnwindSafe(|| hook.after_commit(&mut committed))).is_err() {
                tracing::error!(target: "sx::command", command = %request.id, "post-commit hook panicked");
            }
        }
        // 13. events: subscribers see the committed state and may only enqueue; their commands run as Origin::Event.
        let emitted = outbox.take::<Emitted>();
        let reactions = self.events.deliver(&emitted, &after);
        let mut queued: Vec<(CommandRequest, Origin)> =
            queued.into_iter().map(|r| (r, request.origin)).collect();
        queued.extend(reactions.into_iter().map(|r| (r, Origin::Event)));
        Ok(Executed { output, queued })
    }
}
