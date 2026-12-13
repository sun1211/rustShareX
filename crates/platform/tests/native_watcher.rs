//! `NativeFileWatcher` on the real OS notification API: a file that was reported as created is never reported as created
//! a second time.
//!
//! Spec: the watcher doc in `crates/platform/src/native/shell/watcher.rs` ("events are coalesced per path over a short
//! quiet window and each path is reported once") and F-WF-01 (watch folders upload a file when it is reported
//! `Created`, so a second `Created` for the same file uploads it twice). Found by the flaky contract test
//! `file_watcher_recursive_on_real_events` ("saw `Created` twice", docs/plan/v3/06 Stage A4 open point (f)). Measured
//! cause (raw `notify` events with timestamps, macOS FSEvents): the OS reports one creation as `Create(File)` +
//! `Modify(Data)`, and (1) in the first second after a watch starts it delivers that same batch a second time 10 to
//! 490 ms later (about 1 start in 100 on an idle machine, about 1 in 10 under load; a repeat inside the 120 ms quiet
//! window is coalesced, a later one is a second report), and (2) a later write to the same file arrives with the
//! creation flag again (about half of the writes). The watcher has no memory of what it already reported, so both
//! become a second `Created`.
//! Run: `cargo test -p sx-platform --features native-shell --test native_watcher`.
#![cfg(feature = "native-shell")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_platform::fs::{FileWatcher, WatchKind, WatchSpec};
use sx_platform::native::shell::watcher::NativeFileWatcher;

/// How many files are created and written again. FSEvents repeats the creation flag for the later write of a file in
/// roughly half of the batches (measured on macOS: 6 of 12 runs of one file, 4 of 6 runs of a dozen files), so one round
/// proves nothing; with this many independent rounds the defect shows in all but about one run in a thousand.
const ROUNDS: usize = 8;

/// A pause longer than the watcher's quiet window (120 ms) plus the time the OS needs to deliver: what the watcher saw
/// of the step before has been delivered when it is over.
const SETTLE: Duration = Duration::from_millis(350);

/// Watches that start at the same moment in one round, and how many rounds. Load on the OS notification service is what
/// makes it repeat a creation: measured on macOS, a round of 64 to 200 simultaneous starts repeated at least one
/// creation in about 6 of 10 rounds, while starts spread 50 to 100 ms apart never did (0 of 40 runs). Six rounds make a
/// run that shows the defect about 99 times in 100, and take six seconds.
const WATCHES: usize = 64;
const ROUNDS_OF_STARTS: usize = 6;

/// A unique folder in the OS temp folder, removed on drop.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        // The folder and everything the test wrote into it
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Covers: [F-WF-01] a file created and then written again after the quiet window is reported `Created` once and then
/// `Changed`, never `Created` twice
#[test]
fn a_file_written_again_later_is_reported_as_changed_not_created_again() {
    // 1. A folder and a watch over it that records every event with its path and kind
    let dir = Scratch(std::env::temp_dir().join(format!("sx-watch-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let seen: Arc<Mutex<Vec<(PathBuf, WatchKind)>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let _handle = NativeFileWatcher
        .watch(
            &dir.0,
            &WatchSpec::default(),
            Box::new(move |event| sink.lock().unwrap().push((event.path, event.kind))),
        )
        .unwrap();
    // 2. Each round creates a new file, waits until the creation was delivered, then writes more into the same file
    for round in 0..ROUNDS {
        let path = dir.0.join(format!("shot{round}.png"));
        std::fs::write(&path, b"x").unwrap();
        std::thread::sleep(SETTLE);
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(b"y")
            .unwrap();
        std::thread::sleep(SETTLE);
    }
    // 3. The kinds each file was reported with, in order of arrival
    let mut kinds: BTreeMap<String, Vec<WatchKind>> = BTreeMap::new();
    // One entry per reported event, keyed by the file name
    for (path, kind) in seen.lock().unwrap().iter() {
        kinds
            .entry(path.file_name().unwrap().to_string_lossy().into_owned())
            .or_default()
            .push(*kind);
    }
    // 4. Every file: created once, then changed once (the second report is the later write)
    for round in 0..ROUNDS {
        let name = format!("shot{round}.png");
        assert_eq!(
            kinds.get(&name),
            Some(&vec![WatchKind::Created, WatchKind::Changed]),
            "{name}: every file's kinds: {kinds:?}"
        );
    }
}

/// Covers: [F-WF-01] a file created right after its watch started is reported `Created` exactly once, even when the OS
/// delivers the same creation again after the quiet window
#[test]
fn a_creation_the_os_delivers_twice_is_reported_once() {
    let mut outcomes: Vec<Vec<WatchKind>> = Vec::new();
    // 1. Rounds of watches that all start at the same moment, each watch over a folder of its own
    for round in 0..ROUNDS_OF_STARTS {
        let results: Vec<Vec<WatchKind>> = std::thread::scope(|scope| {
            let runs: Vec<_> = (0..WATCHES)
                .map(|index| {
                    scope.spawn(move || {
                        let name = format!("sx-watch-{}-{round}-{index}", std::process::id());
                        let dir = Scratch(std::env::temp_dir().join(name));
                        std::fs::create_dir_all(&dir.0).unwrap();
                        let seen: Arc<Mutex<Vec<WatchKind>>> = Arc::default();
                        let sink = Arc::clone(&seen);
                        let _handle = NativeFileWatcher
                            .watch(
                                &dir.0,
                                &WatchSpec::default(),
                                Box::new(move |event| sink.lock().unwrap().push(event.kind)),
                            )
                            .unwrap();
                        // 2. The file is created and written at once, right after the watch started, as a screenshot is
                        std::fs::write(dir.0.join("shot.png"), b"x").unwrap();
                        // 3. Long enough for a repeated delivery (up to about 490 ms later) to have arrived
                        std::thread::sleep(Duration::from_millis(800));
                        // The events this watch saw are the thread's result
                        seen.lock().unwrap().clone()
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        outcomes.extend(results);
    }
    // 4. Exactly one `Created` each: no repeat, and no other event for a file that was written once
    let repeated: Vec<&Vec<WatchKind>> = outcomes
        .iter()
        .filter(|kinds| **kinds != vec![WatchKind::Created])
        .collect();
    assert!(
        repeated.is_empty(),
        "{} of {} watches reported something other than one Created: {:?}",
        repeated.len(),
        outcomes.len(),
        repeated
    );
}
