//! Preset files: where the `.sxie` packages and their assets live, packaging a preset and importing a package.
//!
//! Original: `ImageEffectPackager` and `ImageEffectsForm` (package, import). Ported from:
//! `$TS packages/core/src/services/image-effects-service.ts` (`packagerDefaults`, `packagePreset`, `importPackage`).
//! Files go through the platform's `FileSystem`, so the rules run on the in-memory one in tests.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_effects::{EffectError, ImagePreset, export_preset_package, import_preset_package};
use sx_platform::fs::FileSystem;
use sx_sharex_json::Value;
use sx_zip_safe::{SxieAsset, SxieErrorCode, is_image_file_name, is_path_in_folder};

/// The path properties of the legacy effects that read a picture or a folder; a package may only point inside the
/// image effects folder.
const PATH_PROPERTIES: [(&str, &str); 3] = [
    ("legacy.DrawImage", "ImageLocation"),
    ("legacy.DrawBackgroundImage", "ImageFilePath"),
    ("legacy.DrawParticles", "ImageFolder"),
];

/// The suggested paths of the packager dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackagerDefaults {
    /// The folder whose pictures go into the package.
    pub assets_folder: String,
    /// The package file.
    pub output: String,
    /// The image effects folder, which the packages and their assets live in.
    pub effects_folder: String,
}

/// What came of a packaging request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackStatus {
    /// The package was written.
    Created,
    /// The assets folder is not inside the image effects folder.
    AssetsOutside,
    /// No package path was given.
    NoOutput,
    /// The package exists and overwriting was not asked for.
    Exists,
    /// Reading the assets or writing the package failed.
    Failed,
}

/// The image effects folder and the files below it.
#[derive(Clone)]
pub struct EffectsFiles {
    fs: Arc<dyn FileSystem>,
    folder: PathBuf,
}

/// A file name that is safe on every platform.
fn get_safe_name(name: &str) -> String {
    // Path separators and reserved characters would leave the folder
    name.trim()
        .chars()
        // Only act when the condition holds
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect()
}

