//! The worker pools of the kernel (plan v6 card C4): they start with no thread, start a worker when work arrives and let it go
//! after it has been idle for a while.
//!
//! Spec: card C4: "one small `WorkerPool` (task queue + condvar, a `max` and an idle timeout) serves both pools: CPU with
//! `max = cpu_threads`, I/O with `max = 4`. It starts with **0 workers**; queuing a task spawns a worker when none is idle
//! and fewer than `max` run; a worker with no task for **30 s** exits. Thread names stay (`sx-cpu-N`, `sx-io-N`)."
//! The threads are counted by name through `sx_platform::native::memory::threads`, so the tests need macOS or Linux.
//! Run: `cargo test -p sx-kernel --test pools`.
#![cfg(any(target_os = "macos", target_os = "linux"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use sx_kernel::effects::Effect;
use sx_kernel::jobs::WorkerPool;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::FakeClock;
use sx_platform::native::memory::threads::thread_names;

/// The tests count the threads of the whole process, so only one of them runs at a time.
static SERIAL: Mutex<()> = Mutex::new(());

/// Takes the turn; a test that failed before must not block the others.
fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many threads of this process have a name that starts with `prefix`.
fn threads_named(prefix: &str) -> usize {
    thread_names()
        .iter()
        .filter(|name| name.starts_with(prefix))
        .count()
}

/// Waits until `read` answers `want` (five seconds at most) and returns the last answer.
fn settle_to(want: usize, read: impl Fn() -> usize) -> usize {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut now = read();
    // Poll in small steps; threads end within milliseconds
    while now != want && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        now = read();
    }
    now
}

/// Covers: [C4-1] the helper that counts threads by name sees a thread that has a name (without this the zero counts below
/// could be true of a helper that sees nothing).
#[test]
fn the_helper_sees_a_named_thread() {
    let _turn = serial();
    let (stop, parked) = std::sync::mpsc::channel::<()>();
    let thread = std::thread::Builder::new()
        .name("sx-probe-0".to_owned())
        .spawn(move || {
            // Hold the thread until the test has looked
            let _ = parked.recv();
        })
        .expect("the thread starts");
    // The name is set by the thread itself a moment after it starts
    assert_eq!(
        settle_to(1, || threads_named("sx-probe-")),
        1,
        "the named thread is not listed"
    );
    drop(stop);
    thread.join().expect("the thread ends");
}

/// Covers: [C4-1] a new runtime has no thread of the pools and no effect worker; the threads come when work does.
#[test]
fn a_new_runtime_has_no_pool_threads() {
    let _turn = serial();
    // The pools of an earlier test may still be ending their threads
    assert_eq!(
        settle_to(0, || threads_named("sx-")),
        0,
        "threads left over from an earlier test"
    );
    let runtime = Runtime::new(
        RuntimeConfig {
            cpu_threads: 7,
            io_threads: 4,
        },
        Arc::new(FakeClock::new()),
        None,
    )
    .expect("the runtime starts");
    // Nothing was asked of it: no thread of any kind named `sx-`
    let names: Vec<String> = thread_names()
        .into_iter()
        .filter(|n| n.starts_with("sx-"))
        .collect();
    assert!(
        names.is_empty(),
        "a new runtime started {} threads: {names:?}",
        names.len()
    );
    drop(runtime);
}

/// Starts a test: the threads of the pools of earlier tests are gone, so a count begins at zero.
fn quiet_start() -> MutexGuard<'static, ()> {
    let turn = serial();
    assert_eq!(
        settle_to(0, || threads_named("sx-")),
        0,
        "threads left over from an earlier test"
    );
    turn
}

/// Covers: [C4-2] a burst of 8 tasks starts exactly 8 workers (no more), with the names of the old pool, and they leave after
/// the idle time.
#[test]
fn a_burst_of_8_tasks_starts_at_most_8_workers_and_they_leave_after_idle() {
    let _turn = quiet_start();
    let pool = WorkerPool::new("sx-cpu", 8, Duration::from_millis(150)).expect("the pool");
    assert_eq!(pool.workers(), 0, "a new pool has no worker");
    // 8 tasks that wait for each other and for this test: the barrier opens only when 8 workers run at the same time
    let gate = Arc::new(Barrier::new(9));
    // One task per worker the pool may start
    for _ in 0..8 {
        let gate = Arc::clone(&gate);
        pool.spawn(Box::new(move || {
            gate.wait();
        }));
    }
    gate.wait();
    // Exactly the 8 names the old pool gave
    let mut names: Vec<String> = thread_names()
        .into_iter()
        .filter(|n| n.starts_with("sx-cpu-"))
        .collect();
    names.sort();
    let expected: Vec<String> = (0..8).map(|i| format!("sx-cpu-{i}")).collect();
    assert_eq!(names, expected);
    // Nothing more is asked: the workers wait, then end after the idle time
    assert_eq!(
        settle_to(0, || threads_named("sx-cpu-")),
        0,
        "the idle workers did not leave"
    );
    assert_eq!(pool.workers(), 0);
}

/// Covers: [C4-2] more tasks than workers queue up: no more than `max` threads exist and every task runs.
#[test]
fn a_pool_never_starts_more_than_max_workers_and_runs_every_task() {
    let _turn = quiet_start();
    let pool = WorkerPool::new("sx-io", 3, Duration::from_millis(150)).expect("the pool");
    // How many tasks run now, the most that ran at once, and how many finished
    let (running, most, done) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    );
    // 40 tasks of 5 ms: the most that run at once is what the pool allows
    for _ in 0..40 {
        let (running, most, done) = (Arc::clone(&running), Arc::clone(&most), Arc::clone(&done));
        pool.spawn(Box::new(move || {
            // This task starts: the running count goes up, and the peak follows it
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            running.fetch_sub(1, Ordering::SeqCst);
            done.fetch_add(1, Ordering::SeqCst);
        }));
    }
    assert_eq!(
        settle_to(40, || done.load(Ordering::SeqCst)),
        40,
        "a task was lost"
    );
    assert!(
        most.load(Ordering::SeqCst) <= 3,
        "{} ran at once on a pool of 3",
        most.load(Ordering::SeqCst)
    );
    assert!(threads_named("sx-io-") <= 3);
}

