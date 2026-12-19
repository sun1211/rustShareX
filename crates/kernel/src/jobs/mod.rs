//! Jobs: background work with keys, generations, cancellation, progress and panic-safe completion
//! (architect §7.7, invariant I9).
//!
//! Original: none (new architecture). Ported from: `$TS services/task-service/` (stop/cancel lessons).

mod pool;

pub use pool::{IDLE_EXIT, Pool, PoolError, Pools, WorkerPool};

use crate::command::CommandRequest;
use crate::dispatcher::{Committed, PostCommit};
use crate::inbox::{InboxItem, InboxSender, JobId, JobStamp};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::ids::JobKey;
use sx_contracts::origin::Origin;

/// Latest progress of a job. Writers overwrite, readers see the newest value, nothing queues up.
#[derive(Clone, Debug, Default)]
pub struct ProgressCell {
    done: Arc<AtomicU64>,
    total: Arc<AtomicU64>,
}

impl ProgressCell {
    /// Records `done` of `total` (total 0 means unknown).
    pub fn set(&self, done: u64, total: u64) {
        // Total first so a reader never sees `done` larger than a stale total.
        self.total.store(total, Ordering::Release);
        self.done.store(done, Ordering::Release);
    }

    /// The latest `(done, total)`.
    pub fn get(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Acquire),
            self.total.load(Ordering::Acquire),
        )
    }
}

/// What a running job may use. R1-10/R1-11 add the platform bundle here (architect §7.0).
pub struct JobEnv<'a> {
    /// Checked cooperatively by long loops.
    pub cancel: &'a CancelToken,
    /// Where the job publishes progress.
    pub progress: &'a ProgressCell,
}

/// A job to start after commit.
pub struct JobSpec {
    /// Which pool runs it.
    pub pool: Pool,
    /// A new job with the same key cancels the previous one (latest wins).
    pub key: Option<JobKey>,
    /// Jobs of one group (for example one task) can be cancelled together.
    pub group: Option<String>,
    /// For logs; never user content.
    pub name: &'static str,
    /// The work; returns the completion command.
    pub run: Box<dyn FnOnce(&JobEnv) -> CommandRequest + Send>,
    /// The completion posted instead if `run` panics, so a job never disappears silently.
    pub failure: CommandRequest,
}

/// A running job as the read view shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobInfo {
    /// The job id.
    pub id: JobId,
    /// Its name.
    pub name: &'static str,
    /// Its key.
    pub key: Option<JobKey>,
    /// Its group.
    pub group: Option<String>,
    /// Generation: counts starts per key, so outdated results can be recognised.
    pub generation: u64,
    /// Latest `(done, total)`.
    pub progress: (u64, u64),
}

struct Running {
    name: &'static str,
    key: Option<JobKey>,
    group: Option<String>,
    generation: u64,
    cancel: CancelToken,
    progress: ProgressCell,
}

#[derive(Default)]
struct State {
    next: u64,
    running: HashMap<JobId, Running>,
    latest: HashMap<JobKey, JobId>,
    generations: HashMap<JobKey, u64>,
}

/// Starts jobs, tracks them and decides which completions are still current. Clones share the same state.
#[derive(Clone)]
pub struct JobManager {
    state: Arc<Mutex<State>>,
    pools: Arc<Pools>,
    inbox: InboxSender,
}

