//! Worker pools: a rayon pool for CPU work and a fixed set of blocking threads for I/O (architect §10).

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

/// A unit of work for a pool.
pub type Task = Box<dyn FnOnce() + Send + 'static>;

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
    /// The CPU pool could not be built.
    #[error("cannot start the CPU pool: {0}")]
    Cpu(String),
    /// An I/O thread could not be spawned.
    #[error("cannot start an I/O thread: {0}")]
    Io(String),
}

/// A bounded set of threads for blocking calls. Work queues up when every thread is busy.
pub struct IoPool {
    tx: Sender<Task>,
}

impl IoPool {
    /// Starts `threads` workers (at least one).
    pub fn new(threads: usize) -> Result<Self, PoolError> {
        let (tx, rx) = channel::<Task>();
        let shared: Arc<Mutex<Receiver<Task>>> = Arc::new(Mutex::new(rx));
        // Every worker takes the next task from the shared receiver.
        for i in 0..threads.max(1) {
            let rx = Arc::clone(&shared);
            std::thread::Builder::new()
                .name(format!("sx-io-{i}"))
                .spawn(move || {
                    // Hold the lock only while waiting for a task, never while running it.
                    loop {
                        let task = rx.lock().unwrap_or_else(PoisonError::into_inner).recv();
                        // A closed channel means the pool was dropped: the thread ends.
                        match task {
                            Ok(task) => task(),
                            Err(_) => break,
                        }
                    }
                })
                .map_err(|e| PoolError::Io(e.to_string()))?;
        }
        Ok(Self { tx })
    }

    /// Queues a task.
    pub fn spawn(&self, task: Task) {
        let _ = self.tx.send(task);
    }
}

/// Both pools.
pub struct Pools {
    cpu: rayon::ThreadPool,
    io: IoPool,
}

impl Pools {
    /// Builds the pools.
    pub fn new(cpu_threads: usize, io_threads: usize) -> Result<Self, PoolError> {
        let cpu = rayon::ThreadPoolBuilder::new()
            .num_threads(cpu_threads.max(1))
            .thread_name(|i| format!("sx-cpu-{i}"))
            .build()
            .map_err(|e| PoolError::Cpu(e.to_string()))?;
        Ok(Self {
            cpu,
            io: IoPool::new(io_threads)?,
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
}
