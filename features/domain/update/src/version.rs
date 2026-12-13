//! Version parsing and order for release tags (`v1.2.3`, `1.2.0-beta.1`).
//!
//! Original: `System.Version` compare in `GitHubUpdateManager`. Ported from: desktop `updater.ts` (electron-updater uses
//! semver order; a pre-release precedes its release).

use std::cmp::Ordering;

/// One dot-separated pre-release identifier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Ident {
    /// Numeric identifiers sort before text ones, as in semver.
    Num(u64),
    /// Anything else, compared as text.
    Text(String),
}

/// A parsed version: up to four numeric parts and the pre-release identifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: [u64; 4],
    pre: Vec<Ident>,
}

impl Version {
    /// Parses `1.2.3`, `v1.2.3.4`, `1.2.0-beta.1` and `1.2.0+build`; anything else is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        // A leading `v` is part of a tag, not of the version.
        let body = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
        // Build metadata never takes part in the order.
        let body = body.split('+').next().unwrap_or(body);
        // The pre-release starts at the first dash.
        let (numbers, pre_text) = match body.split_once('-') {
            Some((n, p)) => (n, Some(p)),
            None => (body, None),
        };
        let mut core = [0_u64; 4];
        // Each dot-separated part must be a number; at most four exist.
        for (count, part) in numbers.split('.').enumerate() {
            // More than four parts is not a version.
            if count >= core.len() {
                return None;
            }
            core[count] = part.parse::<u64>().ok()?;
        }
        // Each dot-separated identifier is a number or text.
        let pre = match pre_text {
            // An empty pre-release after the dash is junk.
            Some("") => return None,
            Some(p) => p
                .split('.')
                // Numeric or text: the comparison differs; an empty identifier (`beta..1`) is junk.
                .map(|id| match (id.is_empty(), id.parse::<u64>()) {
                    // A hole between dots is not a version.
                    (true, _) => None,
                    // Numeric identifiers compare as numbers.
                    (false, Ok(n)) => Some(Ident::Num(n)),
                    (false, Err(_)) => Some(Ident::Text(id.to_owned())),
                })
                .collect::<Option<Vec<_>>>()?,
            None => Vec::new(),
        };
        Some(Self { core, pre })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        // The numeric parts decide first.
        let by_core = self.core.cmp(&other.core);
        // Equal cores: a version without pre-release is newer than one with.
        match (by_core, self.pre.is_empty(), other.pre.is_empty()) {
            (Ordering::Equal, true, false) => Ordering::Greater,
            (Ordering::Equal, false, true) => Ordering::Less,
            (Ordering::Equal, _, _) => self.pre.cmp(&other.pre),
            (other_order, _, _) => other_order,
        }
    }
}

/// True when `latest` parses, `current` parses and `latest` is the newer one. Junk is never newer.
pub fn is_newer(latest: &str, current: &str) -> bool {
    // Both must be real versions: an unparsable tag must not trigger an update prompt.
    match (Version::parse(latest), Version::parse(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}
