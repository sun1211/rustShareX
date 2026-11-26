//! Robustness of the `auto_capture` commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_feature_auto_capture::{AutoCapture, Shot, ShotError, ShotSink};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};

struct Discard;

impl ShotSink for Discard {
    fn deliver(&self, _shot: Shot) -> Result<(), ShotError> {
        Ok(())
    }
}

/// Covers: [F-AUTO-01]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    // Every command is hit with every origin and junk shape.
    let p = fake_platform();
    let feature = AutoCapture::new(&p, Arc::new(Discard));
    let mut k = TestKernel::with(KernelBuilder::new().add(feature))
        .platform(p)
        .start()
        .unwrap();
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(
        report.dispatched,
        k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
    assert_eq!(report.internal_errors, 0);
}
