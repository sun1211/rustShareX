//! Job catalog guard (plan B-20, card R5-17; `$TS` `jobs.test.ts`): the built app must not refuse a job the platform can run.
#![cfg(feature = "e2e")]

/// Covers: [FS-04-01][FS-04-02][FS-04-03] every capture, upload, recording and tool job passes the capability check of this OS
#[test]
#[ignore = "the capability table (jobs.configure is never sent) and an unsupportedJobs readout: owner step"]
fn every_job_passes_the_capability_check_of_this_os() {
    panic!("not ported yet: see the ignore reason");
}
