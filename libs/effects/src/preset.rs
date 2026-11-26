//! Presets and applying effects; the legacy `ImageEffectsLib` entry model.
//!
//! Original: `ImageEffectPreset.ApplyEffects`, effects stored with `$type`.
//! Ported from: `$TS .../image-effects/preset.ts` and `legacy/mapping.ts`.
//! An entry keeps the original `$type`, `Enabled`, `Name` and every other property as plain data, so presets round-trip
//! unchanged, including effects and properties this build does not know.

use crate::catalog::EffectCatalog;
use crate::effect::{EffectCategory, EffectContext, run_effect};
use crate::error::EffectError;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value, bare_type_name};

/// One legacy effect class and its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegacyEffect {
    /// Class name.
    pub type_name: &'static str,
    /// Folder (category) of the original's effect list.
    pub folder: EffectCategory,
}

const fn legacy(type_name: &'static str, folder: EffectCategory) -> LegacyEffect {
    LegacyEffect { type_name, folder }
}

/// The 51 legacy effect classes, in the order of the settings reference.
pub const LEGACY_EFFECTS: &[LegacyEffect] = &[
    legacy("Alpha", EffectCategory::Adjustments),
    legacy("BlackWhite", EffectCategory::Adjustments),
    legacy("Brightness", EffectCategory::Adjustments),
    legacy("Colorize", EffectCategory::Adjustments),
    legacy("Contrast", EffectCategory::Adjustments),
    legacy("Gamma", EffectCategory::Adjustments),
    legacy("Grayscale", EffectCategory::Adjustments),
    legacy("Hue", EffectCategory::Adjustments),
    legacy("Inverse", EffectCategory::Adjustments),
    legacy("MatrixColor", EffectCategory::Adjustments),
    legacy("Polaroid", EffectCategory::Adjustments),
    legacy("ReplaceColor", EffectCategory::Adjustments),
    legacy("Saturation", EffectCategory::Adjustments),
    legacy("SelectiveColor", EffectCategory::Adjustments),
    legacy("Sepia", EffectCategory::Adjustments),
    legacy("DrawBackground", EffectCategory::Drawings),
    legacy("DrawBackgroundImage", EffectCategory::Drawings),
    legacy("DrawBorder", EffectCategory::Drawings),
    legacy("DrawCheckerboard", EffectCategory::Drawings),
    legacy("DrawImage", EffectCategory::Drawings),
    legacy("DrawParticles", EffectCategory::Drawings),
    legacy("DrawText", EffectCategory::Drawings),
    legacy("DrawTextEx", EffectCategory::Drawings),
    legacy("Blur", EffectCategory::Filters),
    legacy("ColorDepth", EffectCategory::Filters),
    legacy("EdgeDetect", EffectCategory::Filters),
    legacy("Emboss", EffectCategory::Filters),
    legacy("GaussianBlur", EffectCategory::Filters),
    legacy("Glow", EffectCategory::Filters),
    legacy("MatrixConvolution", EffectCategory::Filters),
    legacy("MeanRemoval", EffectCategory::Filters),
    legacy("Outline", EffectCategory::Filters),
    legacy("Pixelate", EffectCategory::Filters),
    legacy("RGBSplit", EffectCategory::Filters),
    legacy("Reflection", EffectCategory::Filters),
    legacy("Shadow", EffectCategory::Filters),
    legacy("Sharpen", EffectCategory::Filters),
    legacy("Slice", EffectCategory::Filters),
    legacy("Smooth", EffectCategory::Filters),
    legacy("TornEdge", EffectCategory::Filters),
    legacy("WaveEdge", EffectCategory::Filters),
    legacy("AutoCrop", EffectCategory::Manipulations),
    legacy("Canvas", EffectCategory::Manipulations),
    legacy("Crop", EffectCategory::Manipulations),
    legacy("Flip", EffectCategory::Manipulations),
    legacy("ForceProportions", EffectCategory::Manipulations),
    legacy("Resize", EffectCategory::Manipulations),
    legacy("Rotate", EffectCategory::Manipulations),
    legacy("RoundedCorners", EffectCategory::Manipulations),
    legacy("Scale", EffectCategory::Manipulations),
    legacy("Skew", EffectCategory::Manipulations),
];

