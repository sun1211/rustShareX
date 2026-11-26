//! `TestKernel`: a built kernel on the fake clock and fake platform (R1-09, architect §7.0).

use crate::builder::{BuildError, KernelBuilder};
use crate::command::CommandError;
use crate::dispatcher::{Dispatch, Dispatcher, Pumped, Request};
use crate::jobs::PoolError;
use crate::runtime::{Runtime, RuntimeConfig};
use crate::scheduler::FakeClock;
use crate::store::ReadView;
use crate::testing::platform::fake_platform;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_platform::bundle::Platform;

/// Messages handled per `pump` call while settling.
const PUMP_BATCH: usize = 256;
/// How long `settle` waits for running jobs before it gives up.
const SETTLE_TIMEOUT: Duration = Duration::from_secs(10);

/// Why the kit could not start or settle.
#[derive(Debug, thiserror::Error)]
pub enum SettleError {
    /// The features did not build.
    #[error("kernel build failed: {0}")]
    Build(#[from] BuildError),
    /// The worker pools did not start.
    #[error("runtime start failed: {0}")]
    Runtime(#[from] PoolError),
    /// Jobs were still running when the time limit passed.
    #[error("still {running} job(s) running after the settle timeout")]
    Timeout {
        /// Jobs that had not completed.
        running: usize,
    },
}

/// Collects the features and the platform before the kernel starts.
pub struct TestKernelBuilder {
    builder: KernelBuilder,
    platform: Option<Platform>,
}

impl TestKernelBuilder {
    /// Uses `platform` instead of the all-fakes bundle.
    #[must_use]
    pub fn platform(mut self, platform: Platform) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Builds the kernel, attaches a small runtime on a fake clock and returns the kit.
    pub fn start(self) -> Result<TestKernel, SettleError> {
        let kernel = self.builder.build()?;
        let mut dispatcher = Dispatcher::new(kernel.registry, kernel.store);
        let clock = FakeClock::new();
        // The dispatcher and the scheduler share one fake clock, so undo coalescing and timers agree.
        dispatcher.set_clock(Arc::new(clock.clone()));
        // Small pools keep a test light; nothing waits for the shell to wake up.
        let runtime = Runtime::new(
            RuntimeConfig {
                cpu_threads: 2,
                io_threads: 2,
            },
            Arc::new(clock.clone()),
            None,
        )?;
        dispatcher.attach_runtime(runtime);
        Ok(TestKernel {
            dispatcher,
            clock,
            platform: self.platform.unwrap_or_else(fake_platform),
        })
    }
}

/// A running kernel for tests: dispatch commands, settle background work, move time.
pub struct TestKernel {
    dispatcher: Dispatcher,
    clock: FakeClock,
    platform: Platform,
}

impl TestKernel {
    /// Starts from the features in `builder`; call `.platform(..)` to replace the fakes, then `.start()`.
    pub fn with(builder: KernelBuilder) -> TestKernelBuilder {
        TestKernelBuilder {
            builder,
            platform: None,
        }
    }

    /// The platform bundle the features under test were given.
    pub fn platform(&self) -> &Platform {
        &self.platform
    }

    /// The fake clock (timers and undo coalescing run on it).
    pub fn clock(&self) -> &FakeClock {
        &self.clock
    }

    /// A snapshot of the current state.
    pub fn view(&self) -> ReadView {
        self.dispatcher.view()
    }

    /// The dispatcher, for undo and other direct calls.
    pub fn dispatcher(&mut self) -> &mut Dispatcher {
        &mut self.dispatcher
    }

    /// Number of registered commands.
    pub fn registry_len(&self) -> usize {
        self.dispatcher.registry().len()
    }

    /// Ids of every registered command, sorted.
    pub fn command_ids(&self) -> Vec<&'static str> {
        self.dispatcher
            .registry()
            .commands(None)
            .into_iter()
            .map(|c| c.id)
            .collect()
    }

    /// Runs a full request through the pipeline.
    pub fn dispatch(&mut self, request: Request) -> Result<Dispatch, CommandError> {
        self.dispatcher.dispatch(request)
    }

    /// Runs command `id` with JSON `params` as if it came from `origin`.
    pub fn dispatch_as(
        &mut self,
        origin: Origin,
        id: &str,
        params: serde_json::Value,
    ) -> Result<Dispatch, CommandError> {
        self.dispatch(Request::new(id, origin).params(params))
    }

    /// Drains the inbox until no job is running and nothing is waiting: effect and job completions run as
    /// commands, due timers fire. Time does not move (see `advance`). Returns what was pumped, in order.
    pub fn settle(&mut self) -> Result<Vec<Pumped>, SettleError> {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        let mut all = Vec::new();
        // Each pass handles what has arrived; handled commands may start more work, so go round again.
        loop {
            // Effects run on one worker; once it answers, their completions are already in the inbox.
            if let Some(runtime) = self.dispatcher.runtime() {
                runtime.effects.flush();
            }
            let batch = self.dispatcher.pump(PUMP_BATCH);
            let progressed = !batch.is_empty();
            all.extend(batch);
            // New commands ran: their jobs and effects may need another pass.
            if progressed {
                continue;
            }
            let running = self.dispatcher.runtime().map_or(0, |r| r.jobs.running_count());
            // Nothing arrived and nothing runs: settled.
            if running == 0 {
                return Ok(all);
            }
            // A job is still on its pool: wait a moment for its completion, but not forever.
            if Instant::now() >= deadline {
                return Err(SettleError::Timeout { running });
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Moves the fake clock forward by `by`, then settles (due timers fire).
    pub fn advance(&mut self, by: Duration) -> Result<Vec<Pumped>, SettleError> {
        self.clock.advance(by);
        self.settle()
    }
}
