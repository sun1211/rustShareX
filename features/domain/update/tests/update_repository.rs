//! Which GitHub repository a build updates from (X12): the `$TS` rule that a build never updates from the upstream
//! project. Ported from: `$TS apps/desktop/test/updater.test.ts:122-127` (`updateRepository`, `[FS-01-06]` there; the
//! id is RF-06 in the `$TS` review).
//!
//! Needs the interface item `sx_feature_update::feed::update_repository`, the Rust port of `updateRepository(env)`. It is
//! a separate file so that its compile error does not hide the other update tests while the item is missing.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_update::feed::update_repository;

/// Covers: [F-UPD-01][RF-06]
///
/// Spec `updater.test.ts:125-126`: "only a valid, non-upstream owner/name from the environment is used" - unset,
/// upstream (any case) and malformed values give no repository; `" own/app "` gives `own/app`. Flow 01 §8 X12: "unset or
/// the upstream `ShareX/ShareX` yields a "No update feed is configured" failure".
#[test]
fn only_a_valid_non_upstream_owner_and_name_is_a_feed_repository() {
    // Unset
    assert_eq!(update_repository(None), None);
    // The upstream project, in any case: never a feed
    assert_eq!(update_repository(Some("ShareX/ShareX")), None);
    assert_eq!(update_repository(Some("sharex/sharex")), None);
    // Malformed: a space inside, no owner, no name, an extra segment, empty
    for junk in ["a b/c", "own", "/app", "own/", "a/b/c", ""] {
        assert_eq!(update_repository(Some(junk)), None, "{junk:?}");
    }
    // A real feed: the surrounding space is trimmed
    assert_eq!(update_repository(Some(" own/app ")), Some("own/app".to_owned()));
}
