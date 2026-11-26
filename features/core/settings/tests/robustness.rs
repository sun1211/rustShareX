//! Junk parameters from every origin must never panic, leak or corrupt (kernel robustness check).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::Rig;
use sx_contracts::origin::Origin;
use sx_kernel::testing::robustness;

/// Covers: [S-SET-01]
#[test]
fn every_command_survives_junk_params_from_every_origin() {
    // Every command is run with every junk value from every origin.
    let mut r = Rig::new();
    let report = robustness::run(&mut r.k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    assert_eq!(report.internal_errors, 0);
    assert_eq!(
        report.dispatched,
        r.k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
}
