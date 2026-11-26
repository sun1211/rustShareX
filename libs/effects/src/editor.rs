//! Editing a list of image effect presets and the stored forms of the legacy property editors.
//!
//! Original: `ImageEffectsViewModel.cs` (new / remove / duplicate / move presets; add / remove / duplicate / move / clear
//! effects) and `ImageEffectOptionsPanel.axaml.cs`. Ported from: `$TS .../image-effects/preset-editor.ts`.
//! Pure functions over immutable data: the window keeps the state and saves the result.

use crate::error::EffectError;
use crate::helpers::{
    Gradient, GradientMode, parse_stored_color, parse_whole, read_gradient, two_color_gradient,
};
use crate::params::number_value;
use crate::preset::{ImagePreset, PresetEntry, legacy_type_of};
use sx_color::Rgba;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

/// Original: `Strings.ImageEffectsWindow_Unnamed_preset`.
pub const UNNAMED_PRESET: &str = "Unnamed preset";

/// Which way a move goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Towards the start of the list.
    Up,
    /// Towards the end of the list.
    Down,
}

/// The target index of a move, or None at the end of the list.
fn move_target(selected: usize, len: usize, direction: Direction) -> Option<usize> {
    let target = match direction {
        Direction::Up => selected.checked_sub(1)?,
        Direction::Down => selected.checked_add(1)?,
    };
    // Already at the end of the list
    (target < len).then_some(target)
}

/// The preset combo's text: the name, or "Unnamed preset" for a blank one.
pub fn preset_display_name(preset: &ImagePreset) -> String {
    // A blank name shows the placeholder
    if preset.name.trim().is_empty() {
        return UNNAMED_PRESET.to_owned();
    }
    preset.name.clone()
}

/// The list and the selected preset.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetsState {
    /// The presets.
    pub presets: Vec<ImagePreset>,
    /// Index of the selected one.
    pub selected: usize,
}

fn empty_preset() -> ImagePreset {
    ImagePreset {
        name: String::new(),
        effects: Vec::new(),
    }
}

/// An empty list gets one empty preset; the selection is clamped.
pub fn normalize_presets(state: &PresetsState) -> PresetsState {
    // A list is never empty: an empty one is replaced by a single blank preset
    let presets = if state.presets.is_empty() {
        vec![empty_preset()]
    } else {
        state.presets.clone()
    };
    let selected = state.selected.min(presets.len().saturating_sub(1));
    PresetsState { presets, selected }
}

/// Original `NewPreset`: an empty preset at the end, selected.
pub fn add_preset(state: &PresetsState) -> PresetsState {
    let mut presets = state.presets.clone();
    presets.push(empty_preset());
    PresetsState {
        selected: presets.len().saturating_sub(1),
        presets,
    }
}

/// Original `RemovePreset`: the next takes the place (the last when it was last); an empty list gets a new preset.
pub fn remove_preset(state: &PresetsState) -> PresetsState {
    let presets: Vec<ImagePreset> = state
        .presets
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != state.selected)
        .map(|(_, p)| p.clone())
        .collect();
    let selected = state.selected.min(presets.len().saturating_sub(1));
    normalize_presets(&PresetsState { presets, selected })
}

/// Original `DuplicatePreset`: a deep copy at the end, selected.
pub fn duplicate_preset(state: &PresetsState) -> PresetsState {
    // Nothing selected
    let Some(source) = state.presets.get(state.selected) else {
        return state.clone();
    };
    let mut presets = state.presets.clone();
    presets.push(source.clone());
    PresetsState {
        selected: presets.len().saturating_sub(1),
        presets,
    }
}

/// Original `MovePreset`: one place up or down; the selection follows the preset.
pub fn move_preset(state: &PresetsState, direction: Direction) -> PresetsState {
    // Already at the end of the list
    let Some(target) = move_target(state.selected, state.presets.len(), direction) else {
        return state.clone();
    };
    let mut presets = state.presets.clone();
    presets.swap(state.selected, target);
    PresetsState {
        presets,
        selected: target,
    }
}

/// Replaces the selected preset.
pub fn update_selected_preset(
    state: &PresetsState,
    change: impl Fn(&ImagePreset) -> ImagePreset,
) -> PresetsState {
    let presets = state
        .presets
        .iter()
        .enumerate()
        .map(|(index, preset)| {
            // Only the selected preset is changed; every other one is copied as it is
            if index == state.selected {
                change(preset)
            } else {
                preset.clone()
            }
        })
        .collect();
    PresetsState {
        presets,
        selected: state.selected,
    }
}

