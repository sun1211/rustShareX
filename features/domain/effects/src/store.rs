//! The presets as the settings keep them: `ImageEffectPresets` (a list of `{Name, Effects}`) and
//! `SelectedImageEffectPreset`.
//!
//! Original: `TaskSettingsImage.ImageEffectPresets` / `SelectedImageEffectPreset`. Ported from:
//! `$TS packages/core/src/services/image-effects-service.ts` (`loadPresets`, `savePresets`).

use sx_effects::{ImagePreset, PresetsState, normalize_presets, preset_entry_to_stored, preset_from_stored};
use sx_sharex_json::{Eol, Value, WriteOptions, read_json, write_json};

/// A plain JSON value as the sharex-json value the effects library reads (`None` for text it cannot read).
fn get_stored(plain: &serde_json::Value) -> Option<Value> {
    read_json(&plain.to_string()).ok()
}

/// A sharex-json value as plain JSON.
fn get_plain(stored: &Value) -> Option<serde_json::Value> {
    let text = write_json(stored, WriteOptions { eol: Eol::Lf }).ok()?;
    serde_json::from_str(&text).ok()
}

/// The presets of the settings; a missing or malformed list is one empty preset, the selection is clamped.
#[must_use]
pub fn presets_from_settings(list: Option<&serde_json::Value>, selected: Option<i64>) -> PresetsState {
    let mut presets = Vec::new();
    // A list that is no array has no presets
    for item in list.and_then(serde_json::Value::as_array).into_iter().flatten() {
        let name = item.get("Name").and_then(serde_json::Value::as_str).unwrap_or("");
        let effects: Vec<Value> = item
            .get("Effects")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(get_stored)
            .collect();
        presets.push(preset_from_stored(name, &effects));
    }
    // A negative or absent selection is the first preset
    let selected = usize::try_from(selected.unwrap_or(0)).unwrap_or(0);
    normalize_presets(&PresetsState { presets, selected })
}

/// One preset as the settings keep it.
fn get_preset_value(preset: &ImagePreset) -> serde_json::Value {
    let effects: Vec<serde_json::Value> = preset
        .effects
        .iter()
        .filter_map(|entry| get_plain(&Value::Object(preset_entry_to_stored(entry))))
        .collect();
    serde_json::json!({ "Name": preset.name, "Effects": effects })
}

/// The settings values of a state: the list and the selected index.
#[must_use]
pub fn presets_to_settings(state: &PresetsState) -> (serde_json::Value, usize) {
    let list = state.presets.iter().map(get_preset_value).collect();
    (serde_json::Value::Array(list), state.selected)
}
