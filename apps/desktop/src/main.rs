//! The `sharex-desktop` binary: runs the app and exits with its code.

/// The diagnostic build (`--features alloc-trace`) logs every allocation of 1 MiB or more to `SHAREX_ALLOC_TRACE_FILE` (plan v6
/// card P3). A shipped build never has the feature.
#[cfg(feature = "alloc-trace")]
#[global_allocator]
static ALLOCATOR: sx_platform::native::memory::trace::TracingAllocator =
    sx_platform::native::memory::trace::TracingAllocator::new();

/// The large-block allocator (plan v6 card L4): blocks of 1 MiB or more are mapped and go back to the OS at the free, so the
/// footprint after a capture or an editor session is the same from run to run. The diagnostic build has its tracer instead.
#[cfg(all(target_os = "macos", not(feature = "alloc-trace")))]
#[global_allocator]
static ALLOCATOR: sx_platform::native::memory::large::LargeAllocator =
    sx_platform::native::memory::large::LargeAllocator;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(sharex_desktop::run(&args));
}
