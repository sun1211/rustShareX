//! Every job has an effect on macOS (plan B-20, card R5-17; `$TS` `w3-mac-jobs.test.ts`).
#![cfg(feature = "e2e")]
#![cfg(target_os = "macos")]

/// Covers: [MAC-39] the table covers every HotkeyType value but None
#[test]
#[ignore = "the per-job effect table of the 81 jobs needs the job handlers: owner step"]
fn the_table_covers_every_job_but_none() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [MAC-39] each of the 81 jobs has its effect (one case per job in `$TS`)
#[test]
#[ignore = "most jobs are marked pending (jobs.mark_pending) and need the display, upload and window fakes: owner step"]
fn every_job_has_its_effect() {
    panic!("not ported yet: see the ignore reason");
}

/// Covers: [MAC-39] ExitShareX quits the app
#[test]
#[ignore = "the shell job ExitShareX is not acted on by the host (nothing consumes ShellJob): owner step"]
fn exit_sharex_quits_the_app() {
    panic!("not ported yet: see the ignore reason");
}
