//! Builds a legacy effect: id `legacy.<Type>`, parameters keep the original PascalCase property names and stored forms.
//!
//! Ported from: `$TS image-effects/legacy/define.ts` (the shown name follows the original's `Description` attribute or
//! `Helpers.GetProperName`, which the `$TS` approximated).

use crate::{
    EffectCategory, EffectContext, EffectError, EffectParam, EffectSpec, ImageEffect, LegacyKind,
    define_effect, legacy_effect_id, legacy_param,
};
use std::sync::Arc;
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value};

/// The body of a legacy effect.
pub(crate) type LegacyBody =
    Arc<dyn Fn(&RgbaImage, &Object, &EffectContext) -> Result<RgbaImage, EffectError> + Send + Sync>;

/// Original: `Helpers.GetProperName` — a space before every capital (and before the first digit of a number), the rest lower case.
pub(crate) fn proper_name(name: &str) -> String {
    let mut text = String::with_capacity(name.len() + 4);
    let mut number = false;
    // Walk the characters; a capital or the start of a number begins a new word
    for (index, c) in name.chars().enumerate() {
        // A capital (or the first digit of a number) after the first character opens a new lower-cased word
        if index > 0 && (c.is_uppercase() || (!number && c.is_numeric())) {
            text.push(' ');
            text.extend(c.to_lowercase());
        } else {
            text.push(c);
        }
        number = c.is_numeric();
    }
    text
}

/// What a legacy class needs to be registered.
pub(crate) struct LegacySpec<'a> {
    /// Class name of the original (the `$type` of a stored entry).
    pub type_name: &'a str,
    /// The shown name (the `Description` attribute of the class, else `proper_name`).
    pub name: &'a str,
    /// Tooltip.
    pub description: &'a str,
    /// The stored properties.
    pub parameters: Vec<EffectParam>,
    /// The body.
    pub apply: LegacyBody,
}

/// Builds the catalog definition of one legacy class.
pub(crate) fn define_legacy(category: EffectCategory, spec: LegacySpec<'_>) -> Arc<dyn ImageEffect> {
    define_effect(
        category,
        EffectSpec {
            id: legacy_effect_id(spec.type_name),
            name: spec.name.to_owned(),
            icon_key: "wand".to_owned(),
            description: spec.description.to_owned(),
            parameters: spec.parameters,
            execution_mode: None,
            apply: spec.apply,
        },
    )
}

/// A property of the original with its label made the way the original does (`GetProperName` of the property name).
pub(crate) fn property(
    kind: LegacyKind,
    key: &str,
    default_value: Value,
    description: Option<&str>,
) -> EffectParam {
    legacy_param(kind, key, &proper_name(key), default_value, description, None)
}
