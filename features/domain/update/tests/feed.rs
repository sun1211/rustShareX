//! The release feed: version order, channel choice, the GitHub request and its failures.
//! Original: `GitHubUpdateManager` (flow 01 §8). Ported from: `$TS update-service.ts` `UpdateCheck` shapes and the
//! desktop `updater.ts` feed handling (card R4-14).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use sx_feature_update::feed::{GithubFeed, parse_releases};
use sx_feature_update::version::{Version, is_newer};
use sx_feature_update::{UpdateCheck, UpdateSource};
use sx_platform::error::PlatformError;
use sx_platform::fake::{Exchange, ReplayHttpClient};

/// The feed URL the tests script.
const URL: &str = "https://api.github.com/repos/ShareX/ShareX/releases";

/// A feed: a draft 9.0.0, a pre-release 1.2.0-beta.1, a stable 1.1.0 and a dev build.
const FEED: &str = r#"[
  {"tag_name":"v9.0.0","draft":true,"prerelease":false,"html_url":"https://x/draft","assets":[]},
  {"tag_name":"v1.2.0-beta.1","draft":false,"prerelease":true,"html_url":"https://x/beta","assets":[
    {"name":"ShareX-macos-arm64.pkg","browser_download_url":"https://x/beta.pkg","digest":"sha256:bb"}]},
  {"tag_name":"v1.1.0","draft":false,"prerelease":false,"html_url":"https://x/stable","assets":[
    {"name":"ShareX-win.exe","browser_download_url":"https://x/win.exe","digest":"sha256:aa"},
    {"name":"ShareX-macos-arm64.pkg","browser_download_url":"https://x/mac.pkg","digest":"sha256:cc"}]},
  {"tag_name":"nightly-dev","draft":false,"prerelease":true,"html_url":"https://x/dev","assets":[
    {"name":"ShareX-macos-arm64.pkg","browser_download_url":"https://x/dev.pkg","digest":"sha256:dd"}]}
]"#;

/// Covers: [F-UPD-01]
#[test]
fn versions_order_numerically_and_a_pre_release_precedes_its_release() {
    // Numeric, not textual: 1.10.0 is newer than 1.9.0.
    assert!(is_newer("1.10.0", "1.9.0"));
    // A leading `v` is ignored and equal versions are not newer.
    assert!(!is_newer("v1.0.0", "1.0.0"));
    // The pre-release of 1.2.0 is older than 1.2.0 itself, newer than 1.1.9.
    assert!(is_newer("1.2.0", "1.2.0-beta.1"));
    assert!(is_newer("1.2.0-beta.1", "1.1.9"));
    // Pre-release identifiers compare numerically per part.
    assert!(is_newer("1.2.0-beta.10", "1.2.0-beta.9"));
    // Junk never parses and is never newer.
    assert!(Version::parse("not-a-version").is_none());
    assert!(!is_newer("junk", "1.0.0"));
    assert!(!is_newer("1.0.0", "junk"));
}

/// Covers: [F-UPD-01]
#[test]
fn release_channel_takes_the_newest_stable_release_and_skips_drafts() {
    let check = parse_releases(FEED.as_bytes(), "Release", "1.0.0", "macos-arm64");
    // Anything but an update fails the test.
    let UpdateCheck::UpdateAvailable(info) = check else {
        panic!("expected an update, got {check:?}");
    };
    // The draft 9.0.0 and the pre-release are ignored.
    assert_eq!(info.latest_version, "1.1.0");
    assert!(!info.is_pre_release);
    assert_eq!(info.release_url, "https://x/stable");
    // The asset of this platform with its digest.
    assert_eq!(info.download_url.as_deref(), Some("https://x/mac.pkg"));
    assert_eq!(info.sha256.as_deref(), Some("cc"));
}

/// Covers: [F-UPD-01]
#[test]
fn pre_release_channel_includes_pre_releases() {
    // The pre-release channel reads the same feed.
    let check = parse_releases(FEED.as_bytes(), "PreRelease", "1.1.0", "macos-arm64");
    // Anything but an update fails the test.
    let UpdateCheck::UpdateAvailable(info) = check else {
        panic!("expected an update, got {check:?}");
    };
    assert_eq!(info.latest_version, "1.2.0-beta.1");
    assert!(info.is_pre_release);
}

