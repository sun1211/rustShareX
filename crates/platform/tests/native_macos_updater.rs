//! E4 (gap G7): the native macOS `Platform` bundle has a real `Updater` (it answered `Unsupported` before).
//!
//! Spec (cited per test): `docs/plan/v3/02-functionality.md:18` (G7 "platform updater `Unsupported`"), plan row E4
//! (`docs/plan/v3/06-parity-map-and-next-steps.md:635`: "platform `updater`"), and `crates/platform/src/native/platform.rs:97`
//! (the comment that lists `updater` among the backends that still answer `Unsupported`).
//! Needs a macOS desktop session like the D5 test. Run:
//! `cargo test -p sx-platform --features native-tests --test native_macos_updater`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_platform::error::PlatformError;
use sx_platform::native::platform::{NativeConfig, platform};

/// Covers: [F-UPD-03][F-UPD-08] G7: the macOS bundle's updater is not the `Unsupported` placeholder; asking what is
/// staged is an answer (`Ok`), whatever an earlier run of the app left there.
#[test]
fn the_macos_bundle_updater_does_not_answer_unsupported() {
    let bundle = platform(&NativeConfig {
        user_name: "tester".to_owned(),
        secure_service: "ShareX-native-updater-test".to_owned(),
        instance_id: "native-updater-test".to_owned(),
        history_db: None,
        guard: None,
    })
    .expect("the macOS platform builds");
    let pending = bundle.updater.pending();
    // The placeholder answers `Unsupported`; a real updater answers with what it holds
    assert!(
        !matches!(pending, Err(PlatformError::Unsupported(_))),
        "the native macOS platform still answers Unsupported for the updater: {pending:?}"
    );
}
