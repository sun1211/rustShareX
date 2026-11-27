//! The full catalog on the platform fakes, shared by the catalog's integration tests.
#![allow(dead_code, clippy::expect_used)]

use std::path::PathBuf;
use std::sync::Arc;
use sx_catalog::{CatalogConfig, all, pending_requests};
use sx_contracts::origin::Origin;
use sx_feature_auto_capture::{Shot, ShotError, ShotSink};
use sx_feature_recording::ffmpeg::source::Arch;
use sx_feature_settings::SettingsDeps;
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::bundle::Platform;
use sx_platform::fake::FakeClock;

/// Test personal folder.
pub const PERSONAL: &str = "/test/ShareX";

/// A sink that refuses every shot (no capture pipeline in a headless test).
pub struct Refuse;

impl ShotSink for Refuse {
    fn deliver(&self, _shot: Shot) -> Result<(), ShotError> {
        Err(ShotError::Deliver)
    }
}

/// 2026-01-01 00:00:00 UTC.
pub const T0: u64 = 1_767_225_600_000;

/// The catalog configuration for `p`.
pub fn config(p: &Platform) -> CatalogConfig {
    CatalogConfig {
        os: sx_contracts::os::Os::Macos,
        arch: Arch::Arm64,
        version: "17.0.0".to_owned(),
        path_env: String::new(),
        search_path: vec![PathBuf::from("/usr/bin")],
        recovery_folder: PathBuf::from(format!("{PERSONAL}/Recovery")),
        languages: vec!["en".to_owned()],
        settings: SettingsDeps {
            fs: Arc::clone(&p.fs),
            secrets: Arc::clone(&p.secure_store),
            policy: Arc::clone(&p.policy),
            clock: Arc::new(FakeClock::new(T0, 0)),
            personal: Some(PERSONAL.to_owned()),
            os: sx_config::platform::Platform::Macos,
            application_version: "17.0.0".to_owned(),
            machine_name: "TEST".to_owned(),
            is_64_bit: true,
            cipher: None,
            legacy_decryptor: None,
            install_candidates: Vec::new(),
        },
        clock: Arc::new(FakeClock::new(T0, 0)),
        shot_sink: Arc::new(Refuse),
        video: None,
    }
}

/// The full catalog started on the fakes, with the handler table filled and the pending markers dispatched.
pub fn start() -> TestKernel {
    let p = fake_platform();
    let (builder, table) = all(KernelBuilder::new(), &p, config(&p));
    let mut k = TestKernel::with(builder)
        .platform(p)
        .start()
        .expect("the catalog builds");
    table.fill_from(k.dispatcher().registry());
    // Every marker request must be accepted, or a card name / job name is wrong.
    for request in pending_requests(Origin::Launch) {
        k.dispatch(request).expect("jobs.mark_pending accepts the row");
    }
    k.settle().expect("start-up work settles");
    k
}
