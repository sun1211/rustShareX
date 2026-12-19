//! The CPU pool under load, before and after the worker pool replaced rayon (plan v6 card C2 row E-21, §4 rule 7).
//!
//! It uses only the public `Pools` API, so the same file measures both implementations. Two numbers per run:
//! the time for the pool to finish a batch of small tasks (throughput) and the time from `spawn` to the start of the
//! first task of a pool that has not run anything yet (the cost of starting a worker on demand).
//! Run: `cargo run --release -p sx-kernel --example pool_bench`.
#![allow(clippy::print_stdout)] // a bench prints its numbers; there is nothing else to report them to

use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use sx_kernel::jobs::{Pool, Pools};

/// How many tasks one batch holds.
const TASKS: usize = 40_000;
/// How many batches are timed; the median is reported.
const RUNS: usize = 9;

/// A task of about 10 microseconds of arithmetic that the optimiser cannot remove.
fn work() -> u64 {
    let mut x = 1_u64;
    // A loop of dependent multiplications
    for i in 0..4_000_u64 {
        x = black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i));
    }
    x
}

/// The time `pools` needs to run `TASKS` tasks of [`work`] on the CPU pool.
fn batch(pools: &Pools) -> Duration {
    let done = Arc::new((Mutex::new(0_usize), Condvar::new()));
    let start = Instant::now();
    // Every task counts itself in; the last one wakes the waiting thread
    for _ in 0..TASKS {
        let done = Arc::clone(&done);
        pools.spawn(
            Pool::Cpu,
            Box::new(move || {
                black_box(work());
                let (count, wake) = &*done;
                let mut count = count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                *count += 1;
                // The last task of the batch wakes the waiter
                if *count == TASKS {
                    wake.notify_one();
                }
            }),
        );
    }
    let (count, wake) = &*done;
    let mut count = count.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // Wait until all tasks counted themselves in
    while *count < TASKS {
        count = wake
            .wait(count)
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
    start.elapsed()
}

/// The time from `spawn` to the start of the task on a pool that never ran anything.
fn first_task() -> Duration {
    let pools = Pools::new(7, 4).unwrap_or_else(|_| std::process::exit(1));
    let started = Arc::new(AtomicUsize::new(0));
    let begin = Instant::now();
    let seen = Arc::clone(&started);
    pools.spawn(Pool::Cpu, Box::new(move || seen.store(1, Ordering::SeqCst)));
    // Spin until the task ran; it is a few microseconds to a fraction of a millisecond
    while started.load(Ordering::SeqCst) == 0 {
        std::hint::spin_loop();
    }
    begin.elapsed()
}

/// The median of `values`.
fn median(mut values: Vec<Duration>) -> Duration {
    values.sort();
    values[values.len() / 2]
}

fn main() {
    // A pool of the size the app uses on this machine
    let cores = std::thread::available_parallelism().map_or(2, usize::from);
    let pools = Pools::new(cores.saturating_sub(1).max(1), 4).unwrap_or_else(|_| std::process::exit(1));
    // One batch warms the pool and the caches; it is not counted
    batch(&pools);
    let batches: Vec<Duration> = (0..RUNS).map(|_| batch(&pools)).collect();
    let firsts: Vec<Duration> = (0..RUNS).map(|_| first_task()).collect();
    println!(
        "batch of {TASKS} tasks on {} workers: median {:.1} ms (runs {:?} ms)",
        cores.saturating_sub(1).max(1),
        median(batches.clone()).as_secs_f64() * 1e3,
        batches
            .iter()
            .map(|d| (d.as_secs_f64() * 1e3).round())
            .collect::<Vec<_>>()
    );
    println!(
        "first task of a fresh pool: median {:.0} us (runs {:?} us)",
        median(firsts.clone()).as_secs_f64() * 1e6,
        firsts
            .iter()
            .map(|d| (d.as_secs_f64() * 1e6).round())
            .collect::<Vec<_>>()
    );
}
