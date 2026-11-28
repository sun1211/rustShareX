//! The generator behind MEGA keys and boundaries.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_upload::platform_mega::SystemEntropy;
use sx_platform::time::Random;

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
