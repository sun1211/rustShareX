//! Robustness of the `video_tools.*` commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod video_common;

use sx_contracts::origin::Origin;
use sx_feature_tools_video::video_tools::VideoTools;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use video_common::{Script, rig};

/// Covers: [F-T-18]
#[test]
fn video_tools_junk_params_never_panic_or_change_state_on_error() {
    let r = rig(Script::default(), Some("/ff"));
    let mut k = TestKernel::with(KernelBuilder::new().add(VideoTools::new(r.deps)))
        .platform(fake_platform())
        .start()
        .unwrap();
    let report = robustness::run(&mut k);
    assert!(report.violations.is_empty(), "{:?}", report.violations);
    // Every command was tried with every origin and shape, and none caught a panic
    assert_eq!(
        report.dispatched,
        k.registry_len() * Origin::ALL.len() * robustness::junk_params().len()
    );
    assert_eq!(report.internal_errors, 0);
}
