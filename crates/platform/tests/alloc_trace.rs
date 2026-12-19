//! The allocation tracer logs one line for every allocation of 1 MiB or more and none for a smaller one.
//!
//! Spec: plan v6 card P3 ("a `GlobalAlloc` wrapper over `System` that, for every allocation ≥ 1 MiB, appends `size, thread
//! name, backtrace` to `SHAREX_ALLOC_TRACE_FILE`"). The tracer is installed as this test binary's allocator. Each test reads
//! the lines of its own thread (a test thread is named after the test), so the two tests can run side by side.
//! Run: `cargo test -p sx-platform --features alloc-trace --test alloc_trace`.
#![cfg(feature = "alloc-trace")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::OnceLock;
use sx_platform::native::memory::trace::{THRESHOLD, TracingAllocator, set_trace_file};

#[global_allocator]
static ALLOCATOR: TracingAllocator = TracingAllocator::new();

/// The trace file of this test process, set once before the first big allocation of a test.
fn trace_file() -> &'static PathBuf {
    static FILE: OnceLock<PathBuf> = OnceLock::new();
    // The first test to need the file creates its name; the others read it
    FILE.get_or_init(|| {
        let path = std::env::temp_dir().join(format!("sx-alloc-trace-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        assert!(set_trace_file(path.clone()), "the trace file was already set");
        path
    })
}

/// The lines the tracer wrote for allocations made on the thread called `thread`.
fn lines_of(thread: &str) -> Vec<String> {
    std::fs::read_to_string(trace_file())
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains(&format!("thread={thread} ")))
        .map(str::to_owned)
        .collect()
}

/// Covers: [P3] a 3 MiB allocation is logged once, with its size and a backtrace
#[test]
fn logs_one_line_for_a_3_mib_allocation() {
    trace_file();
    const SIZE: usize = 3 * 1024 * 1024;
    // The block lives until it is dropped here; `black_box` keeps the compiler from removing the pair
    drop(std::hint::black_box(Vec::<u8>::with_capacity(SIZE)));
    let lines = lines_of("logs_one_line_for_a_3_mib_allocation");
    let big: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains(&format!("size={SIZE} ")))
        .collect();
    assert_eq!(big.len(), 1, "lines of this thread: {lines:?}");
    // The line carries the backtrace field
    assert!(big[0].contains("frames="), "{}", big[0]);
}

/// Covers: [P3] an allocation below 1 MiB is not logged (a 2 MiB one on the same thread proves the tracer is on)
#[test]
fn ignores_a_900_kib_allocation() {
    trace_file();
    drop(std::hint::black_box(Vec::<u8>::with_capacity(2 * 1024 * 1024)));
    drop(std::hint::black_box(Vec::<u8>::with_capacity(900 * 1024)));
    let lines = lines_of("ignores_a_900_kib_allocation");
    // The 2 MiB block is there, the 900 KiB one is not
    assert!(lines.iter().any(|l| l.contains("size=2097152 ")), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("size=921600 ")), "{lines:?}");
    const { assert!(900 * 1024 < THRESHOLD) };
}
