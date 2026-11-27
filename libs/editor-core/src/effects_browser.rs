//! The editor's effect browser as data (Original: `EffectBrowserPanel` / `EffectBrowserViewModel`).
//!
//! Ported from: `$TS packages/core/src/features/editor/effects-browser.ts`. Which effects show under which header for a search
//! text and the recent and favourite lists, and which entries are the editor's own image operations.

use sx_effects::{EffectCatalog, EffectCategory, is_legacy_effect_id};

/// A header of the browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserGroupId {
    /// Recently applied effects.
    Recent,
    /// Favourites.
    Favorites,
    /// A category of the catalog.
    Category(EffectCategory),
}

/// What the browser shows of one effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserEffect {
    /// Effect id.
    pub id: String,
    /// Shown name.
    pub name: String,
    /// Tooltip.
    pub description: String,
    /// The catalog group.
    pub category: EffectCategory,
}

/// One header with its effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserGroup {
    /// The header.
    pub id: BrowserGroupId,
    /// Its effects.
    pub effects: Vec<BrowserEffect>,
}

/// Display order of the category groups (after Recent and Favorites).
const CATEGORY_ORDER: [EffectCategory; 4] = [
    EffectCategory::Adjustments,
    EffectCategory::Manipulations,
    EffectCategory::Drawings,
    EffectCategory::Filters,
];

/// Effects of the browser that are the editor's own image operations (they transform annotations too).
pub const OPERATION_EFFECTS: [(&str, &str); 10] = [
    ("resize_image", "resize-image"),
    ("resize_canvas", "resize-canvas"),
    ("rotate_90_clockwise", "rotate-cw"),
    ("rotate_90_counter_clockwise", "rotate-ccw"),
    ("rotate_180", "rotate-180"),
    ("rotate_custom_angle", "rotate-custom"),
    ("flip_horizontal", "flip-h"),
    ("flip_vertical", "flip-v"),
    ("auto_crop_image", "auto-crop"),
    ("crop_image", "crop-tool"),
];

/// Original: `editorEffectsOf`: the catalog without the legacy classes.
fn editor_effects(catalog: &EffectCatalog) -> Vec<BrowserEffect> {
    catalog
        .definitions()
        .iter()
        .filter(|e| !is_legacy_effect_id(e.id()))
        .map(|e| BrowserEffect {
            id: e.id().to_string(),
            name: e.name().to_string(),
            description: e.description().to_string(),
            category: e.category(),
        })
        .collect()
}

/// The groups for a search text. Recent and favourites keep the stored order and list only effects that exist; with a search
/// text only the matching effects remain and groups left empty disappear.
#[must_use]
pub fn build_effect_browser(
    catalog: &EffectCatalog,
    recent: &[String],
    favorites: &[String],
    query: &str,
) -> Vec<BrowserGroup> {
    let all = editor_effects(catalog);
    let needle = query.trim().to_lowercase();
    // A search keeps name or description matches
    let keep = |effects: Vec<BrowserEffect>| -> Vec<BrowserEffect> {
        // With no search text every effect stays
        if needle.is_empty() {
            // Skip filtering
            return effects;
        }
        effects
            .into_iter()
            .filter(|e| {
                e.name.to_lowercase().contains(&needle) || e.description.to_lowercase().contains(&needle)
            })
            .collect()
    };
    // Stored ids in stored order, unknown ones skipped
    let listed = |ids: &[String]| -> Vec<BrowserEffect> {
        ids.iter()
            .filter_map(|id| all.iter().find(|e| e.id.eq_ignore_ascii_case(id)).cloned())
            .collect()
    };
    let mut groups = vec![
        BrowserGroup {
            id: BrowserGroupId::Recent,
            effects: keep(listed(recent)),
        },
        BrowserGroup {
            id: BrowserGroupId::Favorites,
            effects: keep(listed(favorites)),
        },
    ];
    // One group per category, in the fixed display order
    for category in CATEGORY_ORDER {
        let in_category = all.iter().filter(|e| e.category == category).cloned().collect();
        groups.push(BrowserGroup {
            id: BrowserGroupId::Category(category),
            effects: keep(in_category),
        });
    }
    // Recent and favourites stay visible while empty; searching hides every empty group
    if needle.is_empty() {
        groups
    } else {
        groups.into_iter().filter(|g| !g.effects.is_empty()).collect()
    }
}

/// Number of effects the search counts ("Search image effects... (232)").
#[must_use]
pub fn searchable_effect_count(catalog: &EffectCatalog) -> usize {
    editor_effects(catalog).len()
}
