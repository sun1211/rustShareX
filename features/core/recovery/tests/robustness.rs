//! Robustness of the `recovery` commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use sx_contracts::origin::Origin;
use sx_feature_recovery::Recovery;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};

/// Covers: [FS-06-07]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    let p = fake_platform();
    // A recovery file exists so junk that happens to name it does real work.
    p.fs.write_atomic(Path::new("/test/Recovery/a.png"), b"A", false)
        .unwrap();
    let mut k = TestKernel::with(KernelBuilder::new().add(Recovery::new(&p, "/test/Recovery")))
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
