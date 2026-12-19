//! Worker pools: one small pool type serves the CPU work and the blocking I/O (architect §10, plan v6 card C4).
//!
//! A pool starts with no thread. Queuing a task starts a worker when more tasks wait than workers are idle and fewer than `max`
//! run, and a worker that has found no task for [`IDLE_EXIT`] ends. So an idle app holds no pool thread and its stacks.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// A unit of work for a pool.
pub type Task = Box<dyn FnOnce() + Send + 'static>;

/// How long a worker waits for a task before it ends (plan v6 card C4: 30 s).
pub const IDLE_EXIT: Duration = Duration::from_secs(30);

/// Which pool a job runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    /// Encode, effects, crop, stitching, quantize.
    Cpu,
    /// Capture grabs, network, FFmpeg, SQLite, file scans.
    Io,
}

/// Why a pool could not start.
#[derive(Debug, thiserror::Error)]
pub enum PoolError {
    /// The pool has no room for a worker (a pool of no thread would never run a task).
    #[error("cannot start the pool `{0}`: it needs room for at least one worker")]
    NoWorker(String),
}

/// What the workers and the queue share.
struct Shared {
    state: Mutex<State>,
    /// Signalled when a task is queued or the pool is closed.
    wake: Condvar,
}

/// Everything behind the lock.
struct State {
    /// Tasks waiting for a worker, oldest first.
    queue: VecDeque<Task>,
    /// Workers alive: running a task or waiting for one.
    workers: usize,
    /// Workers waiting for a task right now.
    idle: usize,
    /// `used[i]` is true while a worker has the number `i`, so a thread name is not given to two workers.
    used: Vec<bool>,
    /// The pool was dropped: workers end once the queue is empty.
    closed: bool,
}

/// A set of up to `max` threads that start on demand and end when idle. Work queues up when every worker is busy.
pub struct WorkerPool {
    shared: Arc<Shared>,
    /// The thread names are `{name}-{number}`.
    name: &'static str,
    max: usize,
    /// How long a worker waits for a task before it ends.
    idle_exit: Duration,
}

impl WorkerPool {
    /// A pool with no worker yet; `max` is the most it will run at once.
    pub fn new(name: &'static str, max: usize, idle_exit: Duration) -> Result<Self, PoolError> {
        // A pool that may start no worker would never run a task
        if max == 0 {
            return Err(PoolError::NoWorker(name.to_owned()));
        }
        Ok(Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    queue: VecDeque::new(),
                    workers: 0,
                    idle: 0,
                    used: vec![false; max],
                    closed: false,
                }),
                wake: Condvar::new(),
            }),
            name,
            max,
            idle_exit,
        })
    }

    /// How many workers are alive.
    pub fn workers(&self) -> usize {
        lock(&self.shared).workers
    }

    /// How many workers wait for a task right now.
    pub fn idle_workers(&self) -> usize {
        lock(&self.shared).idle
    }

    /// Queues a task, and starts a worker for it when none is free to take it and the pool has room.
    pub fn spawn(&self, task: Task) {
        let mut state = lock(&self.shared);
        state.queue.push_back(task);
        // A worker is waiting for each task queued, or the pool is full: tell a waiting worker (none may wait)
        if state.queue.len() <= state.idle || state.workers >= self.max {
            drop(state);
            self.shared.wake.notify_one();
            // Nothing more to start
            return;
        }
        // More tasks wait than workers wait for one (the idle count can be stale by a woken worker that has not yet taken its
        // task, which makes the pool start one worker more, never one fewer): a new worker takes the next task. The lowest
        // free number names it.
        let number = state.used.iter().position(|taken| !taken).unwrap_or(0);
        state.used[number] = true;
        state.workers += 1;
        let shared = Arc::clone(&self.shared);
        let idle_exit = self.idle_exit;
        let name = format!("{}-{number}", self.name);
        let started = std::thread::Builder::new()
            .name(name.clone())
            .spawn(move || work(&shared, number, idle_exit));
        // The thread started: it finds the task in the queue
        if started.is_ok() {
            // The worker has it
            return;
        }
        // It could not start: its place is free again
        state.used[number] = false;
        state.workers -= 1;
        tracing::error!("cannot start the pool thread {name}");
        // With no worker at all nobody would ever run the queue, so the caller runs the task rather than lose it
        if state.workers == 0
            && let Some(task) = state.queue.pop_back()
        {
            drop(state);
            task();
        }
    }
}

