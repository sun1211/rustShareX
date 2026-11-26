//! The runtime: inbox, pools, jobs, effects and timers wired together for one dispatcher (architect §10).

use crate::dispatcher::PostCommit;
use crate::effects::{EffectHook, EffectRunner};
use crate::inbox::{Inbox, InboxItem, InboxSender, Waker};
use crate::jobs::{JobHook, JobManager, PoolError, Pools};
use crate::scheduler::{Clock, Scheduler, TimerHook};
use std::sync::Arc;
use sx_contracts::origin::Origin;

/// Thread counts for the pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeConfig {
    /// Threads in the CPU (rayon) pool.
    pub cpu_threads: usize,
    /// Threads in the I/O pool.
    pub io_threads: usize,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        // Leave one core for the UI thread; I/O work mostly waits, so a few threads are enough.
        let cores = std::thread::available_parallelism().map_or(2, usize::from);
        Self {
            cpu_threads: cores.saturating_sub(1).max(1),
            io_threads: 4,
        }
    }
}

/// Everything that runs outside the dispatcher but reports back through it.
pub struct Runtime {
    inbox: Inbox,
    sender: InboxSender,
    /// Job bookkeeping and the pools.
    pub jobs: JobManager,
    /// Pending timers.
    pub scheduler: Scheduler,
    /// The effect worker.
    pub effects: EffectRunner,
}

impl Runtime {
    /// Starts the pools and the effect worker. `waker` asks the shell to drain the inbox.
    pub fn new(
        config: RuntimeConfig,
        clock: Arc<dyn Clock>,
        waker: Option<Waker>,
    ) -> Result<Self, PoolError> {
        let (inbox, sender) = Inbox::channel(waker);
        let pools = Arc::new(Pools::new(config.cpu_threads, config.io_threads)?);
        Ok(Self {
            jobs: JobManager::new(pools, sender.clone()),
            scheduler: Scheduler::new(clock),
            effects: EffectRunner::new(sender.clone()),
            inbox,
            sender,
        })
    }

    /// A sender for threads that report back (watchers, listeners).
    pub fn sender(&self) -> InboxSender {
        self.sender.clone()
    }

    /// The post-commit hooks for steps 10-12, in pipeline order: effects, jobs, timers.
    pub fn hooks(&self) -> Vec<Box<dyn PostCommit>> {
        vec![
            Box::new(EffectHook(self.effects.clone())),
            Box::new(JobHook(self.jobs.clone())),
            Box::new(TimerHook(self.scheduler.clone())),
        ]
    }

    /// Moves due timers into the inbox with origin `Timer`.
    pub fn fire_due_timers(&self) {
        // Timers come out earliest first, so they enter the inbox in that order.
        for (_key, request) in self.scheduler.poll_due() {
            self.sender.post(InboxItem {
                request,
                origin: Origin::Timer,
                stamp: None,
            });
        }
    }

    /// Takes up to `max` waiting items.
    pub fn drain(&self, max: usize) -> Vec<InboxItem> {
        self.inbox.drain(max)
    }
}
