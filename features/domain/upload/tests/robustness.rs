//! Robustness of the upload commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_upload::Upload;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use sx_platform::fake::FakeClock;

/// Covers: [S-CU-01]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    let p = fake_platform();
    let feature = Upload::new(Arc::new(FakeClock::new(1, 0)), "21.0.0");
    let mut k = TestKernel::with(KernelBuilder::new().add(feature))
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