impl Drop for WorkerPool {
    /// The workers finish what is queued and end.
    fn drop(&mut self) {
        lock(&self.shared).closed = true;
        self.shared.wake.notify_all();
    }
}

/// Takes the lock; a worker that panicked while holding it left a state that is still consistent.
fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The life of one worker: take a task, run it, and end after `idle_exit` without one.
fn work(shared: &Shared, number: usize, idle_exit: Duration) {
    let mut state = lock(shared);
    // One task after the other until the pool is closed and drained, or nothing came for the idle time
    loop {
        // The oldest task first; it runs with the lock released
        if let Some(task) = state.queue.pop_front() {
            drop(state);
            // A panic that reaches the pool must not end the worker (jobs catch their own; this is the last net); the log
            // names no content, because the task is opaque here
            if catch_unwind(AssertUnwindSafe(task)).is_err() {
                tracing::error!("a task panicked on a pool thread; the worker goes on");
            }
            state = lock(shared);
            continue;
        }
        // Closed and drained: the worker ends
        if state.closed {
            break;
        }
        // Wait for a task; the lock is released while waiting
        state.idle += 1;
        let (guard, timeout) = shared
            .wake
            .wait_timeout(state, idle_exit)
            .unwrap_or_else(PoisonError::into_inner);
        state = guard;
        state.idle -= 1;
        // Timed out with nothing queued (checked under the lock a spawner also holds): the worker ends. A task queued while the
        // worker was waking is found by the next turn of the loop instead.
        if ends_after_wait(timeout.timed_out(), state.queue.len()) {
            break;
        }
    }
    // The worker's place and number are free again
    state.workers -= 1;
    state.used[number] = false;
}

/// Whether a worker that stopped waiting ends: only after a timeout with nothing queued. A task queued while the worker was
/// waking up (its notification found nobody waiting) is run by the worker instead, so a task is never left in the queue of a pool
/// whose last worker has gone.
fn ends_after_wait(timed_out: bool, queued: usize) -> bool {
    timed_out && queued == 0
}

/// Both pools.
pub struct Pools {
    cpu: WorkerPool,
    io: WorkerPool,
}

impl Pools {
    /// The pools; no thread starts until a task is queued.
    pub fn new(cpu_threads: usize, io_threads: usize) -> Result<Self, PoolError> {
        Ok(Self {
            cpu: WorkerPool::new("sx-cpu", cpu_threads.max(1), IDLE_EXIT)?,
            io: WorkerPool::new("sx-io", io_threads.max(1), IDLE_EXIT)?,
        })
    }

    /// Runs `task` on `pool`.
    pub fn spawn(&self, pool: Pool, task: Task) {
        // The choice of pool is the only difference between the two kinds of job.
        match pool {
            Pool::Cpu => self.cpu.spawn(task),
            Pool::Io => self.io.spawn(task),
        }
    }

    /// How many workers each pool has alive: (CPU, I/O).
    pub fn workers(&self) -> (usize, usize) {
        (self.cpu.workers(), self.io.workers())
    }
}

#[cfg(test)]
mod tests {
    use super::ends_after_wait;

    /// Covers: [C4-3] a worker that timed out with a task waiting runs it; only a timeout with an empty queue ends the worker.
    #[test]
    fn a_worker_that_timed_out_with_a_task_waiting_runs_it_instead_of_ending() {
        // The queue is empty and the wait ran out: the worker ends
        assert!(ends_after_wait(true, 0));
        // A task arrived while the worker woke up: it stays and takes the task
        assert!(!ends_after_wait(true, 1));
        assert!(!ends_after_wait(true, 7));
        // Woken by a notification (or spuriously) before the time was up: it never ends
        assert!(!ends_after_wait(false, 0));
        assert!(!ends_after_wait(false, 3));
    }
}
