//! Contract suite for reading a process while it runs (`Process::next_line`, App. C §I7).
//!
//! Original: none. Ported from: `$TS packages/core/src/interfaces/system.ts` (ProcessRunner streaming use in the FFmpeg
//! runner).

use crate::error::PlatformError;
use crate::process::{OutputStream, Process, ProcessOutput, ProcessRunner, SpawnRequest};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Waits for the end of `process` on another thread so a hang fails the suite instead of freezing it.
fn wait_within(mut process: Box<dyn Process>, limit: Duration) -> Option<(ProcessOutput, Instant)> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        // The result and the moment the process ended
        let _ = tx.send(process.wait().map(|out| (out, Instant::now())));
    });
    // A timeout means the process did not end in time
    rx.recv_timeout(limit).ok().map(|result| result.unwrap())
}

/// `recording` is a request that keeps printing `frame=…` lines on standard error until it reads `q` on standard input
/// and then exits with code 0 (`fixtures/fake-ffmpeg`); `quiet` never prints and never exits on its own;
/// `unknown_program` cannot be found.
///
/// Covers: [F-PROCESS-STREAM-CONTRACT] lines before exit, `q` ends it gracefully, `kill_tree` ends it within 2 s,
/// a quiet process times out without blocking, a missing binary is an error.
pub fn process_streaming(
    r: &dyn ProcessRunner,
    recording: &SpawnRequest,
    quiet: &SpawnRequest,
    unknown_program: &str,
) {
    // a missing binary is an error and never a panic
    let missing = SpawnRequest {
        program: unknown_program.into(),
        ..SpawnRequest::default()
    };
    assert!(matches!(r.spawn(missing), Err(PlatformError::NotFound(_))));

    // lines arrive while the process is still running (wait has not been called)
    let mut run = r.spawn(recording.clone()).unwrap();
    let mut seen = Vec::new();
    // a line that does not come within 5 s means the stream does not work
    for _ in 0..2 {
        let line = run
            .next_line(Duration::from_secs(5))
            .unwrap()
            .expect("a line before the process ended");
        // progress goes to standard error
        assert_eq!(line.stream, OutputStream::Stderr);
        seen.push(line.text);
    }
    assert!(seen.iter().all(|t| t.starts_with("frame=")), "{seen:?}");
    // `q` on standard input ends the run gracefully, with exit code 0, within 2 s
    run.write_stdin(b"q").unwrap();
    let (out, _) = wait_within(run, Duration::from_secs(2)).expect("q ends the process within 2 s");
    assert_eq!(out.code, Some(0));
    // what next_line handed out is still part of the output wait returns
    let all = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(all.contains(&seen[0]), "{all:?}");

    // a process that never prints: next_line returns without blocking forever, as a timeout or as the end
    let mut idle = r.spawn(quiet.clone()).unwrap();
    let started = Instant::now();
    let got = idle.next_line(Duration::from_millis(100));
    assert!(matches!(got, Err(PlatformError::TimedOut) | Ok(None)), "{got:?}");
    assert!(started.elapsed() < Duration::from_secs(2));
    // kill_tree ends it within 2 s and a killed process has no exit code
    let killed_at = Instant::now();
    idle.kill_tree().unwrap();
    let (out, ended) =
        wait_within(idle, Duration::from_secs(2)).expect("kill_tree ends the process within 2 s");
    assert_eq!(out.code, None);
    assert!(ended.duration_since(killed_at) < Duration::from_secs(2));
}
