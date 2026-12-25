//! Gives freed memory back to the OS (plan v7 card K7-02, Linux part).
//!
//! The `malloc` of Linux keeps what was freed inside its heap for the next request and returns only the end of the heap by itself. After the
//! windows of the app are closed that was 60 MiB with 4 MiB in use. macOS and Windows return such pages themselves (the call of
//! macOS was measured to free nothing), so there the function does nothing.

/// Asks the allocator to return its free pages to the OS. A few milliseconds: call it when the app has just become idle.
pub fn give_back_free_memory() {
    // Only the C library of Linux keeps the pages, and only glibc has the call (musl has no such heap)
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: `malloc_trim` takes a number, may be called from any thread at any time, and touches free memory only
        unsafe { libc::malloc_trim(0) };
    }
}

/// Sets up the C library so that freed memory can go back to the OS. Call it first in `main`, before a thread is started.
///
/// The blocks of the Rust code have [`super::large::LargeAllocator`]; the pictures of the C++ libraries come from `malloc`. glibc maps
/// such a block too, but each one that is freed raises its limit up to 32 MiB; from then on a 4K picture lies in the heap of
/// the thread that made it, and nothing returns the end of that heap. A limit that was set is never raised, so each big block keeps a
/// mapping of its own.
///
/// The small blocks lie in one heap per thread (up to eight per core); after 50 openings of the window the pages that some block still
/// uses, spread over all of them, were 3.5 MiB more than after two. With two heaps they are 1.7 MiB (limit: 2, plan v7 RQ-05).
pub fn set_up_the_c_library() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: `mallopt` takes two numbers; the threshold is far below the largest one glibc accepts
        unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, super::large::THRESHOLD as libc::c_int) };
        // SAFETY: as above; two heaps, so that a thread that waits for one can take the other
        unsafe { libc::mallopt(libc::M_ARENA_MAX, 2) };
    }
}
