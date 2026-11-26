//! Image effects framework (in progress, R3-04).
//!
//! Original: ShareX.ImageEffectsLib. Ported from: `$TS packages/core/src/features/image-effects`.
#![forbid(unsafe_code)]

mod catalog;
mod editor;
mod effect;
mod error;
pub mod helpers;
mod package;
mod params;
mod preset;

pub use catalog::{EffectCatalog, built_in_batches, create_effect_catalog, effect_catalog};
pub use editor::*;
pub use effect::{
    ApplyFn, EffectAssetReader, EffectCategory, EffectContext, EffectSpec, ExecutionMode, ImageEffect,
    browser_label, define_effect, has_parameters,
};
pub use error::EffectError;
pub use package::{
    ImageDecoder, ImportedPackage, PackageAssetReader, export_preset_package, import_preset_package,
};
pub use params::*;
pub use preset::*;
