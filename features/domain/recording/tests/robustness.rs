//! Robustness of the `ffmpeg.*` commands: every command, every origin, junk params (convention §15).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_contracts::os::Os;
use sx_feature_recording::Recording;
use sx_feature_recording::ffmpeg::source::Arch;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform, robustness};
use sx_platform::fake::ReplayHttpClient;

/// Covers: [F-REC-23]
#[test]
fn ffmpeg_junk_params_never_panic_or_change_state_on_error() {
    let mut p = fake_platform();
    p.http = Arc::new(ReplayHttpClient::new(Vec::new()));
    let mut k =
        TestKernel::with(KernelBuilder::new().add(Recording::new(&p, Os::Linux, Arch::X64, String::new())))
            .platform(p)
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
