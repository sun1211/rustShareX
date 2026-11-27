//! The whole composed catalog survives junk params from every origin (R4-13a, invariants I1, I2).

mod common;

use sx_contracts::origin::Origin;
use sx_kernel::testing::robustness;

#[test]
fn the_full_catalog_survives_junk_from_every_origin() {
    let mut k = common::start();
    let commands = k.registry_len();
    let report = robustness::run(&mut k);
    // Every command x origin x junk shape was dispatched, none broke a rule
    assert_eq!(
        report.dispatched,
        commands * Origin::ALL.len() * robustness::junk_params().len()
    );
    assert!(
        report.violations.is_empty(),
        "{} violation(s), first 10: {:#?}",
        report.violations.len(),
        &report.violations[..report.violations.len().min(10)]
    );
}
