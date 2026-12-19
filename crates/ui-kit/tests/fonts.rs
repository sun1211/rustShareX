//! The system UI font is mapped, not copied to the heap (plan v6 card L6).
//!
//! Spec: "the 7,872,432-byte `SFNS.ttf` is mapped, not copied; allocated bytes during `definitions_for_app(&mapper)` are
//! under 1 MiB (red before the card: 7.9 MB)". The test binary counts the bytes each thread allocates, so the figure is the
//! call's own. Only macOS has the file; elsewhere the case is not built.
//! Run: `cargo test -p sx-ui-kit --test fonts`.
#![cfg(target_os = "macos")]
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use sx_platform::native::memory::map::NativeFileMapper;
use sx_ui_kit::fonts::definitions_for_app;

thread_local! {
    /// Bytes this thread has asked the allocator for (a constant initializer: touching it never allocates).
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

/// `System` that adds every request to the counter of the calling thread.
struct Counting;

// SAFETY: every call is forwarded unchanged to `System`, which upholds the `GlobalAlloc` contract; the counter is a plain
// thread-local integer and takes no lock and makes no allocation.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.with(|n| n.set(n.get() + layout.size()));
        // SAFETY: the caller's layout is passed through as it came
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.with(|n| n.set(n.get() + layout.size()));
        // SAFETY: the caller's layout is passed through as it came
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATED.with(|n| n.set(n.get() + new_size));
        // SAFETY: `ptr` and `layout` are the pair the caller got from this allocator
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Covers: [F-FONTS] the system face (SF Pro, 7.9 MB) goes to egui as a mapping of the file, not as a copy on the heap.
#[test]
fn the_system_font_is_not_copied_to_the_heap() {
    let before = ALLOCATED.with(Cell::get);
    let defs = definitions_for_app(&NativeFileMapper);
    let allocated = ALLOCATED.with(Cell::get) - before;
    // The system face is the one in use (the bundled Inter is smaller), so the figure is about the 7.9 MB file
    assert!(
        defs.font_data["sx-ui-w400"].bytes().len() > 5_000_000,
        "the system face is not in the definitions"
    );
    // The file is a mapping: what the call allocates is the registry, far under one MiB
    assert!(
        allocated < 1 << 20,
        "definitions_for_app allocated {allocated} bytes (the font is 7,872,432)"
    );
}
