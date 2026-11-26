//! Robustness of the `tasks` commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_tasks::Tasks;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use sx_platform::fake::FakeClock;

/// Covers: [F-TASK-01]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    let p = fake_platform();
    let tasks = Tasks::new(&p, Arc::new(FakeClock::new(0, 0)));
    let mut k = TestKernel::with(KernelBuilder::new().add(tasks))
        .platform(p)
        .start()
        .unwrap();
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    // Every command was tried with every origin and shape, and none caught a panic.
    assert_eq!(
        report.dispatched,
        k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
    assert_eq!(report.internal_errors, 0);
}
