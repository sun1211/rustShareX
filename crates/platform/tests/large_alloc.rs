//! The large-block allocator returns big blocks to the OS at once (plan v6 card L4).
//!
//! Spec: "a `GlobalAlloc` over `System`: requests of 1 MiB or more with an alignment up to the page size go to `mmap` /
//! `munmap`; `realloc` between the two classes allocates, copies, frees; everything else is `System`". The allocator is
//! installed as this test binary's allocator and the footprint is read with `proc_pid_rusage` (the number `footprint -p`
//! prints) on macOS and from `/proc/self/smaps_rollup` on Linux. The cases share one process, so each takes a lock: another case's blocks would move the footprint.
//! Run: `cargo test -p sx-platform --test large_alloc`.
#![cfg(any(target_os = "macos", target_os = "linux"))]
#![allow(unsafe_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::alloc::{GlobalAlloc, Layout};
#[cfg(target_os = "macos")]
use std::ffi::c_void;
use std::hint::black_box;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use sx_platform::native::memory::large::LargeAllocator;

#[global_allocator]
static ALLOCATOR: LargeAllocator = LargeAllocator;

/// One MiB.
const MIB: usize = 1 << 20;

/// Held by every case, so that only one of them moves the footprint at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// `rusage_info_v2` of `<libproc.h>`: every field is a `u64` after the 16-byte uuid.
#[cfg(target_os = "macos")]
#[repr(C)]
#[derive(Default)]
struct RusageInfoV2 {
    uuid: [u8; 16],
    user_time: u64,
    system_time: u64,
    pkg_idle_wkups: u64,
    interrupt_wkups: u64,
    pageins: u64,
    wired_size: u64,
    resident_size: u64,
    phys_footprint: u64,
    rest: [u64; 10],
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    /// `<libproc.h>`: resource usage of a process in the flavour asked.
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut c_void) -> i32;
}

/// The footprint of this process in bytes: the pages that belong to no file.
#[cfg(target_os = "linux")]
fn footprint() -> usize {
    let text = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap();
    // `Pss_Anon:     51234 kB`
    let kib: usize = text
        .lines()
        .find_map(|line| line.strip_prefix("Pss_Anon:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|number| number.parse().ok())
        .unwrap();
    kib * 1024
}

/// The footprint of this process in bytes (`phys_footprint`, flavour 2).
#[cfg(target_os = "macos")]
fn footprint() -> usize {
    let mut usage = RusageInfoV2::default();
    // SAFETY: `usage` is a `repr(C)` buffer as large as `rusage_info_v2`, which is what flavour 2 writes.
    let status = unsafe {
        proc_pid_rusage(
            std::process::id() as i32,
            2,
            (&mut usage as *mut RusageInfoV2).cast(),
        )
    };
    assert_eq!(status, 0, "proc_pid_rusage failed");
    usize::try_from(usage.phys_footprint).unwrap()
}

/// Writes one byte to every page of `bytes`, so each page is resident.
fn touch(bytes: &mut [u8]) {
    // A page is at least 4 KiB; writing every 4 KiB reaches each one
    for page in bytes.chunks_mut(4096) {
        page[0] = 1;
    }
    black_box(&bytes[0]);
}

/// Covers: [L4-1] a 64 MiB block that was touched and dropped leaves the footprint at once.
#[test]
fn a_64_mib_block_is_returned_at_once() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let base = footprint();
    let mut block = vec![0_u8; 64 * MIB];
    touch(&mut block);
    let held = footprint();
    // The touched pages count: without this the fall below would prove nothing
    assert!(
        held >= base + 56 * MIB,
        "the block is not in the footprint: {base} -> {held}"
    );
    drop(block);
    // Within 200 ms the footprint is back down by at least 56 MiB
    let deadline = Instant::now() + Duration::from_millis(200);
    let mut after = footprint();
    // Polls every 5 ms, never past the deadline
    while after + 56 * MIB > held && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
        after = footprint();
    }
    assert!(
        after + 56 * MIB <= held,
        "the footprint stayed {after} after the drop (held {held}, base {base})"
    );
}