/// Original `PresetName` setter.
pub fn rename_preset(state: &PresetsState, name: &str) -> PresetsState {
    update_selected_preset(state, |preset| ImagePreset {
        name: name.to_owned(),
        effects: preset.effects.clone(),
    })
}

/// The effects of one preset and the selected one.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectsState {
    /// The effects.
    pub effects: Vec<PresetEntry>,
    /// Index of the selected one, if any.
    pub selected: Option<usize>,
}

/// A fresh entry for a catalog effect: default values, the original's `$type` for legacy classes.
pub fn new_entry_for(effect_id: &str) -> PresetEntry {
    let type_name = legacy_type_of(effect_id)
        .map(|name| format!("ShareX.ImageEffectsLib.{name}, ShareX.ImageEffectsLib"));
    PresetEntry {
        effect_id: effect_id.to_owned(),
        enabled: true,
        name: None,
        params: Object::new(),
        type_name,
        key_order: Some(Vec::new()),
    }
}

/// Original `AddEffect`: inserted after the selected effect (at the end when none), and selected.
pub fn add_effect(state: &EffectsState, entry: PresetEntry) -> EffectsState {
    // After the selection, else at the end
    let index = state
        .selected
        .map_or(state.effects.len(), |selected| selected.saturating_add(1))
        .min(state.effects.len());
    let mut effects = state.effects.clone();
    effects.insert(index, entry);
    EffectsState {
        effects,
        selected: Some(index),
    }
}

/// Original `RemoveEffect`: the next takes the selection (the last when it was last); none left selects nothing.
pub fn remove_effect(state: &EffectsState) -> EffectsState {
    // Nothing selected
    let Some(selected) = state.selected else {
        return state.clone();
    };
    let effects: Vec<PresetEntry> = state
        .effects
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != selected)
        .map(|(_, e)| e.clone())
        .collect();
    // With nothing left there is no selection to keep
    let selected = if effects.is_empty() {
        None
    } else {
        Some(selected.min(effects.len().saturating_sub(1)))
    };
    EffectsState { effects, selected }
}

/// Original `DuplicateEffect`: a copy right after the selected one.
pub fn duplicate_effect(state: &EffectsState) -> EffectsState {
    // Nothing selected
    let Some(source) = state.selected.and_then(|selected| state.effects.get(selected)) else {
        return state.clone();
    };
    add_effect(state, source.clone())
}

/// Original `ClearEffects`.
pub fn clear_effects() -> EffectsState {
    EffectsState {
        effects: Vec::new(),
        selected: None,
    }
}

/// Original `MoveEffect`.
pub fn move_effect(state: &EffectsState, direction: Direction) -> EffectsState {
    // Nothing selected, or already at the end of the list
    let Some(selected) = state.selected else {
        return state.clone();
    };
    // A move past either end of the list is a no-op
    let Some(target) = move_target(selected, state.effects.len(), direction) else {
        // Nothing to swap with: hand back the state unchanged
        return state.clone();
    };
    let mut effects = state.effects.clone();
    effects.swap(selected, target);
    EffectsState {
        effects,
        selected: Some(target),
    }
}

/// Changes one entry.
pub fn update_entry(
    state: &EffectsState,
    index: usize,
    change: impl Fn(&PresetEntry) -> PresetEntry,
) -> EffectsState {
    let effects = state
        .effects
        .iter()
        .enumerate()
        // Only the entry at `index` is changed; the others are copied as they are
        .map(|(i, entry)| if i == index { change(entry) } else { entry.clone() })
        .collect();
    EffectsState {
        effects,
        selected: state.selected,
    }
}

/// One property of an entry (the stored form of the value).
pub fn set_entry_param(entry: &PresetEntry, key: &str, value: Value) -> PresetEntry {
    let mut next = entry.clone();
    next.params.insert(key, value);
    next
}

/// The list text of an effect: its given name, else the effect's name, else the id without its prefix.
pub fn effect_display_name(entry: &PresetEntry, definition_name: Option<&str>) -> String {
    // A name given by the user wins
    if let Some(name) = entry.name.as_deref().filter(|name| !name.is_empty()) {
        return name.to_owned();
    }
    // Then the catalog's name
    if let Some(name) = definition_name {
        return name.to_owned();
    }
    // Last, the id after its first dot
    entry
        .effect_id
        .split_once('.')
        .map_or_else(|| entry.effect_id.clone(), |(_, rest)| rest.to_owned())
}

/// A colour in the converter text: `R, G, B`, or `A, R, G, B` when not opaque.
pub fn format_stored_color(color: Rgba) -> String {
    // Opaque colours leave the alpha out
    if color.a == 255 {
        return format!("{}, {}, {}", color.r, color.g, color.b);
    }
    format!("{}, {}, {}, {}", color.a, color.r, color.g, color.b)
}

