//! A global allocator that logs every allocation of 1 MiB or more (plan v6 card P3, feature `alloc-trace`).
//!
//! Original: none. A diagnostic build only: it names the code that owns the large blocks the footprint is made of (the three
//! 14.1 MiB and the 7.9 MiB blocks of plan finding F1). Never used for a timing number: tracing costs a backtrace per big
//! allocation. Each big allocation appends one line to the file named by `SHAREX_ALLOC_TRACE_FILE`:
//! `size=<bytes> thread=<name> frames=<symbol> | <symbol> | …` (top frames first). The backtrace is captured before the line is
//! written. A thread-local guard keeps the tracer from tracing its own allocations (the backtrace, the line, the file).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

/// An allocation of this many bytes or more is logged.
pub const THRESHOLD: usize = 1024 * 1024;

/// How many frames of a backtrace one line keeps.
const MAX_FRAMES: usize = 24;

/// The file the lines go to: set by [`set_trace_file`] or read from `SHAREX_ALLOC_TRACE_FILE` on the first big allocation.
static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();

thread_local! {
    /// True while this thread is inside the tracer, so what the tracer allocates is not traced again.
    static TRACING: Cell<bool> = const { Cell::new(false) };
}

/// Names the trace file without the environment variable (a test installs the allocator in its own process); false when a
/// file was already chosen.
pub fn set_trace_file(path: PathBuf) -> bool {
    FILE.set(Some(path)).is_ok()
}

/// The trace file, if there is one.
fn trace_file() -> Option<&'static PathBuf> {
    FILE.get_or_init(|| {
        std::env::var_os("SHAREX_ALLOC_TRACE_FILE")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    })
    .as_ref()
}

/// The frames of a formatted backtrace as one line: only the lines that name a frame (`  12: symbol`), joined by ` | `.
fn one_line(backtrace: &str) -> String {
    backtrace
        .lines()
        .filter_map(|line| {
            // A frame line is a number, a colon and the symbol; the `at file:line` lines under it are not frames
            let (index, symbol) = line.trim_start().split_once(": ")?;
            index.chars().all(|c| c.is_ascii_digit()).then_some(symbol.trim())
        })
        .take(MAX_FRAMES)
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Logs an allocation of `size` bytes when it is at least [`THRESHOLD`].
fn record(size: usize) {
    // Small allocations are by far the most common: they cost one comparison
    if size < THRESHOLD {
        return;
    }
    // A thread that is already tracing (or is being torn down) is not traced again
    let entered = TRACING
        .try_with(|tracing| !tracing.replace(true))
        .unwrap_or(false);
    // Inside the tracer already: this allocation is the tracer's own
    if !entered {
        return;
    }
    // The backtrace is captured before the line is written, so the frames are those of the allocating code
    let backtrace = std::backtrace::Backtrace::force_capture();
    let current = std::thread::current();
    let name = current.name().unwrap_or("unnamed");
    // Without a trace file there is nothing to write
    if let Some(path) = trace_file()
        && let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path)
    {
        // The whole line is built first and written with one call: threads that trace together must not mix their lines
        let line = format!(
            "size={size} thread={name} frames={}\n",
            one_line(&backtrace.to_string())
        );
        // A trace must never break the app: a failed write is dropped
        let _ = file.write_all(line.as_bytes());
    }
    let _ = TRACING.try_with(|tracing| tracing.set(false));
}

/// The system allocator with a line in the trace file for every allocation of [`THRESHOLD`] bytes or more.
pub struct TracingAllocator;

impl TracingAllocator {
    /// The tracer (a `const` so it can be a `static` global allocator).
    pub const fn new() -> Self {
        Self
    }
}

impl Default for TracingAllocator {
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: every method forwards to `System` with the arguments it was given and returns what `System` returned; the tracing
// only reads the size and writes a file, and never touches the memory of the block.
unsafe impl GlobalAlloc for TracingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds the contract of `GlobalAlloc::alloc` for `layout`.
        let block = unsafe { System.alloc(layout) };
        // A failed allocation is not a block
        if !block.is_null() {
            record(layout.size());
        }
        block
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller upholds the contract of `GlobalAlloc::alloc_zeroed` for `layout`.
        let block = unsafe { System.alloc_zeroed(layout) };
        // A failed allocation is not a block
        if !block.is_null() {
            record(layout.size());
        }
        block
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller upholds the contract of `GlobalAlloc::realloc` for `ptr`, `layout` and `new_size`.
        let block = unsafe { System.realloc(ptr, layout, new_size) };
        // A grown block is logged at its new size
        if !block.is_null() {
            record(new_size);
        }
        block
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller upholds the contract of `GlobalAlloc::dealloc` for `ptr` and `layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}