/// Covers: [L4-2] growing across the 1 MiB threshold and shrinking back keeps every byte.
#[test]
fn realloc_keeps_the_bytes_across_the_threshold() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let mut data: Vec<u8> = (0..MIB / 2).map(|i| (i % 251) as u8).collect();
    // Up to 8 MiB (small to large), then down to 512 KiB (large to small), comparing the bytes after each move
    for target in [8 * MIB, MIB / 2] {
        let kept = data.len().min(target);
        let before: Vec<u8> = data[..kept].to_vec();
        data.resize(target, 7);
        data.shrink_to_fit();
        assert_eq!(
            &data[..kept],
            &before[..],
            "the bytes changed when the block moved to {target}"
        );
    }
}

/// Covers: [L4-2] (PLAN-001 R6) a mapped block that grows and shrinks but stays mapped keeps every byte.
#[test]
fn realloc_keeps_the_bytes_of_a_mapped_block() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let mut data: Vec<u8> = (0..2 * MIB).map(|i| (i % 251) as u8).collect();
    // Up to a length that ends inside a page, then down; both sizes are above the threshold of 1 MiB
    for target in [16 * MIB + 123, 3 * MIB] {
        let kept = data.len().min(target);
        let before: Vec<u8> = data[..kept].to_vec();
        data.resize(target, 7);
        data.shrink_to_fit();
        assert_eq!(data.capacity(), target);
        assert_eq!(
            &data[..kept],
            &before[..],
            "the bytes changed when the block moved to {target}"
        );
    }
}

/// Minor page faults of this process: `minflt`, field 10 of `/proc/self/stat`.
#[cfg(target_os = "linux")]
fn minor_faults() -> u64 {
    let text = std::fs::read_to_string("/proc/self/stat").unwrap();
    // The name in field 2 may hold spaces: count from behind its `)`, where field 3 is the first word
    let (_, rest) = text.rsplit_once(')').unwrap();
    rest.split_whitespace().nth(7).unwrap().parse().unwrap()
}

/// Covers: [L4-2] (PLAN-001 R6) the kernel moves the pages of a big block that grows, nothing is copied.
#[cfg(target_os = "linux")]
#[test]
fn a_mapped_block_grows_without_a_copy() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let len = 64 * MIB + 123;
    let mut block = vec![1_u8; len];
    let before = minor_faults();
    // To twice its size
    block.reserve_exact(len);
    let faults = minor_faults() - before;
    // A copy touches every new page: 64 MiB are 16,384 pages of 4 KiB
    assert!(faults < 1_000, "growing caused {faults} page faults");
    assert_eq!((block[0], block[len - 1]), (1, 1));
}

/// Covers: [L4-3] a request aligned beyond the page size is not mapped (mmap cannot promise it) and still works.
#[test]
fn a_64_kib_aligned_request_still_works() {
    let _lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let layout = Layout::from_size_align(2 * MIB, 64 * 1024).unwrap();
    let mut spacers = Vec::new();
    let mut blocks = Vec::new();
    // Each mapping of 1 MiB + 16 KiB moves the next mapping's address by 16 KiB, so a block that was mapped anyway would
    // fall off its 64 KiB boundary within four rounds; one that went to `System` never does
    for round in 0..4 {
        spacers.push(vec![0_u8; MIB + 16 * 1024]);
        // SAFETY: the layout has a non-zero size; the pointer is checked, written inside its size, and freed below with the same layout.
        let ptr = unsafe { ALLOCATOR.alloc(layout) };
        assert!(!ptr.is_null(), "the allocation of round {round} failed");
        assert_eq!(
            ptr as usize % (64 * 1024),
            0,
            "round {round}: the block is not aligned to 64 KiB"
        );
        // SAFETY: `ptr` is valid for `2 * MIB` bytes
        unsafe {
            ptr.write(9);
            ptr.add(2 * MIB - 1).write(9);
        }
        blocks.push(ptr);
    }
    // Every block is freed once
    for ptr in blocks {
        // SAFETY: the pointer came from `ALLOCATOR.alloc(layout)` above and is freed here with the same layout
        unsafe { ALLOCATOR.dealloc(ptr, layout) };
    }
}