/// The colour of a stored value, or the fallback.
pub fn stored_color_or(stored: &Value, fallback: Rgba) -> Rgba {
    parse_stored_color(stored).unwrap_or(fallback)
}

/// Reads `x, y` / `l, t, r, b` text as integers; None when the count or a number is wrong.
pub fn parse_int_list(text: &Value, count: usize) -> Option<Vec<i64>> {
    // Only text carries a list
    let Value::String(text) = text else {
        return None;
    };
    let parsed: Option<Vec<i64>> = text.split(',').map(|part| parse_whole(part.trim())).collect();
    // The count must match
    parsed.filter(|numbers| numbers.len() == count)
}

/// The converter text of an integer list.
pub fn format_int_list(values: &[i64]) -> String {
    values.iter().map(i64::to_string).collect::<Vec<_>>().join(", ")
}

/// Stored form of a gradient (Original: `GradientInfo` JSON).
pub fn gradient_to_stored(gradient: &Gradient) -> Value {
    // Each stop is stored as a `{Color, Location}` object
    let colors = gradient
        .colors
        .iter()
        .map(|stop| {
            let mut item = Object::new();
            item.insert("Color", Value::String(format_stored_color(stop.color)));
            item.insert("Location", number_value(stop.location));
            Value::Object(item)
        })
        .collect();
    let mut object = Object::new();
    object.insert("Type", Value::String(gradient.mode.name().to_owned()));
    object.insert("Colors", Value::Array(colors));
    Value::Object(object)
}

/// The gradient of a stored value, or the black-to-white default (Original: `new GradientInfo()`).
pub fn gradient_from_stored(stored: Option<&Value>) -> Gradient {
    let fallback = two_color_gradient(
        GradientMode::Vertical,
        Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 255,
        },
        Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
    );
    // Nothing stored: the default
    let Some(stored) = stored else {
        return fallback;
    };
    let mut holder = Object::new();
    holder.insert("g", stored.clone());
    read_gradient(&holder, "g", fallback)
}

/// Original `ImageGradientMode` member names.
pub const GRADIENT_MODE_NAMES: [&str; 4] = GradientMode::NAMES;

type Point = (f64, f64);

/// Point in a polygon by ray casting (even-odd).
fn inside(polygon: &[Point], x: f64, y: f64) -> bool {
    let mut result = false;
    let mut previous = polygon.last().copied();
    // Toggle for every edge the ray to the right crosses
    for &(xi, yi) in polygon {
        // The first vertex has no previous one, so it closes no edge yet
        if let Some((xj, yj)) = previous {
            // An edge crosses the horizontal line through y to the right of x
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                result = !result;
            }
        }
        previous = Some((xi, yi));
    }
    result
}

/// Original `CreateSampleImage`: 720 x 480 dark background with a three-faced hexagon in the accent colours.
pub fn create_sample_image() -> Result<RgbaImage, EffectError> {
    const WIDTH: usize = 720;
    const HEIGHT: usize = 480;
    let size = 200.0;
    let left = (WIDTH as f64 - size) / 2.0;
    let top = (HEIGHT as f64 - size) / 2.0;
    let (cx, cy) = (left + size / 2.0, top + size / 2.0);
    // A hexagon with a point on top, inscribed in the square
    let hex: [Point; 6] = [
        (cx, top),
        (left + size, top + size * 0.25),
        (left + size, top + size * 0.75),
        (cx, top + size),
        (left, top + size * 0.75),
        (left, top + size * 0.25),
    ];
    let centre = (cx, cy);
    let faces: [([Point; 4], [u8; 3]); 3] = [
        ([hex[0], hex[1], centre, hex[5]], [97, 149, 244]),
        ([hex[5], centre, hex[3], hex[4]], [62, 131, 242]),
        ([hex[1], hex[2], hex[3], centre], [57, 117, 213]),
    ];
    let mut data = Vec::with_capacity(WIDTH * HEIGHT * 4);
    // Paint every pixel: the diagonal background gradient, then the face that contains it
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let t = (x as f64 / WIDTH as f64 + y as f64 / HEIGHT as f64) / 2.0;
            // JavaScript `Math.round` rounds halves up
            let shade = (39.0 - 3.0 * t + 0.5).floor() as u8;
            let mut color = [shade; 3];
            // The first face that contains the pixel centre paints it
            if let Some((_, face_color)) = faces
                .iter()
                .find(|(polygon, _)| inside(polygon, x as f64 + 0.5, y as f64 + 0.5))
            {
                color = *face_color;
            }
            data.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    Ok(RgbaImage::new(WIDTH as u32, HEIGHT as u32, data)?)
}