/// Covers: [F-UPD-04]
#[test]
fn dev_channel_offers_the_dev_build_whatever_the_current_version() {
    // Even a current version above the build's own is offered the dev build (Install dev build…).
    let check = parse_releases(FEED.as_bytes(), "Dev", "99.0.0", "macos-arm64");
    // Anything but the dev build fails the test.
    let UpdateCheck::UpdateAvailable(info) = check else {
        panic!("expected the dev build, got {check:?}");
    };
    assert_eq!(info.download_url.as_deref(), Some("https://x/dev.pkg"));
}

/// Covers: [F-UPD-01]
#[test]
fn nothing_newer_is_up_to_date() {
    assert_eq!(
        parse_releases(FEED.as_bytes(), "Release", "1.1.0", "macos-arm64"),
        UpdateCheck::UpToDate
    );
    // The newest pre-release at the same version is also up to date.
    assert_eq!(
        parse_releases(FEED.as_bytes(), "PreRelease", "1.2.0-beta.1", "macos-arm64"),
        UpdateCheck::UpToDate
    );
}

/// Covers: [F-UPD-08]
#[test]
fn a_release_without_a_digest_has_no_sha256_so_it_cannot_be_installed() {
    let feed = r#"[{"tag_name":"v2.0.0","draft":false,"prerelease":false,"html_url":"https://x/r","assets":[
        {"name":"a-macos-arm64.pkg","browser_download_url":"https://x/a.pkg"}]}]"#;
    // Anything but an update fails the test.
    let UpdateCheck::UpdateAvailable(info) =
        parse_releases(feed.as_bytes(), "Release", "1.0.0", "macos-arm64")
    else {
        panic!("expected an update");
    };
    // The digest is missing: the installer must refuse it later.
    assert_eq!(info.sha256, None);
}

/// Covers: [F-UPD-01]
#[test]
fn malformed_feeds_fail_without_panicking() {
    // Each junk body must give a failure, not a panic.
    for junk in ["", "{", "{}", "[1,2]", "null", "\u{0}"] {
        let check = parse_releases(junk.as_bytes(), "Release", "1.0.0", "x");
        // Junk is a failure or "up to date", never a panic and never an update.
        assert!(
            matches!(check, UpdateCheck::Failed(_) | UpdateCheck::UpToDate),
            "{junk:?} -> {check:?}"
        );
    }
    assert!(matches!(
        parse_releases(b"{", "Release", "1.0.0", "x"),
        UpdateCheck::Failed(_)
    ));
}

/// Builds a feed over one scripted HTTP exchange.
fn feed(exchange: Exchange) -> (GithubFeed, ReplayHttpClient) {
    let http = ReplayHttpClient::new(vec![exchange]);
    (
        GithubFeed::new(Arc::new(http.clone()), URL, "1.0.0", "macos-arm64"),
        http,
    )
}

/// Covers: [F-UPD-01]
#[test]
fn the_github_feed_asks_the_releases_url_and_parses_the_answer() {
    let (feed, http) = feed(Exchange::ok("GET", URL, 200, FEED.as_bytes()));
    // Anything but an update fails the test.
    let UpdateCheck::UpdateAvailable(info) = feed.check("Release") else {
        panic!("expected an update");
    };
    assert_eq!(info.latest_version, "1.1.0");
    // The one scripted request was made.
    assert!(http.unused().is_empty());
}

/// Covers: [F-UPD-01]
#[test]
fn a_failing_feed_request_is_a_failed_check_not_an_error() {
    // A 500 answer.
    let (server_error, _) = feed(Exchange::ok("GET", URL, 500, b"boom"));
    assert!(matches!(server_error.check("Release"), UpdateCheck::Failed(_)));
    // A transport failure (offline).
    let (offline, _) = feed(Exchange::fail("GET", URL, PlatformError::Io("offline".into())));
    assert!(matches!(offline.check("Release"), UpdateCheck::Failed(_)));
}
