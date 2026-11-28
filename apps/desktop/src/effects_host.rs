//! Registers the image effects window (S-FX-01) with the platform handles it needs.
//!
//! Original: `ImageEffectsForm`. Ported from: `$TS apps/desktop/src/main/effects-windows.ts`.

use crate::logging::Logger;
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sx_effects::{EffectContext, ImagePreset, apply_preset, effect_catalog, preset_from_stored};
use sx_feature_effects::EFFECTS_EN;
use sx_feature_effects::host::PlatformHost;
use sx_feature_effects::service::EffectsFiles;
use sx_feature_effects::ui::EffectsWindow;
use sx_feature_settings::state::SettingsDocs;
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::Dialogs;
use sx_platform::fs::FileSystem;
use sx_platform::launcher::Launcher;
use sx_shell::{Shell, ViewportKind};

/// The platform handles the window works through.
pub struct EffectsPlatform {
    /// Files.
    pub fs: Arc<dyn FileSystem>,
    /// File and folder pickers.
    pub dialogs: Arc<dyn Dialogs>,
    /// The clipboard.
    pub clipboard: Arc<dyn Clipboard>,
    /// Opens folders and pages.
    pub launcher: Arc<dyn Launcher>,
    /// The temporary folder results are staged in.
    pub temp: std::path::PathBuf,
}

/// The stored presets and the selected index, from the application settings.
fn load_presets(view: &sx_kernel::ReadView) -> (Option<Value>, Option<i64>) {
    // Without a value there is nothing to do
    let Some(docs) = view.get::<SettingsDocs>() else {
        // Leave early: nothing more to do here
        return (None, None);
    };
    let root = serde_json::to_value(&docs.application).unwrap_or(Value::Null);
    // The presets live in the image group of the default task settings
    let image = root.pointer("/DefaultTaskSettings/ImageSettings");
    (
        image.and_then(|i| i.get("ImageEffectPresets")).cloned(),
        image
            .and_then(|i| i.get("SelectedImageEffectPreset"))
            .and_then(Value::as_i64),
    )
}

/// Adds the catalog and the content of the `ImageEffects` viewport.
pub fn install_effects_window(shell: &mut Shell, log: &Logger, platform: EffectsPlatform, personal: &Path) {
    // A rejected catalog leaves the keys showing as themselves; say so
    if let Err(error) = shell.i18n_mut().add_resource("en", "effects", EFFECTS_EN) {
        log.info(&format!("i18n effects: {error}"));
    }
    let files = EffectsFiles::new(Arc::clone(&platform.fs), personal.join("ImageEffects"));
    let host = PlatformHost::new(
        files,
        platform.fs,
        platform.dialogs,
        platform.clipboard,
        platform.launcher,
        platform.temp,
    );
    let window = EffectsWindow::new(Arc::new(host), Arc::new(load_presets));
    // One content per viewport
    if let Err(error) = shell
        .windows_mut()
        .register(ViewportKind::ImageEffects, Box::new(window))
    {
        log.info(&format!("image effects content: {error}"));
    }
}

/// The presets of the settings and the selected one, kept for the capture pipeline's AddImageEffects step.
///
/// Original: `TaskHelpers.ApplyImageEffects` reads `ImageEffectPresets[SelectedImageEffectPreset]` of the task settings.
#[derive(Clone, Default)]
pub struct EffectPresets(Arc<Mutex<(Vec<ImagePreset>, usize)>>);

impl EffectPresets {
    /// Replaces the kept presets with those of the application settings document.
    fn load(&self, root: &Value) {
        let image = &root["DefaultTaskSettings"]["ImageSettings"];
        let mut presets = Vec::new();
        // Each stored preset is a name and its effect list
        for stored in image["ImageEffectPresets"].as_array().into_iter().flatten() {
            let effects: Vec<sx_sharex_json::Value> = stored["Effects"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|e| sx_sharex_json::to_value(e).ok())
                .collect();
            presets.push(preset_from_stored(
                stored["Name"].as_str().unwrap_or_default(),
                &effects,
            ));
        }
        let selected = image["SelectedImageEffectPreset"]
            .as_u64()
            .and_then(|i| usize::try_from(i).ok())
            .unwrap_or(0);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = (presets, selected);
    }

    /// Runs the selected preset on `image`; no preset leaves the picture as it is.
    pub fn apply(&self, image: &sx_raster::RgbaImage) -> Result<sx_raster::RgbaImage, String> {
        let guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Without a selected preset there is nothing to apply
        let Some(preset) = guard.0.get(guard.1) else {
            return Ok(image.clone());
        };
        apply_preset(effect_catalog(), preset, image, &EffectContext::new(false))
            .map(|applied| applied.image)
            .map_err(|e| e.to_string())
    }

    /// The frame hook that keeps the presets in step with the settings.
    pub fn frame_hook(&self) -> crate::app::FrameHook {
        let kept = self.clone();
        Box::new(move |dispatcher| {
            // Before the first load there are no presets
            let view = dispatcher.view();
            // No settings documents yet: nothing to read
            let Some(docs) = view.get::<SettingsDocs>() else {
                // Wait for the first frame that has them
                return;
            };
            // A document that cannot be serialised leaves the presets alone
            if let Ok(root) = serde_json::to_value(&docs.application) {
                kept.load(&root);
            }
        })
    }
}
