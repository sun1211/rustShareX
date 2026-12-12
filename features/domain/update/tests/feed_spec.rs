//! Version order and the answer of the release feed at their boundaries: older, equal, pre-release, malformed version
//! text, empty or junk answers. Original: `GitHubUpdateChecker.CheckUpdateAsync`, `UpdateChecker.RefreshStatus`. Ported
//! from: `$TS apps/desktop/test/updater.test.ts` (the three outcomes of a check) and the semver order electron-updater uses.
//!
//! Spec, quoted where each expectation is made. `$ORIG` = `git show 6f1119d1:docs/reseach/shareX_old/<path>`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_update::feed::{GithubFeed, parse_releases};
use sx_feature_update::version::{Version, is_newer};
use sx_feature_update::{UpdateCheck, UpdateSource};
use sx_platform::fake::{Exchange, ReplayHttpClient};

/// The feed URL the tests script.
const URL: &str = "https://api.github.com/repos/own/app/releases";

/// Covers: [F-UPD-01]
///
/// Spec `UpdateChecker.cs:74-75` (`RefreshStatus`): `UpdateAvailable` only when `CompareVersion(Current, Latest) < 0`,
/// that is when the current version is strictly older; otherwise `UpToDate`.
#[test]
fn only_a_strictly_newer_version_is_an_update() {
    // Older latest: never an update
    assert!(!is_newer("1.0.0", "1.1.0"));
    assert!(!is_newer("0.9.9", "1.0.0"));
    // Equal, with and without the tag's `v`: not an update
    assert!(!is_newer("1.1.0", "1.1.0"));
    assert!(!is_newer("v1.1.0", "1.1.0"));
    // Build metadata takes no part in the order (semver 2.0.0 §10)
    assert!(!is_newer("1.0.0+7", "1.0.0"));
    assert!(!is_newer("1.0.0", "1.0.0+7"));
    // Each numeric part decides in turn, numerically (`1.10.0` is newer than `1.9.0`, not older)
    assert!(is_newer("1.0.1", "1.0.0"));
    assert!(is_newer("1.1.0", "1.0.9"));
    assert!(is_newer("2.0.0", "1.99.99"));
    assert!(is_newer("1.10.0", "1.9.0"));
    // A fourth part counts (`System.Version` has four: major.minor.build.revision)
    assert!(is_newer("1.0.0.1", "1.0.0.0"));
}

/// Covers: [F-UPD-01]
///
/// Spec semver 2.0.0 §11 (the order electron-updater applies, `updater.ts`): "1.0.0-alpha < 1.0.0-alpha.1 <
/// 1.0.0-alpha.beta < 1.0.0-beta < 1.0.0-beta.2 < 1.0.0-beta.11 < 1.0.0-rc.1 < 1.0.0".
#[test]
fn pre_releases_follow_the_semver_precedence_chain_and_precede_their_release() {
    // The chain of the semver text, lowest first
    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
    ];
    // Every earlier entry is older than every later one, and never the other way
    for (low, earlier) in chain.iter().enumerate() {
        for later in &chain[low + 1..] {
            assert!(is_newer(later, earlier), "{later} must be newer than {earlier}");
            assert!(
                !is_newer(earlier, later),
                "{earlier} must not be newer than {later}"
            );
        }
    }
    // A pre-release of the next version is newer than the current stable one
    assert!(is_newer("1.1.0-beta.1", "1.0.0"));
}

