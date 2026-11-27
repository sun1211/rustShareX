//! Effect browser lists (Original: recent / favourite effects of the effects browser).

/// Most recent effects remembered.
pub const MAX_RECENT_EFFECTS: usize = 10;

/// Effects offered as quick buttons.
pub const QUICK_EFFECT_IDS: [&str; 8] = [
    "black_and_white",
    "invert",
    "sepia",
    "polaroid",
    "edge_detect",
    "emboss",
    "mean_removal",
    "smooth",
];

/// Case-insensitive id comparison used by every list.
fn same_id(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Puts `id` first, drops an earlier entry of the same id and keeps at most ten.
#[must_use]
pub fn push_recent(recent: &[String], id: &str) -> Vec<String> {
    let mut out = vec![id.to_string()];
    out.extend(recent.iter().filter(|r| !same_id(r, id)).cloned());
    out.truncate(MAX_RECENT_EFFECTS);
    out
}

/// Removes `id` from the recent list.
#[must_use]
pub fn remove_recent(recent: &[String], id: &str) -> Vec<String> {
    recent.iter().filter(|r| !same_id(r, id)).cloned().collect()
}

/// Adds the effect to the favourites, or removes it when it is already there.
#[must_use]
pub fn toggle_favorite(favorites: &[String], id: &str) -> Vec<String> {
    // Already a favourite: remove it
    if favorites.iter().any(|f| same_id(f, id)) {
        return favorites.iter().filter(|f| !same_id(f, id)).cloned().collect();
    }
    // Otherwise append it
    let mut out = favorites.to_vec();
    out.push(id.to_string());
    out
}