/// Covers: [C4-2] a worker that is waiting takes the next task; the pool does not start a second thread for it.
#[test]
fn a_task_after_a_task_reuses_the_idle_worker() {
    let _turn = quiet_start();
    let pool = WorkerPool::new("sx-cpu", 4, Duration::from_secs(5)).expect("the pool");
    // Five tasks one after the other, each finished before the next is queued
    for round in 1..=5 {
        let (tx, rx) = std::sync::mpsc::channel();
        pool.spawn(Box::new(move || {
            let _ = tx.send(());
        }));
        rx.recv_timeout(Duration::from_secs(5)).expect("the task ran");
        // The worker goes back to waiting a moment after its task answered; only then is the next task queued
        assert_eq!(
            settle_to(1, || pool.idle_workers()),
            1,
            "round {round}: the worker did not go back to waiting"
        );
        assert_eq!(pool.workers(), 1, "round {round}: a second worker started");
    }
    assert_eq!(threads_named("sx-cpu-"), 1);
}

/// Covers: [C4-3] a task queued while the last worker times out is run. A stress test: 3,000 rounds, each with a wait around the
/// idle time of 1 ms so some meet the boundary. The window where a task can be lost is a few microseconds under the pool's lock,
/// so this test did not catch the broken rule in 4 runs; the rule is tested without timing in `jobs/pool.rs`
/// (`a_worker_that_timed_out_with_a_task_waiting_runs_it_instead_of_ending`).
#[test]
fn a_task_is_never_dropped_when_the_last_worker_exits() {
    let _turn = quiet_start();
    let pool = WorkerPool::new("sx-cpu", 1, Duration::from_millis(1)).expect("the pool");
    let ran = Arc::new(AtomicUsize::new(0));
    // The wait before each task sweeps 0.95 to 1.05 ms around the idle time of 1 ms, so the worker is waking up, still idle or
    // already gone as the task arrives
    for round in 0..3000_u64 {
        let ran = Arc::clone(&ran);
        pool.spawn(Box::new(move || {
            ran.fetch_add(1, Ordering::SeqCst);
        }));
        std::thread::sleep(Duration::from_micros(950 + (round % 21) * 5));
    }
    assert_eq!(
        settle_to(3000, || ran.load(Ordering::SeqCst)),
        3000,
        "tasks were lost"
    );
}

/// Covers: [C4-4] a panic that reaches the pool is caught: the same worker runs the next task.
#[test]
fn a_panic_that_reaches_the_pool_does_not_kill_the_worker() {
    let _turn = quiet_start();
    let pool = WorkerPool::new("sx-cpu", 1, Duration::from_secs(5)).expect("the pool");
    pool.spawn(Box::new(|| panic!("a task that fails")));
    // The next task runs, on the thread the panicking one ran on
    let (tx, rx) = std::sync::mpsc::channel();
    pool.spawn(Box::new(move || {
        let _ = tx.send(std::thread::current().name().map(str::to_owned));
    }));
    let name = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the next task ran");
    assert_eq!(name.as_deref(), Some("sx-cpu-0"));
    assert_eq!(pool.workers(), 1);
}

/// Covers: [C4-2] a dropped pool still runs what it has queued, and its workers end.
#[test]
fn a_dropped_pool_runs_what_is_queued_and_its_workers_end() {
    let _turn = quiet_start();
    let pool = WorkerPool::new("sx-io", 2, Duration::from_secs(30)).expect("the pool");
    let ran = Arc::new(AtomicUsize::new(0));
    // 50 tasks, then the pool goes away before they are done
    for _ in 0..50 {
        let ran = Arc::clone(&ran);
        pool.spawn(Box::new(move || {
            std::thread::sleep(Duration::from_millis(1));
            ran.fetch_add(1, Ordering::SeqCst);
        }));
    }
    drop(pool);
    assert_eq!(
        settle_to(50, || ran.load(Ordering::SeqCst)),
        50,
        "queued tasks were dropped with the pool"
    );
    assert_eq!(
        settle_to(0, || threads_named("sx-io-")),
        0,
        "the workers of a dropped pool did not end"
    );
}

/// Covers: [C4-5] the effect worker starts with the first effect, not with the runtime.
#[test]
fn the_effect_worker_starts_with_the_first_effect() {
    let _turn = quiet_start();
    let runtime = Runtime::new(
        RuntimeConfig {
            cpu_threads: 2,
            io_threads: 2,
        },
        Arc::new(FakeClock::new()),
        None,
    )
    .expect("the runtime starts");
    assert_eq!(
        threads_named("sx-effects"),
        0,
        "the worker started with the runtime"
    );
    // A flush before any effect has nothing to wait for and starts nothing
    runtime.effects.flush();
    assert_eq!(threads_named("sx-effects"), 0, "a flush started the worker");
    runtime.effects.submit(Effect {
        name: "probe",
        run: Box::new(|_| None),
        failure: None,
    });
    runtime.effects.flush();
    assert_eq!(threads_named("sx-effects"), 1);
    assert_eq!(runtime.effects.log(), vec!["probe"]);
}