const LEGACY_PREFIX: &str = "legacy.";

/// One effect of a preset: a catalog effect (id) or a legacy/unknown entry kept as stored.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetEntry {
    /// Catalog id, `legacy.<Type>` for the 51 legacy classes, or `unknown.<Type>` for a `$type` this build does not have.
    pub effect_id: String,
    /// Disabled effects do not run.
    pub enabled: bool,
    /// User-given name (None when empty).
    pub name: Option<String>,
    /// Every property except `$type`, `Enabled` and `Name`.
    pub params: Object,
    /// Original `$type` string, written back as it was read.
    pub type_name: Option<String>,
    /// Property order of the stored object, so a rewrite keeps it.
    pub key_order: Option<Vec<String>>,
}

impl PresetEntry {
    /// An enabled entry of a catalog effect.
    pub fn new(effect_id: &str, params: Object) -> Self {
        Self {
            effect_id: effect_id.to_owned(),
            enabled: true,
            name: None,
            params,
            type_name: None,
            key_order: None,
        }
    }
}

/// A name and an ordered list of effects.
#[derive(Clone, Debug, PartialEq)]
pub struct ImagePreset {
    /// The preset's name.
    pub name: String,
    /// The effects, in the order they run.
    pub effects: Vec<PresetEntry>,
}

/// The id of a legacy class.
pub fn legacy_effect_id(type_name: &str) -> String {
    format!("{LEGACY_PREFIX}{type_name}")
}

/// Whether an id names a legacy class.
pub fn is_legacy_effect_id(id: &str) -> bool {
    id.starts_with(LEGACY_PREFIX)
}

/// Class name of a `legacy.<Type>` id, or None for other ids.
pub fn legacy_type_of(id: &str) -> Option<&str> {
    id.strip_prefix(LEGACY_PREFIX)
}

/// Whether a class name is one of the 51.
pub fn is_known_legacy_type(type_name: &str) -> bool {
    LEGACY_EFFECTS.iter().any(|effect| effect.type_name == type_name)
}

