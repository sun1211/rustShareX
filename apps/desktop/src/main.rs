//! The `sharex-desktop` binary: runs the app and exits with its code.
// Windows: a release build is a window program, so no console opens with it (a debug build keeps the console for developers)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

/// The diagnostic build (`--features alloc-trace`) logs every allocation of 1 MiB or more to `SHAREX_ALLOC_TRACE_FILE` (plan v6
/// card P3). A shipped build never has the feature.
#[cfg(feature = "alloc-trace")]
#[global_allocator]
static ALLOCATOR: sx_platform::native::memory::trace::TracingAllocator =
    sx_platform::native::memory::trace::TracingAllocator::new();

/// The large-block allocator (plan v6 card L4): blocks of 1 MiB or more are mapped and go back to the OS at the free, so the
/// footprint after a capture or an editor session is the same from run to run. Linux needs it as macOS does: its `malloc` keeps freed
/// blocks of up to 32 MiB. The diagnostic build has its tracer instead.
#[cfg(all(any(target_os = "macos", target_os = "linux"), not(feature = "alloc-trace")))]
#[global_allocator]
static ALLOCATOR: sx_platform::native::memory::large::LargeAllocator =
    sx_platform::native::memory::large::LargeAllocator;

fn main() {
    // Before any library asks for memory: the limit counts for the blocks that are made after it
    sx_platform::native::memory::relief::set_up_the_c_library();
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(sharex_desktop::run(&args));
}
