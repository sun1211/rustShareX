//! `.sxie` packages: a preset and its picture assets, and the reader that resolves asset paths inside a package.
//!
//! Original: `ImageEffectPackager` and the particle / image effects that read files of the effects folder.
//! Ported from: `$TS .../image-effects/package-assets.ts` and `package.ts`. The zip rules live in `sx-zip-safe`.

use crate::effect::EffectAssetReader;
use crate::error::EffectError;
use crate::preset::{ImagePreset, preset_entry_from_stored, preset_entry_to_stored};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use sx_raster::RgbaImage;
use sx_sharex_json::{Object, Value, WriteOptions, read_json, write_json};
use sx_zip_safe::{SXIE_MAX_TOTAL_BYTES, SxieAsset, SxiePackage, read_sxie, write_sxie};

/// Decodes the bytes of one picture; None when they are no picture.
pub type ImageDecoder = Arc<dyn Fn(&[u8]) -> Option<RgbaImage> + Send + Sync>;

/// A normalised path: trimmed, forward slashes, no trailing slash, lower case.
fn normalize(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// Reads the assets of a package by the paths the effects store (the original stores absolute Windows paths).
pub struct PackageAssetReader {
    /// Normalised entry name with its asset.
    assets: Vec<(String, SxieAsset)>,
    decoder: ImageDecoder,
    /// Decoded pictures by asset index; an unreadable one is cached as None.
    cache: Mutex<HashMap<usize, Option<RgbaImage>>>,
}

impl PackageAssetReader {
    /// A reader with a given decoder.
    pub fn new(assets: Vec<SxieAsset>, decoder: ImageDecoder) -> Self {
        let assets = assets
            .into_iter()
            .map(|asset| (normalize(&asset.name), asset))
            .collect();
        Self {
            assets,
            decoder,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// A reader that decodes with `sx-codecs` (orientation is not applied).
    pub fn with_codecs(assets: Vec<SxieAsset>) -> Self {
        Self::new(
            assets,
            Arc::new(|bytes: &[u8]| sx_codecs::decode_image(bytes, false).ok()),
        )
    }

    /// The index of the asset a path names: the longest entry that equals the path or ends it after a slash.
    fn find(&self, path: &str) -> Option<usize> {
        let wanted = normalize(path);
        let mut best: Option<(usize, usize)> = None;
        // Check every entry; the longest match is the most specific one
        for (index, (key, _)) in self.assets.iter().enumerate() {
            let matches = wanted == *key || wanted.ends_with(&format!("/{key}"));
            // A longer match replaces a shorter one
            if matches && best.is_none_or(|(_, length)| key.len() > length) {
                best = Some((index, key.len()));
            }
        }
        best.map(|(index, _)| index)
    }
}

impl EffectAssetReader for PackageAssetReader {
    fn read_image(&self, path: &str) -> Option<RgbaImage> {
        let index = self.find(path)?;
        // A poisoned lock only loses the cache
        let Ok(mut cache) = self.cache.lock() else {
            return self
                .assets
                .get(index)
                .and_then(|(_, asset)| (self.decoder)(&asset.data));
        };
        // Decode once per asset, however often it is asked for
        if let Some(cached) = cache.get(&index) {
            return cached.clone();
        }
        let decoded = self
            .assets
            .get(index)
            .and_then(|(_, asset)| (self.decoder)(&asset.data));
        cache.insert(index, decoded.clone());
        decoded
    }

    fn list_image_files(&self, folder: &str) -> Vec<String> {
        let wanted = normalize(folder);
        let mut files = Vec::new();
        // Only pictures directly inside the folder
        for (key, asset) in &self.assets {
            // Top-level entries have no folder
            let Some((parent, _)) = key.rsplit_once('/') else {
                continue;
            };
            let is_picture = key.ends_with(".png") || key.ends_with(".jpg") || key.ends_with(".jpeg");
            // The folder path names the entry's folder by equality or by its tail
            if is_picture && (wanted == parent || wanted.ends_with(&format!("/{parent}"))) {
                files.push(asset.name.clone());
            }
        }
        files
    }
}

/// A preset with the assets that came with it.
#[derive(Debug)]
pub struct ImportedPackage {
    /// The preset.
    pub preset: ImagePreset,
    /// The picture assets.
    pub assets: Vec<SxieAsset>,
}

/// Writes a preset and its assets as a `.sxie` package (`Config.json` with `Name` and `Effects`).
pub fn export_preset_package(preset: &ImagePreset, assets: &[SxieAsset]) -> Result<Vec<u8>, EffectError> {
    // Every entry is written back in its stored (original-compatible) form
    let effects = preset
        .effects
        .iter()
        .map(|entry| Value::Object(preset_entry_to_stored(entry)))
        .collect();
    let mut config = Object::new();
    config.insert("Name", Value::String(preset.name.clone()));
    config.insert("Effects", Value::Array(effects));
    let config_json = write_json(&Value::Object(config), WriteOptions::default())
        .map_err(|error| EffectError::PackageConfig(error.to_string()))?;
    Ok(write_sxie(&SxiePackage {
        config_json,
        assets: assets.to_vec(),
    })?)
}

/// Reads a `.sxie` package; the zip rules refuse unsafe ones, a package without effects is ignored like the original does.
pub fn import_preset_package(bytes: &[u8]) -> Result<ImportedPackage, EffectError> {
    let package = read_sxie(bytes, SXIE_MAX_TOTAL_BYTES)?;
    let parsed =
        read_json(&package.config_json).map_err(|error| EffectError::PackageConfig(error.to_string()))?;
    // The configuration must be an object
    let Value::Object(config) = parsed else {
        return Err(EffectError::PackageConfig(
            "Config.json is not an object".to_owned(),
        ));
    };
    // Both spellings of the members are read
    let effects = config
        .get("Effects")
        .or_else(|| config.get("effects"))
        .and_then(Value::as_array)
        .unwrap_or_default();
    // A preset without effects is not imported
    if effects.is_empty() {
        return Err(EffectError::NoEffects);
    }
    let name = config
        .get("Name")
        .or_else(|| config.get("name"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    Ok(ImportedPackage {
        preset: ImagePreset {
            name: name.to_owned(),
            effects: effects.iter().map(preset_entry_from_stored).collect(),
        },
        assets: package.assets,
    })
}
