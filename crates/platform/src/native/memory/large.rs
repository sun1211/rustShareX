//! `LargeAllocator`: blocks of 1 MiB or more come from `mmap` and go back with `munmap` (plan v6 card L4).
//!
//! Original: none. The system allocator keeps a freed big block resident for a while, so the footprint of a capture or an
//! editor session stays high after the pixels are gone (`Malloc Large (empty)` in `vmmap`, plan finding F1). A block of its
//! own `mmap` is returned to the OS by `munmap` at the call, which makes the footprint after a session deterministic. Smaller
//! requests, and the ones aligned beyond a page, stay with `System`. Installed as the global allocator of the app.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr;

/// A request of this many bytes or more is mapped (1 MiB).
pub const THRESHOLD: usize = 1 << 20;

/// The largest alignment `mmap` promises: a page is at least 4 KiB, and the pointer it returns is page aligned.
const MAX_MAPPED_ALIGN: usize = 4096;

/// A global allocator that maps the big blocks and leaves the rest to `System`.
#[derive(Debug, Default, Clone, Copy)]
pub struct LargeAllocator;

/// True when `layout` is served by `mmap`: big enough, and not aligned beyond what a mapping gives.
fn is_mapped(layout: Layout) -> bool {
    layout.size() >= THRESHOLD && layout.align() <= MAX_MAPPED_ALIGN
}

/// A fresh anonymous mapping of `len` bytes (zero-filled by the OS); null when the OS refuses.
fn map(len: usize) -> *mut u8 {
    // SAFETY: a null hint, a non-zero length, no file descriptor: the arguments of an anonymous private mapping.
    let mapped = unsafe {
        libc::mmap(
            ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_ANON | libc::MAP_PRIVATE,
            -1,
            0,
        )
    };
    // A failed mapping is reported to the caller as the null pointer the `GlobalAlloc` contract asks for
    if mapped == libc::MAP_FAILED {
        ptr::null_mut()
    } else {
        mapped.cast()
    }
}

// Each method is `#[inline(never)]`: with link-time inlining the body of the allocator would be copied into every one of the
// allocation sites of the program (the first build of this card was 1.9 MB larger), where one call is enough.
// SAFETY: a mapped block is a private mapping of exactly the requested length, page aligned (so aligned for every layout
// `is_mapped` accepts), valid until the `munmap` of `dealloc`; any other request is handed to `System` with the caller's own
// layout. `is_mapped` depends only on the layout, so `dealloc` and `realloc` classify a block as `alloc` did.
unsafe impl GlobalAlloc for LargeAllocator {
    #[inline(never)]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // Big blocks get their own mapping
        if is_mapped(layout) {
            return map(layout.size());
        }
        // SAFETY: the layout is the caller's
        unsafe { System.alloc(layout) }
    }

    #[inline(never)]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // A fresh mapping is already zero: no memset, and the pages stay untouched until they are used
        if is_mapped(layout) {
            return map(layout.size());
        }
        // SAFETY: the layout is the caller's
        unsafe { System.alloc_zeroed(layout) }
    }

    #[inline(never)]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // A mapped block goes back to the OS now
        if is_mapped(layout) {
            // SAFETY: `ptr` and `layout.size()` are the address and length `map` returned and was asked for
            unsafe { libc::munmap(ptr.cast(), layout.size()) };
            // A mapped block is not `System`'s: nothing else to free
            return;
        }
        // SAFETY: the pair is the caller's, from `System`
        unsafe { System.dealloc(ptr, layout) }
    }

    #[inline(never)]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller guarantees `new_size`, rounded up to the alignment, does not overflow `isize`
        let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        // Both sides small: `System` resizes in place where it can
        if !is_mapped(layout) && !is_mapped(new_layout) {
            // SAFETY: the pair is the caller's, from `System`
            return unsafe { System.realloc(ptr, layout, new_size) };
        }
        #[cfg(target_os = "linux")]
        // Both sides mapped: the kernel moves the pages, no byte is copied (only Linux has `mremap`)
        if is_mapped(layout) && is_mapped(new_layout) {
            // SAFETY: `ptr` and `layout.size()` are the address and length of a mapping `map` made; the caller gives up `ptr`
            let moved = unsafe { libc::mremap(ptr.cast(), layout.size(), new_size, libc::MREMAP_MAYMOVE) };
            // A refused move leaves the old block as it was, as `realloc` must
            return if moved == libc::MAP_FAILED {
                ptr::null_mut()
            } else {
                moved.cast()
            };
        }
        // One side is mapped, or both where there is no `mremap`: a new block, the bytes that fit, then the old block goes
        // SAFETY: `new_layout` is valid and non-zero
        let moved = unsafe { self.alloc(new_layout) };
        // A failed allocation leaves the old block as it was, as `realloc` must
        if !moved.is_null() {
            // SAFETY: both blocks are valid for the shorter length and do not overlap; the old one is freed once
            unsafe {
                ptr::copy_nonoverlapping(ptr, moved, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
        }
        moved
    }
}
