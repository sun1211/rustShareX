//! The hash host: a session on a worker thread, so a long file never blocks the window.
//! Ported from: `$TS apps/desktop/src/main/hash-checker-host.ts` behaviour (state pushes, check, stop).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sx_feature_tools_data::hash::host::HashHost;
use sx_tools_data::hash::{HashCheckSession, HashFile, HashFileSource, HashStatusKey, HashType};

/// The test side of the gate: signals the read reached it, then waits to be released.
type Gate = (Sender<()>, Arc<Mutex<Receiver<()>>>);

/// A file of fixed chunks; an optional gate holds the read after the first chunk until the test lets it go.
struct Chunks {
    chunks: Vec<Vec<u8>>,
    at: usize,
    gate: Option<Gate>,
}

impl HashFile for Chunks {
    fn size(&self) -> u64 {
        self.chunks.iter().map(|c| c.len() as u64).sum()
    }
    fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, String> {
        // The gate holds the read between the first and the second chunk
        if let (1, Some((reached, release))) = (self.at, &self.gate) {
            reached.send(()).unwrap();
            release.lock().unwrap().recv().unwrap();
        }
        let chunk = self.chunks.get(self.at).cloned();
        self.at += 1;
        Ok(chunk)
    }
}

/// Files by path; `/slow` is gated.
struct Files {
    data: HashMap<String, Vec<Vec<u8>>>,
    reached: Sender<()>,
    release: Arc<Mutex<Receiver<()>>>,
}

impl HashFileSource for Files {
    fn open(&self, path: &str) -> Option<Box<dyn HashFile>> {
        let chunks = self.data.get(path)?.clone();
        let gate = (path == "/slow").then(|| (self.reached.clone(), self.release.clone()));
        Some(Box::new(Chunks { chunks, at: 0, gate }))
    }
}

struct Rig {
    host: HashHost,
    reached: Receiver<()>,
    release: Sender<()>,
}

fn rig() -> Rig {
    // The steps below run in order in `rig`
    let (reached_tx, reached) = channel();
    let (release, release_rx) = channel();
    let release_rx = Arc::new(Mutex::new(release_rx));
    let host = HashHost::new(
        Arc::new(move |path: &str| {
            let mut data = HashMap::new();
            data.insert("/abc".to_owned(), vec![b"abc".to_vec()]);
            data.insert("/abc2".to_owned(), vec![b"a".to_vec(), b"bc".to_vec()]);
            data.insert("/other".to_owned(), vec![b"xyz".to_vec()]);
            data.insert("/slow".to_owned(), vec![vec![1; 4], vec![2; 4], vec![3; 4]]);
            let files = Files {
                data,
                reached: reached_tx.clone(),
                release: release_rx.clone(),
            };
            HashCheckSession::new(Box::new(files), Box::new(|| 0), path)
        }),
        "",
    );
    Rig {
        host,
        reached,
        release,
    }
}

/// Waits until `done` holds for the state, or fails after a few seconds.
fn wait_for(host: &HashHost, done: impl Fn(&sx_tools_data::hash::HashCheckState) -> bool) {
    let start = Instant::now();
    // The worker publishes asynchronously; poll the shared state
    while !done(&host.state()) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "state never reached: {:?}",
            host.state()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Covers: [F-T-05]
#[test]
fn checks_a_file_on_the_worker_and_publishes_the_upper_case_hash() {
    // Scenario: SHA-256 of "abc" (the NIST vector), then MD5 of the same file
    let r = rig();
    r.host.set_first_file("/abc");
    r.host.check();
    wait_for(&r.host, |s| {
        !s.is_working
            && s.status
                .as_ref()
                .is_some_and(|x| x.key == HashStatusKey::HashComplete)
    });
    let state = r.host.state();
    assert_eq!(
        state.result_hash,
        "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
    );
    assert_eq!(state.progress, 100.0);
    r.host.set_algorithm(HashType::Md5);
    r.host.check();
    wait_for(&r.host, |s| !s.is_working && s.result_hash.len() == 32);
    assert_eq!(r.host.state().result_hash, "900150983CD24FB0D6963F7D28E17F72");
}

/// Covers: [F-T-05]
#[test]
fn compares_two_files_and_says_match_or_differ() {
    // Scenario: the same bytes in other chunks match; other bytes differ
    let r = rig();
    r.host.set_first_file("/abc");
    r.host.set_compare_two_files(true);
    r.host.set_second_file("/abc2");
    r.host.check();
    wait_for(&r.host, |s| {
        !s.is_working
            && s.status
                .as_ref()
                .is_some_and(|x| x.key == HashStatusKey::FilesMatchingHashes)
    });
    r.host.set_second_file("/other");
    r.host.check();
    wait_for(&r.host, |s| {
        !s.is_working
            && s.status
                .as_ref()
                .is_some_and(|x| x.key == HashStatusKey::FilesDifferentHashes)
    });
}

/// Covers: [F-T-05]
#[test]
fn a_missing_file_asks_for_an_existing_one_and_a_stop_ends_a_running_check() {
    // Scenario: no file; then a gated file stopped between its chunks
    let r = rig();
    r.host.set_first_file("/missing");
    r.host.check();
    wait_for(&r.host, |s| {
        s.status
            .as_ref()
            .is_some_and(|x| x.key == HashStatusKey::SelectExistingFile)
    });
    r.host.set_first_file("/slow");
    r.host.check();
    // The read waits at the gate: the check is running and can be stopped
    r.reached.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(r.host.state().is_working);
    r.host.stop();
    r.release.send(()).unwrap();
    wait_for(&r.host, |s| {
        !s.is_working
            && s.status
                .as_ref()
                .is_some_and(|x| x.key == HashStatusKey::HashCheckStopped)
    });
    assert_eq!(r.host.state().result_hash, "");
}
