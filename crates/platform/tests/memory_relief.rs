//! Freed memory goes back to the OS (plan v7 card K7-02, Linux part).
//!
//! Spec: "after an editor or capture session, footprint returns". The C library of Linux keeps freed blocks that lie below one that is
//! still in use. The footprint is the kernel's own sum of the pages of this process that belong to no file (`/proc/self/smaps_rollup`).
//! Run: `cargo test -p sx-platform --test memory_relief`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]
#![allow(clippy::unwrap_used)]

use std::hint::black_box;
use std::sync::{Mutex, PoisonError};
use sx_platform::native::memory::relief::{give_back_free_memory, set_up_the_c_library};

/// Held by every case: another case's blocks would move the footprint.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The pages of this process that belong to no file, in KiB.
fn footprint_kib() -> usize {
    let text = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    // `Pss_Anon:     51234 kB`
    text.lines()
        .find_map(|line| line.strip_prefix("Pss_Anon:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|number| number.parse().ok())
        .unwrap()
}

/// Covers: [K7-02] 40 MiB of small blocks that were freed below a block still in use leave the footprint with the call, and only then.
#[test]
fn freed_blocks_below_a_used_one_go_back() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let base = footprint_kib();
    // Blocks far below the size that gets a mapping of its own, each written so that it is resident
    let blocks: Vec<Vec<u8>> = (0..5120).map(|i| vec![(i % 251) as u8 + 1; 8 * 1024]).collect();
    // The last block pins the end of the heap, as a long-lived object does
    let pin = black_box(vec![1_u8; 8 * 1024]);
    let held = footprint_kib();
    assert!(
        held >= base + 36 * 1024,
        "the blocks are not resident: {base} -> {held}"
    );
    drop(blocks);
    let freed = footprint_kib();
    // Without this the fall below would prove nothing: the library keeps the pages
    assert!(
        freed >= base + 30 * 1024,
        "the pages went back by themselves: {held} -> {freed}"
    );
    give_back_free_memory();
    let after = footprint_kib();
    assert!(
        after <= base + 4 * 1024,
        "still {after} KiB after the call (base {base}, freed {freed})"
    );
    drop(pin);
}

/// Covers: [K7-02] a worker thread that makes and frees 4K pictures leaves none of them in the footprint. The pictures come from `malloc`
/// (this test has the standard allocator), as those of the C++ libraries of the app do.
#[test]
fn freed_pictures_of_a_worker_thread_go_back() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    set_up_the_c_library();
    let base = footprint_kib();
    let (done, wait) = std::sync::mpsc::channel();
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    // The thread lives on, as the workers of a pool do
    let worker = std::thread::spawn(move || {
        // The first picture that is freed is what raises the limit; the later ones are the ones that would stay
        for _ in 0..3 {
            let picture = vec![7_u8; 3840 * 2160 * 4];
            // Without this the fall below would prove nothing
            assert!(footprint_kib() >= base + 30 * 1024, "the picture is not resident");
            drop(black_box(picture));
        }
        done.send(()).unwrap();
        let _ = stopped.recv();
    });
    wait.recv().unwrap();
    let after = footprint_kib();
    drop(stop);
    worker.join().unwrap();
    assert!(
        after <= base + 4 * 1024,
        "{after} KiB after the pictures were freed (base {base})"
    );
}
