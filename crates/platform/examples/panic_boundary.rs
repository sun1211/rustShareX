//! The boundary of plan v6 card Z2 (d) in miniature: a Rust callback that panics while C code is calling it.
//!
//! `qsort` stands for CoreGraphics and its event tap: it calls back into Rust, and the callback catches a panic before it can
//! unwind into the C frames, as `native/macos/hooks.rs` `on_event` does. Built as usual the program prints `survived` and exits
//! with 0. Built with `-C panic=abort` the panic ends the process on the spot (SIGABRT), before the catch can run: that is why
//! the card measures `panic = "abort"` and does not adopt it (decision D3: the 12 `catch_unwind` guards of the app keep a
//! panic from ending a capture in the middle of the pipeline).
//! Run: `cargo run --example panic_boundary -p sx-platform`, and the same with `RUSTFLAGS="-C panic=abort"`.
#![allow(clippy::print_stdout)] // the example reports its outcome on the terminal

#[cfg(unix)]
use std::ffi::{c_int, c_void};
#[cfg(unix)]
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The comparison function of `qsort`: it fails on purpose and catches its own failure.
#[cfg(unix)]
extern "C" fn compare(left: *const c_void, _right: *const c_void) -> c_int {
    // The panic must stay inside the callback
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        // A comparison that always fails
        assert!(left.is_null(), "a callback that fails");
        0
    }));
    outcome.unwrap_or(0)
}

#[cfg(unix)]
fn main() {
    let mut data = [3_u8, 1, 2];
    // SAFETY: `data` is a valid array of 3 one-byte elements and `compare` has the signature `qsort` calls
    unsafe { libc::qsort(data.as_mut_ptr().cast(), data.len(), 1, Some(compare)) };
    println!("survived");
}

/// Windows has no C callback of this kind in the app.
#[cfg(not(unix))]
fn main() {}
