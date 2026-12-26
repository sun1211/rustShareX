//! The generator behind MEGA keys and boundaries.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_upload::config::MemoryStore;
use sx_feature_upload::engine::UploadServices;
use sx_feature_upload::platform_mega::SystemEntropy;
use sx_platform::fake::{FakeClock, ReplayHttpClient};
use sx_platform::time::Random;
use sx_uploaders::destinations::common::random_bytes;

/// Covers: [F-DST-027]
#[test]
fn the_system_generator_gives_fresh_bytes_every_time() {
    // Two draws of 32 bytes: a constant or repeating generator would make them equal or all zero.
    let (mut a, mut b) = ([0u8; 32], [0u8; 32]);
    SystemEntropy.fill(&mut a);
    SystemEntropy.fill(&mut b);
    // 2^-256 chance of a false failure.
    assert_ne!(a, b);
    assert!(a.iter().any(|x| *x != 0));
}

/// Covers: [F-DST-027] [F-DST-018]
#[test]
fn every_upload_draws_its_own_key_even_at_the_same_moment() {
    // The clock stands still, so nothing but the generator can make two runs differ
    let services = UploadServices::new(
        Arc::new(ReplayHttpClient::default()),
        Arc::new(MemoryStore::new(sx_sharex_json::Value::Null)),
        Arc::new(FakeClock::new(1_700_000_000_000, 0)),
    );
    // What PrivateBin and MEGA ask for at the start of an upload: a fresh 32-byte key
    let key = || services.with_env(&[], |env| random_bytes(env.random, 32));
    let (first, second) = (key(), key());
    assert_ne!(first, second, "two uploads were given the same key");
    // The bytes of one key differ from each other too: a constant source fails here
    assert!(
        first.iter().any(|byte| *byte != first[0]),
        "the key is one byte repeated: {first:?}"
    );
}
