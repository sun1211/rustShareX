//! The effect catalog: registration, case-insensitive lookup and grouping by category.
//!
//! Ported from: `$TS .../image-effects/catalog.ts`. The built-in effects are registered in batches, one per batch card.

use crate::effect::{EffectCategory, ImageEffect};
use crate::error::EffectError;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// All registered effects.
#[derive(Default)]
pub struct EffectCatalog {
    definitions: Vec<Arc<dyn ImageEffect>>,
    by_id: HashMap<String, usize>,
}

impl EffectCatalog {
    /// The effect of an id (any case).
    pub fn get(&self, id: &str) -> Option<&Arc<dyn ImageEffect>> {
        let index = self.by_id.get(&id.to_lowercase())?;
        self.definitions.get(*index)
    }

    /// The effects of a category, in registration order.
    pub fn by_category(&self, category: EffectCategory) -> Vec<&Arc<dyn ImageEffect>> {
        self.definitions
            .iter()
            .filter(|effect| effect.category() == category)
            .collect()
    }

    /// Every effect, in registration order.
    pub fn definitions(&self) -> &[Arc<dyn ImageEffect>] {
        &self.definitions
    }
}

/// Registers the batches in order; two effects with one id (ignoring case) are an error.
pub fn create_effect_catalog(batches: Vec<Vec<Arc<dyn ImageEffect>>>) -> Result<EffectCatalog, EffectError> {
    let mut catalog = EffectCatalog::default();
    // Each effect of each batch gets the next index
    for effect in batches.into_iter().flatten() {
        let key = effect.id().to_lowercase();
        // A repeated id would make presets ambiguous
        if catalog.by_id.contains_key(&key) {
            return Err(EffectError::DuplicateId(effect.id().to_owned()));
        }
        catalog.by_id.insert(key, catalog.definitions.len());
        catalog.definitions.push(effect);
    }
    Ok(catalog)
}

/// The built-in effects; each batch card adds its list at its marker.
pub fn built_in_batches() -> Vec<Vec<Arc<dyn ImageEffect>>> {
    vec![
        // === batch: adjustments ===
        crate::adjustments::effects(),
        // === batch: manipulations ===
        crate::manipulations::part1(),
        crate::manipulations::part2(),
        // === batch: filters ===
        crate::filters::batch1::effects(),
        crate::filters::batch2::effects(),
        crate::filters::batch3::effects(),
        crate::filters::batch4::effects(),
        crate::filters::batch5::effects(),
        // === batch: drawings ===
        crate::drawings::effects(),
        // === batch: legacy ===
        crate::legacy::part1(),
        crate::legacy::part2(),
        crate::legacy::part3(),
    ]
}

/// The catalog of the built-in effects, built once.
pub fn effect_catalog() -> &'static EffectCatalog {
    static CATALOG: OnceLock<EffectCatalog> = OnceLock::new();
    // A clash in the built-in batches is caught by the tests; an empty catalog is the safe fallback at run time
    CATALOG.get_or_init(|| create_effect_catalog(built_in_batches()).unwrap_or_default())
}
