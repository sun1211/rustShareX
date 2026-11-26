//! A feature's answer to "run this job".

use crate::jobs::JobKind;

/// Binds a job to the command that runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobHandler {
    /// The job.
    pub job: JobKind,
    /// Command id to run, e.g. `capture.region`.
    pub command: &'static str,
}
