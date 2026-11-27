//! The cached Capture ▸ Window / Monitor lists on a manual clock. Ported from `$TS`
//! `apps/desktop/test/capture-targets-cache.test.ts` (rules of the 5 s and 1 s reuse, the shared running read and the
//! forgotten failure).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use sx_feature_capture::targets_cache::TargetsCache;

/// A reader of window names whose answer the test controls and a clock it moves by hand.
struct Rig {
    cache: TargetsCache<Vec<String>>,
    windows: Arc<Mutex<Vec<String>>>,
    reads: Arc<AtomicU64>,
    fail: Arc<AtomicBool>,
    time: Arc<AtomicU64>,
}

impl Rig {
    /// A cache over a list reader that counts its reads and can fail.
    fn new() -> Self {
        let windows = Arc::new(Mutex::new(vec!["A".to_owned()]));
        let (reads, fail, time) = (
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(0)),
        );
        let (w, r, f, t) = (
            Arc::clone(&windows),
            Arc::clone(&reads),
            Arc::clone(&fail),
            Arc::clone(&time),
        );
        let cache = TargetsCache::new(
            Box::new(move || {
                r.fetch_add(1, Ordering::SeqCst);
                // A failing read stands for a helper that died.
                if f.load(Ordering::SeqCst) {
                    return Err("helper exited".to_owned());
                }
                Ok(w.lock().unwrap().clone())
            }),
            Box::new(move || t.load(Ordering::SeqCst)),
        );
        Self {
            cache,
            windows,
            reads,
            fail,
            time,
        }
    }

    /// Moves the clock.
    fn advance(&self, ms: u64) {
        self.time.fetch_add(ms, Ordering::SeqCst);
    }

    /// How many times the OS was asked.
    fn reads(&self) -> u64 {
        self.reads.load(Ordering::SeqCst)
    }
}

/// Covers: [F-UI-02] [PS-03]
/// Ports: R5-10 capture-targets-cache#1
#[test]
fn rebuilds_caused_by_settings_reuse_a_read_of_the_last_5_s_the_next_one_after_that_reads_again() {
    // Three settings rebuilds at 0, 2 and 4.9 s, then one at 5.1 s.
    let rig = Rig::new();
    rig.cache.get(false).unwrap();
    rig.advance(2000);
    rig.cache.get(false).unwrap();
    rig.advance(2900);
    rig.cache.get(false).unwrap();
    // 1. One read served the three rebuilds.
    assert_eq!(rig.reads(), 1);
    rig.advance(200);
    rig.cache.get(false).unwrap();
    // 2. The cache is older than 5 s: a new read.
    assert_eq!(rig.reads(), 2);
}

/// Covers: [F-UI-02] [PS-03]
/// Ports: R5-10 capture-targets-cache#2
#[test]
fn a_fresh_request_lists_a_window_opened_a_second_before_the_menu_opens_while_a_start_up_burst_shares_one_read()
 {
    // A read at 0 ms, a window opens right after it, the menu is opened a second later.
    let rig = Rig::new();
    assert_eq!(rig.cache.get(false).unwrap(), ["A"]);
    *rig.windows.lock().unwrap() = vec!["A".to_owned(), "B".to_owned()];
    rig.advance(1000);
    // 1. A settings rebuild still shows the old list; a fresh request shows the new window (the menu reads when it opens).
    assert_eq!(rig.cache.get(false).unwrap(), ["A"]);
    assert_eq!(rig.cache.get(true).unwrap(), ["A", "B"]);
    assert_eq!(rig.reads(), 2);
    // 2. Fresh requests within a second of that read (the start-up burst) share it.
    rig.advance(600);
    rig.cache.get(true).unwrap();
    rig.cache.get(true).unwrap();
    assert_eq!(rig.reads(), 2);
    // 3. A second later the next fresh request reads again.
    rig.advance(500);
    rig.cache.get(true).unwrap();
    assert_eq!(rig.reads(), 3);
}

/// Covers: [F-UI-02] [PS-03]
/// Ports: R5-10 capture-targets-cache#3
#[test]
fn callers_that_arrive_while_a_read_is_still_running_share_it() {
    // A slow read that ends when the test lets it, and three callers on three threads.
    let (release, gate): (_, Receiver<Vec<String>>) = channel();
    let gate = Arc::new(Mutex::new(gate));
    let reads = Arc::new(AtomicU64::new(0));
    let r = Arc::clone(&reads);
    let cache = Arc::new(TargetsCache::new(
        Box::new(move || {
            r.fetch_add(1, Ordering::SeqCst);
            // Blocks until the test sends the answer.
            Ok(gate.lock().unwrap().recv().unwrap())
        }),
        // A clock that never moves keeps the running read fresh for every caller.
        Box::new(|| 0),
    ));
    let callers: Vec<_> = [false, true, false]
        .into_iter()
        .map(|fresh| {
            let cache = Arc::clone(&cache);
            std::thread::spawn(move || cache.get(fresh).unwrap())
        })
        .collect();
    release.send(vec!["X".to_owned()]).unwrap();
    // One read answered all three.
    for caller in callers {
        assert_eq!(caller.join().unwrap(), ["X"]);
    }
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

/// Covers: [F-UI-02] [PS-03]
/// Ports: R5-10 capture-targets-cache#4
#[test]
fn a_failed_read_is_not_kept_the_next_request_reads_again_instead_of_failing_for_5_s() {
    // The helper fails once, then works.
    let rig = Rig::new();
    rig.fail.store(true, Ordering::SeqCst);
    assert_eq!(rig.cache.get(false).unwrap_err(), "helper exited");
    rig.fail.store(false, Ordering::SeqCst);
    // No time passed, yet the failure did not stay in the cache.
    assert_eq!(rig.cache.get(false).unwrap(), ["A"]);
    assert_eq!(rig.reads(), 2);
}