impl JobManager {
    /// A manager posting completions to `inbox`.
    pub fn new(pools: Arc<Pools>, inbox: InboxSender) -> Self {
        Self {
            state: Arc::default(),
            pools,
            inbox,
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // A poisoned lock means a thread panicked while holding it; the bookkeeping is still consistent.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a job. With a key, the previous job of that key is cancelled and its completion will be discarded.
    pub fn start(&self, spec: JobSpec) -> JobId {
        let cancel = CancelToken::default();
        let progress = ProgressCell::default();
        let (id, generation) = {
            let mut state = self.lock();
            state.next += 1;
            let id = JobId(state.next);
            // Keyed jobs count generations per key; keyless ones use their unique id.
            let generation = match &spec.key {
                Some(key) => {
                    let counter = state.generations.entry(key.clone()).or_insert(0);
                    *counter += 1;
                    let generation = *counter;
                    // Latest wins: cancel and forget the previous job of this key.
                    if let Some(previous) = state.latest.insert(key.clone(), id)
                        && let Some(old) = state.running.remove(&previous)
                    {
                        old.cancel.cancel();
                    }
                    generation
                }
                None => id.0,
            };
            state.running.insert(
                id,
                Running {
                    name: spec.name,
                    key: spec.key.clone(),
                    group: spec.group.clone(),
                    generation,
                    cancel: cancel.clone(),
                    progress: progress.clone(),
                },
            );
            (id, generation)
        };
        let inbox = self.inbox.clone();
        let JobSpec {
            run, failure, pool, ..
        } = spec;
        self.pools.spawn(
            pool,
            Box::new(move || {
                let env = JobEnv {
                    cancel: &cancel,
                    progress: &progress,
                };
                // A panic becomes the failure completion: exactly one completion per job (I9).
                let request = catch_unwind(AssertUnwindSafe(|| run(&env))).unwrap_or(failure);
                inbox.post(InboxItem {
                    request,
                    origin: Origin::Job,
                    stamp: Some(JobStamp { job: id, generation }),
                });
            }),
        );
        id
    }

    /// True when `stamp` is the current run of its job; consumes the job. Cancelled, replaced or already
    /// completed runs return false and their completion must be dropped.
    pub fn accept(&self, stamp: &JobStamp) -> bool {
        let mut state = self.lock();
        // Only a run that is still registered with the same generation counts.
        let current = state
            .running
            .get(&stamp.job)
            .is_some_and(|r| r.generation == stamp.generation);
        // Cancelled, replaced or finished runs are outdated.
        if !current {
            return false;
        }
        // Finished: forget it and release the key.
        if let Some(done) = state.running.remove(&stamp.job)
            && let Some(key) = done.key
            && state.latest.get(&key) == Some(&stamp.job)
        {
            state.latest.remove(&key);
        }
        true
    }

    /// Cancels every job of `group` (stop-task); returns how many.
    pub fn cancel_group(&self, group: &str) -> usize {
        let mut state = self.lock();
        let ids: Vec<JobId> = state
            .running
            .iter()
            .filter(|(_, r)| r.group.as_deref() == Some(group))
            .map(|(id, _)| *id)
            .collect();
        // Removing the job makes its late completion fail `accept`, so it is discarded.
        for id in &ids {
            // Skip jobs already gone.
            if let Some(job) = state.running.remove(id) {
                job.cancel.cancel();
                // Release the key if this job still owned it.
                if let Some(key) = job.key
                    && state.latest.get(&key) == Some(id)
                {
                    state.latest.remove(&key);
                }
            }
        }
        ids.len()
    }

    /// Cancels every job (quit).
    pub fn cancel_all(&self) -> usize {
        let mut state = self.lock();
        let count = state.running.len();
        // Signal each token, then forget them all.
        for job in state.running.values() {
            job.cancel.cancel();
        }
        state.running.clear();
        state.latest.clear();
        count
    }

    /// Number of jobs that have not completed or been cancelled.
    pub fn running_count(&self) -> usize {
        self.lock().running.len()
    }

    /// The running jobs, ordered by id (for the read view and the task list).
    pub fn jobs(&self) -> Vec<JobInfo> {
        let state = self.lock();
        let mut out: Vec<JobInfo> = state
            .running
            .iter()
            .map(|(id, r)| JobInfo {
                id: *id,
                name: r.name,
                key: r.key.clone(),
                group: r.group.clone(),
                generation: r.generation,
                progress: r.progress.get(),
            })
            .collect();
        out.sort_by_key(|j| j.id);
        out
    }
}

/// Post-commit step 11: starts the jobs the command requested.
pub struct JobHook(pub JobManager);

impl PostCommit for JobHook {
    fn after_commit(&mut self, committed: &mut Committed<'_>) {
        // Jobs start in the order they were requested.
        for spec in committed.outbox.take::<JobSpec>() {
            self.0.start(spec);
        }
    }
}