/// Covers: [F-UPD-01]
///
/// Spec `GitHubUpdateChecker.cs:147-149`: a tag that is not a version (`new Version(...)` throws) ends the check as
/// `UpdateCheckFailed`, never as an update; flow 01 §8 step 3. Here a malformed text never parses and is never newer.
#[test]
fn malformed_version_text_never_parses_and_is_never_newer_than_a_real_version() {
    // The junk texts that wrongly parse or wrongly count as newer, collected so one run names all of them
    let mut wrong = Vec::new();
    // Each of these is junk to every source (empty, no digits, a hole, too many parts, an empty pre-release)
    for junk in [
        "",
        " ",
        "v",
        "latest",
        "1.2.x",
        "1..2",
        "a.b.c",
        "1.2.3.4.5",
        "-1.0.0",
        "1.2.0-",
        "1.0.0-beta..1",
    ] {
        // Junk must not parse
        if Version::parse(junk).is_some() {
            wrong.push(format!("{junk:?} parses"));
        }
        // Junk on either side never makes an update
        if is_newer(junk, "1.0.0") || is_newer("9.9.9", junk) {
            wrong.push(format!("{junk:?} takes part in an update"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Covers: [F-UPD-01]
///
/// Spec `GitHubUpdateChecker.cs:95-101` and `:132-148`: an empty answer is no release (`UpdateReleaseInfo(null)` is
/// false), and `:64-69` ends such a check as `UpdateCheckFailed`; a list with no release, or whose entries are not
/// releases, is the same. Never `UpToDate` (that would tell the user a broken feed means nothing is new).
#[test]
fn an_empty_or_unusable_answer_is_a_failed_check_not_up_to_date() {
    // The answers that wrongly give something else than a failure, collected so one run names all of them
    let mut wrong = Vec::new();
    // Empty text, broken JSON, an object, null, an empty list, a list of numbers
    for junk in ["", "{", "{}", "null", "[]", "[1,2]"] {
        let check = parse_releases(junk.as_bytes(), "Release", "1.0.0", "x");
        // Only a failure is right
        if !matches!(check, UpdateCheck::Failed(_)) {
            wrong.push(format!("{junk:?} -> {check:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Builds a feed over one scripted HTTP exchange.
fn feed(exchange: Exchange) -> (GithubFeed, ReplayHttpClient) {
    let http = ReplayHttpClient::new(vec![exchange]);
    (GithubFeed::new(Arc::new(http.clone()), URL, "1.0.0", "x"), http)
}

/// Covers: [F-UPD-01]
///
/// Spec `GitHubUpdateChecker.cs:95-101`: `string.IsNullOrEmpty(response)` leaves no release: a `200` with an empty body is
/// a failed check; so is any non-200 answer (`WebHelpers.DownloadStringAsync` throws on a failed request, `:64-69`).
#[test]
fn the_feed_reports_an_empty_body_and_error_statuses_as_failed_checks() {
    // 200 with nothing in it
    let (empty, http) = feed(Exchange::ok("GET", URL, 200, b""));
    assert!(matches!(empty.check("Release"), UpdateCheck::Failed(_)));
    // The one scripted request was made
    assert!(http.unused().is_empty());
    // Rate limit and not found
    for status in [403_u16, 404, 429, 503] {
        let (denied, _) = feed(Exchange::ok("GET", URL, status, b"{\"message\":\"no\"}"));
        assert!(
            matches!(denied.check("Release"), UpdateCheck::Failed(_)),
            "HTTP {status} must fail the check"
        );
    }
}

/// Covers: [F-UPD-01]
///
/// Spec `GitHubUpdateChecker.cs:52-69` plus `UpdateChecker.cs:74-83`: the three outcomes through the HTTP boundary -
/// a newer release is `UpdateAvailable` with the release page, the same version is `UpToDate`, and the answer is never
/// both. The running version `1.0.0` against `v1.0.0` is up to date.
#[test]
fn the_feed_reports_available_up_to_date_and_failed_through_the_http_boundary() {
    // One stable release per body
    let release = |tag: &str| {
        format!(
            r#"[{{"tag_name":"{tag}","draft":false,"prerelease":false,"html_url":"https://x/{tag}","assets":[]}}]"#
        )
    };
    // Newer: available, with the page of that release
    let (newer, _) = feed(Exchange::ok("GET", URL, 200, release("v1.0.1").as_bytes()));
    // Anything but an update fails the test
    let UpdateCheck::UpdateAvailable(found) = newer.check("Release") else {
        panic!("v1.0.1 over 1.0.0 must be an update");
    };
    assert_eq!(
        (
            found.current_version.as_str(),
            found.latest_version.as_str(),
            found.release_url.as_str()
        ),
        ("1.0.0", "1.0.1", "https://x/v1.0.1")
    );
    // The same version: up to date
    let (same, _) = feed(Exchange::ok("GET", URL, 200, release("v1.0.0").as_bytes()));
    assert_eq!(same.check("Release"), UpdateCheck::UpToDate);
    // An older release only: up to date
    let (older, _) = feed(Exchange::ok("GET", URL, 200, release("v0.9.0").as_bytes()));
    assert_eq!(older.check("Release"), UpdateCheck::UpToDate);
}
