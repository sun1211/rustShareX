//! The watch-folder rules: duplicate events and the "file is ready" check (flow 13, `$TS watch.ts`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::{Cell, RefCell};
use std::path::Path;
use sx_feature_watch_folders::rules::{DUPLICATE_EVENT_MS, DuplicateFilter, Readiness, wait_until_ready};

/// Covers: [F-WF-03] [FS-13-03]
#[test]
fn the_same_path_within_one_second_is_one_event_and_every_duplicate_restarts_the_window() {
    // Scenario: fake clock stepping
    let mut filter = DuplicateFilter::default();
    let a = Path::new("/a");
    assert!(!filter.is_duplicate(a, 0));
    // 600 ms later: still inside the window, which restarts
    assert!(filter.is_duplicate(a, 600));
    assert!(filter.is_duplicate(a, 1200));
    // Another path is fresh
    assert!(!filter.is_duplicate(Path::new("/b"), 1200));
    // A full window after the last duplicate the path is fresh again
    assert!(!filter.is_duplicate(a, 1200 + DUPLICATE_EVENT_MS));
}

/// A clock that advances when a delay is waited; sizes and locks come from scripts indexed by the call number.
struct Script<'a> {
    now: Cell<u64>,
    call: Cell<usize>,
    checks: RefCell<Vec<u64>>,
    sizes: Vec<Box<dyn Fn() -> u64 + 'a>>,
    locks: Vec<Box<dyn Fn() -> bool + 'a>>,
}

impl Readiness for Script<'_> {
    fn now_ms(&self) -> u64 {
        self.now.get()
    }
    fn delay(&self, ms: u64) {
        self.now.set(self.now.get() + ms);
    }
    fn is_locked(&self, _: &Path) -> bool {
        // The last script entry repeats; no script means never locked
        self.locks
            .get(self.call.get().min(self.locks.len().saturating_sub(1)))
            .is_some_and(|f| f())
    }
    fn size_of(&self, _: &Path) -> u64 {
        self.checks.borrow_mut().push(self.now.get());
        let size = (self.sizes[self.call.get().min(self.sizes.len() - 1)])();
        self.call.set(self.call.get() + 1);
        size
    }
}

fn script<'a>(sizes: Vec<Box<dyn Fn() -> u64 + 'a>>, locks: Vec<Box<dyn Fn() -> bool + 'a>>) -> Script<'a> {
    Script {
        now: Cell::new(0),
        call: Cell::new(0),
        checks: RefCell::new(Vec::new()),
        sizes,
        locks,
    }
}

/// Covers: [F-WF-03] [FS-13-02]
#[test]
fn a_stable_file_is_ready_one_second_after_the_event_plus_four_more_reads_250_ms_apart() {
    // Constant size: reads at 1000 (first), 1250, 1500, 1750, 2000 -> ready at the fifth read
    let s = script(vec![Box::new(|| 100)], vec![]);
    assert!(wait_until_ready(Path::new("/f"), &s));
    assert_eq!(*s.checks.borrow(), vec![1000, 1250, 1500, 1750, 2000]);
}

/// Covers: [F-WF-03] [FS-13-02]
#[test]
fn an_empty_file_never_counts_a_growing_file_restarts_and_a_locked_file_resets() {
    // Zero size for 3 reads, then 50: the stable reads only start counting once the size is non-zero
    let zero = script(
        vec![Box::new(|| 0), Box::new(|| 0), Box::new(|| 0), Box::new(|| 50)],
        vec![],
    );
    assert!(wait_until_ready(Path::new("/f"), &zero));
    assert_eq!(
        *zero.checks.borrow(),
        vec![1000, 1250, 1500, 1750, 2000, 2250, 2500, 2750]
    );
    // A file that keeps growing is never ready
    let size = Cell::new(10);
    let grow = script(
        vec![Box::new(|| {
            size.set(size.get() + 10);
            size.get()
        })],
        vec![],
    );
    assert!(!wait_until_ready(Path::new("/f"), &grow));
    // A lock at the third check skips that size read and forgets the previous size: six reads in all
    let locked = Cell::new(0);
    let once = script(
        vec![Box::new(|| 7)],
        vec![Box::new(|| {
            locked.set(locked.get() + 1);
            locked.get() == 3
        })],
    );
    assert!(wait_until_ready(Path::new("/f"), &once));
    assert_eq!(once.checks.borrow().len(), 6);
}

/// Covers: [F-WF-03] [FS-13-02]
#[test]
fn the_check_gives_up_five_seconds_after_the_first_read() {
    // A growing file is abandoned: reads at 1000, 1250 ... until 6000
    let size = Cell::new(1);
    let s = script(
        vec![Box::new(|| {
            size.set(size.get() + 1);
            size.get()
        })],
        vec![],
    );
    assert!(!wait_until_ready(Path::new("/f"), &s));
    let checks = s.checks.borrow();
    assert_eq!(
        (checks[0], *checks.last().unwrap(), checks.len()),
        (1000, 6000, 21)
    );
}