/// A path as the text the dialog shows (forward slashes, like the stored paths).
fn get_text(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

impl EffectsFiles {
    /// The files below `folder`.
    #[must_use]
    pub fn new(fs: Arc<dyn FileSystem>, folder: impl Into<PathBuf>) -> Self {
        Self {
            fs,
            folder: folder.into(),
        }
    }

    /// The image effects folder as text.
    #[must_use]
    pub fn folder(&self) -> String {
        get_text(&self.folder)
    }

    /// The assets folder and the package path suggested for a preset name.
    #[must_use]
    pub fn defaults(&self, preset_name: &str) -> PackagerDefaults {
        let name = get_safe_name(preset_name);
        PackagerDefaults {
            assets_folder: get_text(&self.folder.join(&name)),
            output: get_text(&self.folder.join(format!("{name}.sxie"))),
            effects_folder: get_text(&self.folder),
        }
    }

    /// Writes `preset` and the pictures of `assets_folder` as a package at `output`.
    pub fn package(
        &self,
        preset: &ImagePreset,
        assets_folder: &str,
        output: &str,
        overwrite: bool,
    ) -> PackStatus {
        // Without a target there is nothing to write
        if output.trim().is_empty() {
            return PackStatus::NoOutput;
        }
        // Pictures from anywhere else would leak files that are not the effects' own
        if !assets_folder.trim().is_empty() && !is_path_in_folder(assets_folder, &self.folder()) {
            return PackStatus::AssetsOutside;
        }
        // An existing package is only replaced on request
        if !overwrite && self.fs.stat(Path::new(output)).is_ok() {
            return PackStatus::Exists;
        }
        let mut assets = Vec::new();
        // No assets folder (or an empty one) makes a package of the preset alone
        if !assets_folder.trim().is_empty() {
            let root = Path::new(assets_folder);
            let prefix = root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.collect(root, &prefix, &mut assets);
        }
        // Without a value there is nothing to do
        let Ok(bytes) = export_preset_package(preset, &assets) else {
            // Leave early: nothing more to do here
            return PackStatus::Failed;
        };
        // The write is all-or-nothing, so a failed run leaves no half package
        match self.fs.write_atomic(Path::new(output), &bytes, false) {
            Ok(()) => PackStatus::Created,
            Err(_) => PackStatus::Failed,
        }
    }

    /// Reads the pictures below `dir` into `out`, named relative to the assets folder's parent.
    fn collect(&self, dir: &Path, prefix: &str, out: &mut Vec<SxieAsset>) {
        // An unreadable or missing folder has no assets
        let Ok(entries) = self.fs.list(dir) else {
            return;
        };
        // Folders are walked, pictures are read, everything else is not part of a package
        for entry in entries {
            let name = format!("{prefix}/{}", entry.name);
            let path = dir.join(&entry.name);
            // Only act when the condition holds
            if entry.is_dir {
                self.collect(&path, &name, out);
            } else if is_image_file_name(&entry.name) {
                // A file that cannot be read is left out rather than failing the package
                if let Ok(data) = self.fs.read(&path) {
                    out.push(SxieAsset { name, data });
                }
            }
        }
    }

    /// Reads a package: the preset with unsafe paths blanked; its assets are unpacked into the effects folder.
    pub fn import(&self, package: &Path) -> Result<ImagePreset, &'static str> {
        // An unreadable file is reported like a file that is no archive
        let bytes = self.fs.read(package).map_err(|_| "not-a-zip")?;
        let imported = import_preset_package(&bytes).map_err(|error| reject_code(&error))?;
        // Assets land below the effects folder, never over an existing file and never outside it
        for asset in &imported.assets {
            let safe = !asset.name.split('/').any(|part| part == ".." || part.is_empty());
            let target = self.folder.join(&asset.name);
            // Only act when the condition holds
            if safe && self.fs.stat(&target).is_err() {
                // A failed write only loses that picture
                let _ = self.fs.write_atomic(&target, &asset.data, false);
            }
        }
        let mut preset = imported.preset;
        self.sanitize(&mut preset);
        Ok(preset)
    }

    /// Blanks the picture and folder properties that point outside the image effects folder.
    pub fn sanitize(&self, preset: &mut ImagePreset) {
        let folder = self.folder();
        // Visit each item in turn
        for entry in &mut preset.effects {
            // Only the three legacy effects that read files have such a property
            for (id, key) in PATH_PROPERTIES {
                // Only act when the condition holds
                if entry.effect_id != id {
                    continue;
                }
                // A path that is not inside the folder is dropped; the effect then draws nothing
                let outside = match entry.params.get(key) {
                    Some(Value::String(path)) => !path.is_empty() && !is_path_in_folder(path, &folder),
                    _ => false,
                };
                // Only act when the condition holds
                if outside {
                    entry.params.insert(key, Value::String(String::new()));
                }
            }
        }
    }
}

/// The short code that names why a package was refused (shown to the user and used by the tests).
fn reject_code(error: &EffectError) -> &'static str {
    // One code per refusal; every variant is listed so a new one must choose its code
    match error {
        EffectError::Package(source) => match source.code {
            SxieErrorCode::NotAZip => "not-a-zip",
            SxieErrorCode::UnsafePath => "unsafe-path",
            SxieErrorCode::TooLarge => "too-large",
            SxieErrorCode::NonImageAsset => "non-image-asset",
            SxieErrorCode::NoConfig => "no-config",
            SxieErrorCode::InvalidConfig => "invalid-config",
            SxieErrorCode::WriteFailed => "write-failed",
        },
        EffectError::PackageConfig(_) => "invalid-config",
        EffectError::NoEffects => "no-effects",
        EffectError::DuplicateId(_)
        | EffectError::EnumDefaultMissing { .. }
        | EffectError::Apply(_)
        | EffectError::Raster(_) => "failed",
    }
}
