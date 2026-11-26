//! Robustness of the `history` commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;
use sx_contracts::origin::Origin;
use sx_feature_history::History;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use sx_platform::history_db::HistoryItem;

/// Covers: [FS-17-01]
#[test]
fn junk_params_never_panic_or_change_state_on_error() {
    let p = fake_platform();
    // A file and a row exist so junk that happens to name them does real work.
    p.fs.write_atomic(Path::new("/s/a.png"), b"A", false).unwrap();
    p.history
        .add(&HistoryItem {
            file_name: "a.png".into(),
            file_path: "/s/a.png".into(),
            ..HistoryItem::default()
        })
        .unwrap();
    let mut k = TestKernel::with(KernelBuilder::new().add(History::new(&p)))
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
