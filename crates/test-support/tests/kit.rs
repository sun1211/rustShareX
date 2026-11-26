//! R1-09: the fixture loader and the settle helper of the test kit.

// Tests assert with unwrap/panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use sx_test_support::fixtures::{FixtureError, fixture_bytes, fixture_path, fixture_text, fixtures_dir};
use sx_test_support::settle::{SettleTimeout, settle_until, wait_until};

#[test]
fn fixtures_dir_is_the_repo_fixtures_folder() {
    // The folder holds the manifest every fixture is listed in.
    assert!(fixtures_dir().join("MANIFEST.md").is_file());
}

#[test]
fn bytes_are_read_and_cached() {
    let first = fixture_bytes("display-layouts/single/layout.json").unwrap();
    let second = fixture_bytes("display-layouts/single/layout.json").unwrap();
    // The same allocation comes back the second time.
    assert!(Arc::ptr_eq(&first, &second));
    assert!(!first.is_empty());
}

#[test]
fn text_decodes_utf8() {
    let text = fixture_text("display-layouts/single/layout.json").unwrap();
    assert!(text.trim_start().starts_with('{'));
}

#[test]
fn missing_fixture_is_an_error_naming_the_path() {
    let err = fixture_bytes("nope/missing.bin").unwrap_err();
    assert!(matches!(err, FixtureError::Missing(p) if p.ends_with("missing.bin")));
}

#[test]
fn escaping_paths_are_rejected() {
    // Parent hops and absolute paths must never leave `fixtures/`.
    assert!(matches!(
        fixture_path("../Cargo.toml"),
        Err(FixtureError::Escapes(_))
    ));
    assert!(matches!(
        fixture_path("/etc/passwd"),
        Err(FixtureError::Escapes(_))
    ));
    assert!(matches!(fixture_path("a/../../b"), Err(FixtureError::Escapes(_))));
}

#[test]
fn wait_until_returns_when_the_condition_holds() {
    let calls = AtomicUsize::new(0);
    let ok = wait_until(Duration::from_secs(2), || {
        calls.fetch_add(1, Ordering::SeqCst) >= 3
    });
    assert!(ok);
}

#[test]
fn wait_until_gives_up_after_the_timeout() {
    assert!(!wait_until(Duration::from_millis(30), || false));
}

#[test]
fn settle_until_runs_the_step_until_it_reports_idle() {
    // The step reports work twice, then idle on the third pass.
    let mut left = 3;
    let steps = settle_until(Duration::from_secs(2), || {
        left -= 1;
        left > 0
    })
    .unwrap();
    assert_eq!(steps, 3);
}

#[test]
fn settle_until_times_out_on_a_step_that_never_idles() {
    let err = settle_until(Duration::from_millis(30), || true).unwrap_err();
    assert_eq!(err, SettleTimeout);
}
