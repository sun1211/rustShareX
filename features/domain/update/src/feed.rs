//! The GitHub Releases feed: parsing, channel choice and the HTTP request.
//!
//! Original: `GitHubUpdateManager` / `UpdateChecker` (flow 01 §8). Ported from: desktop `updater.ts`.
//! The request carries no credentials and the failure texts never include the URL, headers or the body.

use crate::model::{UpdateCheck, UpdateInfo, UpdateSource};
use crate::version::{Version, is_newer};
use serde_json::Value;
use std::sync::Arc;
use sx_platform::net::{HttpClient, HttpOptions, HttpRequest};

/// The environment variable that names the GitHub repository (`owner/name`) a build updates from (deviation X12).
pub const REPOSITORY_VAR: &str = "SHAREX_UPDATE_REPOSITORY";

/// Shown when the answer is not a release list.
const MALFORMED: &str = "The release feed could not be read.";

/// Shown when the build has no feed repository: nothing is requested.
const NO_FEED: &str = "No update feed is configured for this build.";

/// One half of `owner/name`: letters, digits, dot, dash and underscore only.
fn is_repository_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// The feed repository from the environment value: `owner/name`, trimmed. Unset, malformed and the upstream project
/// `ShareX/ShareX` (any case) give `None`, so a build never updates from the original project's releases (X12).
pub fn update_repository(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    // Exactly two non-empty parts: a third segment or a space makes the second part invalid
    let (owner, name) = value.split_once('/')?;
    // Only letters, digits, dot, dash and underscore are valid in either part
    if !is_repository_part(owner) || !is_repository_part(name) {
        // Malformed: no feed
        return None;
    }
    // The upstream project's feed is never ours
    if value.eq_ignore_ascii_case("ShareX/ShareX") {
        return None;
    }
    Some(value.to_owned())
}

/// The release list of `repository` (`owner/name`) on GitHub.
pub fn feed_url(repository: &str) -> String {
    format!("https://api.github.com/repos/{repository}/releases")
}

/// The feed of a build with no repository: every check fails and nothing is requested.
pub struct NoFeed;

impl UpdateSource for NoFeed {
    fn check(&self, _channel: &str) -> UpdateCheck {
        UpdateCheck::Failed(NO_FEED.to_owned())
    }
}

/// A non-empty string field of a release.
fn text<'a>(release: &'a Value, key: &str) -> Option<&'a str> {
    release.get(key).and_then(Value::as_str)
}

/// A flag field of a release (absent is false).
fn flag(release: &Value, key: &str) -> bool {
    release.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// The installer asset of this platform: its URL and its hex SHA-256 (from the `sha256:` digest).
fn asset_of(release: &Value, hint: &str) -> (Option<String>, Option<String>) {
    let empty = Vec::new();
    let assets = release.get("assets").and_then(Value::as_array).unwrap_or(&empty);
    // The first asset whose name carries the platform hint (any asset when there is no hint).
    let asset = assets
        .iter()
        .find(|a| text(a, "name").is_some_and(|name| hint.is_empty() || name.contains(hint)));
    // No asset of the platform: no link.
    let Some(asset) = asset else {
        return (None, None);
    };
    let url = text(asset, "browser_download_url").map(str::to_owned);
    // Only a SHA-256 digest can be verified; other algorithms count as missing.
    let sha = text(asset, "digest")
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| !d.is_empty())
        .map(str::to_owned);
    (url, sha)
}

/// Whether a release belongs to the dev channel (the nightly builds).
fn is_dev(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    lower.contains("dev") || lower.contains("nightly")
}

/// Reads a release list and decides what `channel` offers over `current` (`asset_hint` picks the platform's installer).
pub fn parse_releases(body: &[u8], channel: &str, current: &str, asset_hint: &str) -> UpdateCheck {
    // The answer must be a JSON array.
    let parsed: Result<Value, _> = serde_json::from_slice(body);
    // Anything but an array is malformed.
    let Ok(Value::Array(releases)) = parsed else {
        return UpdateCheck::Failed(MALFORMED.to_owned());
    };
    // A list with no tagged release (empty, or entries that are not releases) is a broken feed, never "up to date".
    if !releases.iter().any(|r| text(r, "tag_name").is_some()) {
        return UpdateCheck::Failed(MALFORMED.to_owned());
    }
    // Drafts are never offered; entries without a tag are noise.
    let candidates: Vec<(&Value, &str)> = releases
        .iter()
        .filter(|r| !flag(r, "draft"))
        .filter_map(|r| text(r, "tag_name").map(|tag| (r, tag)))
        .collect();
    let dev = channel == "Dev";
    // The release the channel offers and whether the version comparison applies.
    let chosen: Option<(&Value, &str)> = if dev {
        // The dev feed lists newest first: the first dev build wins.
        candidates.iter().copied().find(|(_, tag)| is_dev(tag))
    } else {
        // Release takes stable releases only; PreRelease takes both; an unknown channel is Release.
        let allow_pre = channel == "PreRelease";
        candidates
            .iter()
            .copied()
            .filter(|(r, _)| allow_pre || !flag(r, "prerelease"))
            .filter_map(|(r, tag)| Version::parse(tag).map(|v| (v, r, tag)))
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, r, tag)| (r, tag))
    };
    // No release passes the filters: up to date.
    let Some((release, tag)) = chosen else {
        return UpdateCheck::UpToDate;
    };
    let latest = tag.strip_prefix(['v', 'V']).unwrap_or(tag);
    // The dev build is offered whatever the running version; other channels need a newer version.
    if !dev && !is_newer(latest, current) {
        return UpdateCheck::UpToDate;
    }
    let (download_url, sha256) = asset_of(release, asset_hint);
    UpdateCheck::UpdateAvailable(UpdateInfo {
        current_version: current.to_owned(),
        latest_version: latest.to_owned(),
        is_pre_release: flag(release, "prerelease"),
        release_url: text(release, "html_url").unwrap_or_default().to_owned(),
        download_url,
        sha256,
    })
}

/// The feed over the platform's HTTP client.
pub struct GithubFeed {
    http: Arc<dyn HttpClient>,
    url: String,
    current: String,
    asset_hint: String,
}

impl GithubFeed {
    /// A feed at `url` for the running `current` version; `asset_hint` names the platform in asset names.
    pub fn new(http: Arc<dyn HttpClient>, url: &str, current: &str, asset_hint: &str) -> Self {
        Self {
            http,
            url: url.to_owned(),
            current: current.to_owned(),
            asset_hint: asset_hint.to_owned(),
        }
    }
}

impl UpdateSource for GithubFeed {
    fn check(&self, channel: &str) -> UpdateCheck {
        let request = HttpRequest {
            method: "GET".to_owned(),
            url: self.url.clone(),
            headers: vec![
                ("Accept".to_owned(), "application/vnd.github+json".to_owned()),
                ("User-Agent".to_owned(), "ShareX".to_owned()),
            ],
            body: Vec::new().into(),
            timeout_ms: Some(15_000),
            follow_redirects: true,
        };
        // Offline or refused: a failed check, with a fixed text.
        let Ok(response) = self.http.request(&request, &HttpOptions::default()) else {
            return UpdateCheck::Failed("The release feed could not be reached.".to_owned());
        };
        // Only 200 carries a release list.
        if response.status != 200 {
            return UpdateCheck::Failed(format!("The release feed answered HTTP {}.", response.status));
        }
        parse_releases(&response.body, channel, &self.current, &self.asset_hint)
    }
}
