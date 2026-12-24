//! The `jobs` feature: dispatch of the 82 jobs (flow 04, plan R4-05).
//!
//! Original: `TaskHelpers.ExecuteJob`. Ported from: `$TS packages/core/src/services/job-service.ts` and
//! `features/jobs/requirements.ts`. Handlers are job-handler contributions of the owning features; this feature
//! gates by platform capability, resolves the effective task settings and enqueues the handler command by id.

pub mod commands;
pub mod state;

pub use state::{HandlerTable, JobExecuting, JobRejected, JobsState, Pending, SHELL_JOBS, ShellJob};
use state::{JobsDeps, JobsEnv};
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_kernel::{Feature, FeatureKind, InstallError, Installer};
use sx_platform::bundle::Platform;

/// The feature.
pub struct Jobs {
    deps: Arc<JobsDeps>,
}

impl Jobs {
    /// Jobs over `table` (filled after build with `HandlerTable::fill_from`) and the platform's file system.
    pub fn new(platform: &Platform, table: HandlerTable) -> Self {
        Self {
            deps: Arc::new(JobsDeps {
                table,
                fs: Arc::clone(&platform.fs),
            }),
        }
    }
}

impl Feature for Jobs {
    fn id(&self) -> &'static str {
        "jobs"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // What the status page reads.
        ins.slice(true, JobsState::default())?;
        // The handler table and the file system; never written.
        ins.slice(false, JobsEnv(Arc::clone(&self.deps)))?;
        commands::install(ins)?;
        // The app-shell jobs only raise an event; this feature is their handler.
        for job in SHELL_JOBS {
            ins.job_handler(JobHandler {
                job,
                command: "jobs.shell",
            })?;
        }
        Ok(())
    }
}
