//! The update check: read the release feed and compare version numbers.
//!
//! Original: `FFmpegUpdateChecker` (GitHub release of `ShareX/FFmpeg`: tag `vX.Y.Z`, asset `*win64.zip` /
//! `*win32.zip` / `*macos64.zip`). The `$TS` app has no update check, so this is the original's rule.

use crate::ffmpeg::source::Arch;
use serde_json::Value;
use sx_contracts::os::Os;

/// The release feed of the original.
pub const RELEASE_FEED_URL: &str = "https://api.github.com/repos/ShareX/FFmpeg/releases/latest";

/// The newest release for this system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// The version without the leading `v`.
    pub version: String,
    /// Where the asset is.
    pub url: String,
    /// Whether the release is marked a prerelease.
    pub prerelease: bool,
}

/// Reads the feed JSON; `None` when it is not a release, has no tag, or has no asset for this system.
pub fn parse_release(json: &str, os: Os, arch: Arch) -> Option<ReleaseInfo> {
    let value: Value = serde_json::from_str(json).ok()?;
    // The tag is `v7.1.1`; the number is what compares
    let tag = value.get("tag_name")?.as_str()?;
    let version = tag.strip_prefix('v').unwrap_or(tag).to_owned();
    // The original ships one zip per system, named by its suffix
    let suffix = match (os, arch) {
        (Os::Windows, Arch::X64) => "win64.zip",
        (Os::Windows, Arch::Ia32) => "win32.zip",
        (Os::Macos, Arch::X64 | Arch::Arm64) => "macos64.zip",
        // No asset of the original fits these systems
        (Os::Windows, Arch::Arm64) | (Os::Macos, Arch::Ia32) | (Os::Linux, _) => return None,
    };
    let url = value
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| n.ends_with(suffix))
        })
        .and_then(|a| a.get("browser_download_url"))
        .and_then(Value::as_str)?
        .to_owned();
    Some(ReleaseInfo {
        version,
        url,
        prerelease: value.get("prerelease").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// The numeric parts of a release version (`7.1.1`); `None` for git builds and other tokens.
fn numbers(version: &str) -> Option<Vec<u64>> {
    version
        .strip_prefix('v')
        .unwrap_or(version)
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

/// True when `latest` is a newer release than `installed`. Git builds and unreadable versions never compare.
pub fn is_newer(installed: &str, latest: &str) -> bool {
    // Unreadable versions never compare
    let (Some(mut a), Some(mut b)) = (numbers(installed), numbers(latest)) else {
        // Not newer
        return false;
    };
    // `7.0` equals `7.0.0`: pad the shorter list with zeros
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    b > a
}
