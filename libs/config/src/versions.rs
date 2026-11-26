//! Version comparison and upgrade detection for the migrations (flow 02 §9).
//!
//! Original: `Helpers.CompareVersion`, `Helpers.IsUpgrade`-style checks in `ApplicationConfig`/`SettingManager`.
//! Ported from: `$TS packages/core/src/features/settings/versions.ts`.

/// The four numeric components of a version; missing or non-numeric components count as 0 (like `parseInt || 0`).
fn components(version: &str) -> [u64; 4] {
    let mut parts = [0_u64; 4];
    // Only the first four dot-separated components take part
    for (slot, text) in parts.iter_mut().zip(version.split('.')) {
        // Read the leading digits only (`15rc1` is 15)
        let digits: String = text.trim().chars().take_while(char::is_ascii_digit).collect();
        *slot = digits.parse().unwrap_or(0);
    }
    parts
}

/// Compares two versions: -1 when `a` is older, 0 when equal, 1 when newer.
pub fn compare_versions(a: &str, b: &str) -> i32 {
    // Lexicographic over the four components
    match components(a).cmp(&components(b)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// A file with no stored version is a first run (nothing to migrate).
pub fn is_first_run(stored: Option<&str>) -> bool {
    stored.is_none_or(str::is_empty)
}

/// The stored version is older than the running one.
pub fn is_upgrade(stored: Option<&str>, current: &str) -> bool {
    match stored {
        // A first run is not an upgrade
        None | Some("") => false,
        Some(stored) => compare_versions(stored, current) < 0,
    }
}

/// The file is being upgraded and was written at or before `version` (the migration for `version` still applies).
pub fn is_upgrade_from(stored: Option<&str>, current: &str, version: &str) -> bool {
    // `is_upgrade` guarantees a stored version
    is_upgrade(stored, current) && stored.is_some_and(|stored| compare_versions(stored, version) <= 0)
}