/// Reads one stored effect object. Anything that is not an object becomes an unknown entry so a rewrite does not drop it.
pub fn preset_entry_from_stored(stored: &Value) -> PresetEntry {
    // Non-objects cannot be interpreted
    let Value::Object(record) = stored else {
        let mut params = Object::new();
        params.insert("value", stored.clone());
        // A non-object entry is kept verbatim as an unknown effect
        return PresetEntry {
            effect_id: "unknown.".to_owned(),
            enabled: true,
            name: None,
            params,
            type_name: None,
            key_order: None,
        };
    };
    let type_name = record.get("$type").and_then(Value::as_str).unwrap_or_default();
    let bare = bare_type_name(type_name);
    let mut params = Object::new();
    // Everything except the three base members is a parameter
    for (key, value) in record.iter() {
        // $type, Enabled and Name are carried in their own fields
        if key != "$type" && key != "Enabled" && key != "Name" {
            params.insert(key, value.clone());
        }
    }
    PresetEntry {
        // A known legacy type maps to its effect id, any other one is kept as unknown
        effect_id: if is_known_legacy_type(bare) {
            legacy_effect_id(bare)
        } else {
            format!("unknown.{bare}")
        },
        // `Enabled` defaults to true; only a stored false disables
        enabled: record.get("Enabled").and_then(Value::as_bool) != Some(false),
        name: record
            .get("Name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .map(str::to_owned),
        params,
        type_name: Some(type_name.to_owned()),
        key_order: Some(record.keys().map(str::to_owned).collect()),
    }
}

/// Writes an entry back as a stored object: stored key order first, new keys after, `Enabled` and `Name` only when not default.
pub fn preset_entry_to_stored(entry: &PresetEntry) -> Object {
    let stored: &[String] = entry.key_order.as_deref().unwrap_or_default();
    let mut values = entry.params.clone();
    // A member that was stored explicitly stays explicit, so an untouched entry rewrites identically
    if !entry.enabled || stored.iter().any(|key| key == "Enabled") {
        values.insert("Enabled", Value::Bool(entry.enabled));
    }
    let named = entry.name.as_deref().is_some_and(|name| !name.is_empty());
    // The name is written when it is set, or when it was in the stored entry
    if named || stored.iter().any(|key| key == "Name") {
        values.insert("Name", Value::String(entry.name.clone().unwrap_or_default()));
    }
    let mut out = Object::new();
    // 1. The type name comes first; a legacy entry made without one gets the original's name so it reads back as legacy
    if let Some(type_name) = &entry.type_name {
        out.insert("$type", Value::String(type_name.clone()));
    } else if let Some(legacy) = legacy_type_of(&entry.effect_id) {
        out.insert(
            "$type",
            Value::String(format!("ShareX.ImageEffectsLib.{legacy}, ShareX.ImageEffectsLib")),
        );
    }
    // 2. Keys in the order they were read; $type was written above and removed keys are skipped
    for key in stored {
        // Skip the type key (written above) and keys that were removed
        if key != "$type"
            && let Some(value) = values.get(key)
        {
            out.insert(key.clone(), value.clone());
        }
    }
    // 3. Keys added since the read
    for (key, value) in values.iter() {
        // Not written yet
        if !out.contains_key(key) {
            out.insert(key, value.clone());
        }
    }
    out
}

/// Reads a preset as stored in settings.
pub fn preset_from_stored(name: &str, effects: &[Value]) -> ImagePreset {
    ImagePreset {
        name: name.to_owned(),
        effects: effects.iter().map(preset_entry_from_stored).collect(),
    }
}

/// Writes a preset in the stored form (`name`, `effects`).
pub fn preset_to_stored(preset: &ImagePreset) -> Value {
    let mut object = Object::new();
    object.insert("name", Value::String(preset.name.clone()));
    object.insert(
        "effects",
        Value::Array(
            preset
                .effects
                .iter()
                .map(|entry| Value::Object(preset_entry_to_stored(entry)))
                .collect(),
        ),
    );
    Value::Object(object)
}

/// Applies one effect with its values resolved against its schema; None for an id the catalog does not know.
pub fn apply_effect(
    catalog: &EffectCatalog,
    effect_id: &str,
    image: &RgbaImage,
    raw_values: Option<&Object>,
    context: &EffectContext,
) -> Result<Option<RgbaImage>, EffectError> {
    // Unknown ids (a newer preset, or a legacy effect not ported yet) cannot be applied
    let Some(effect) = catalog.get(effect_id) else {
        return Ok(None);
    };
    run_effect(effect.as_ref(), image, raw_values, context).map(Some)
}

/// The result of a preset run.
#[derive(Debug)]
pub struct AppliedPreset {
    /// The final picture.
    pub image: RgbaImage,
    /// Ids of enabled entries the catalog does not know.
    pub skipped: Vec<String>,
}

/// Runs the enabled effects in order on a copy; unknown ones are skipped and reported.
pub fn apply_preset(
    catalog: &EffectCatalog,
    preset: &ImagePreset,
    image: &RgbaImage,
    context: &EffectContext,
) -> Result<AppliedPreset, EffectError> {
    let mut result = image.clone();
    let mut skipped = Vec::new();
    // Run the enabled effects one after the other, each on the previous result
    for entry in &preset.effects {
        // Disabled effects do not run
        if !entry.enabled {
            continue;
        }
        // A cancelled preview stops before the next effect
        if context.is_cancelled() {
            break;
        }
        // The effect either produced a new image or is not in the catalog
        match apply_effect(catalog, &entry.effect_id, &result, Some(&entry.params), context)? {
            Some(next) => result = next,
            // Unknown effect: leave the image as it is and report it
            None => skipped.push(entry.effect_id.clone()),
        }
    }
    Ok(AppliedPreset {
        image: result,
        skipped,
    })
}
