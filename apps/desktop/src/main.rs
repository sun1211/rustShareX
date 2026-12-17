//! The `sharex-desktop` binary: runs the app and exits with its code.

/// The diagnostic build (`--features alloc-trace`) logs every allocation of 1 MiB or more to `SHAREX_ALLOC_TRACE_FILE` (plan v6
/// card P3). A shipped build never has the feature.
#[cfg(feature = "alloc-trace")]
#[global_allocator]
static ALLOCATOR: sx_platform::native::memory::trace::TracingAllocator =
    sx_platform::native::memory::trace::TracingAllocator::new();

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(sharex_desktop::run(&args));
}
