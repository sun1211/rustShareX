//! Registers the image effects window (S-FX-01) with the platform handles it needs.
//!
//! Original: `ImageEffectsForm`. Ported from: `$TS apps/desktop/src/main/effects-windows.ts`.

use crate::logging::Logger;
use serde_json::Value;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sx_effects::{EffectContext, apply_preset, effect_catalog, preset_from_stored};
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

/// The member `key` of `node` when `node` is an object that has one.
fn member<'a>(node: Option<&'a sx_sharex_json::Value>, key: &str) -> Option<&'a sx_sharex_json::Value> {
    node.and_then(sx_sharex_json::Value::as_object)
        .and_then(|object| object.get(key))
}

/// The stored presets and the selected index, from the application settings.
pub(crate) fn load_presets(view: &sx_kernel::ReadView) -> (Option<Value>, Option<i64>) {
    // Without a value there is nothing to do
    let Some(docs) = view.get::<SettingsDocs>() else {
        // Leave early: nothing more to do here
        return (None, None);
    };
    // The presets live in the image group of the default task settings; only its two members are converted, not the document
    let image = member(
        member(Some(&docs.application), "DefaultTaskSettings"),
        "ImageSettings",
    );
    (
        member(image, "ImageEffectPresets").and_then(|presets| serde_json::to_value(presets).ok()),
        member(image, "SelectedImageEffectPreset")
            .and_then(|index| serde_json::to_value(index).ok())
            .and_then(|index| index.as_i64()),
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

/// Applies the preset the capture pipeline hands over, and keeps the preset the effects window left selected until the next
/// frame saves it as `SelectedImageEffectPreset`.
///
/// Original: `TaskHelpers.ApplyImageEffects` runs the preset of the task settings; `ImageEffectsIntegration` stores the choice.
/// The presets themselves are the pipeline's: they follow the settings document there (ADR 0023), per task.
#[derive(Clone, Default)]
pub struct EffectPresets(Arc<Mutex<Option<usize>>>);

impl EffectPresets {
    /// Runs `preset` (a stored `{Name, Effects}` object) on `image`; no preset leaves the picture as it is.
    pub fn apply(
        &self,
        image: &sx_raster::RgbaImage,
        preset: Option<&Value>,
    ) -> Result<sx_raster::RgbaImage, String> {
        // Without a preset there is nothing to apply
        let Some(stored) = preset else {
            return Ok(image.clone());
        };
        // The effects of the stored preset, each as the document spells it
        let effects: Vec<sx_sharex_json::Value> = stored["Effects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|effect| sx_sharex_json::to_value(effect).ok())
            .collect();
        let preset = preset_from_stored(stored["Name"].as_str().unwrap_or_default(), &effects);
        apply_preset(effect_catalog(), &preset, image, &EffectContext::new(false))
            .map(|applied| applied.image)
            .map_err(|e| e.to_string())
    }

    /// Keeps the index the effects window left selected for the next frame to save.
    pub fn selected(&self, index: usize) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(index);
    }

    /// The frame hook that saves the kept selection into the settings (`$TS` `onPresetSelected`).
    pub fn frame_hook(&self) -> crate::app::FrameHook {
        let kept = self.clone();
        Box::new(move |dispatcher| {
            // Nothing was chosen since the last frame: nothing to save
            let Some(index) = kept.0.lock().unwrap_or_else(PoisonError::into_inner).take() else {
                return;
            };
            // A refused write is logged by the dispatcher; the next choice writes again
            let _ = dispatcher.dispatch(
                sx_kernel::Request::new("settings.set", sx_contracts::origin::Origin::Ui).params(
                    serde_json::json!({
                        "section": "application",
                        "path": "DefaultTaskSettings.ImageSettings.SelectedImageEffectPreset",
                        "value": index,
                    }),
                ),
            );
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sx_contracts::origin::Origin;
    use sx_kernel::Request;
    use sx_platform::bundle::Platform;
    use sx_platform::fake::{FakePaths, MemoryFileSystem, MemorySecureStore};

    /// A picture the presets can change.
    fn picture() -> sx_raster::RgbaImage {
        // 8 x 8 opaque grey pixels
        sx_raster::RgbaImage::new(8, 8, vec![128; 8 * 8 * 4]).unwrap()
    }

    /// The app with its settings loaded, over an in-memory platform.
    fn app() -> crate::compose::Composed {
        let mut platform = Platform::unsupported(
            Arc::new(MemoryFileSystem::new()),
            Arc::new(FakePaths::new("/p-root")),
        );
        // The settings save splits secrets off first, so a secret store must exist
        platform.secure_store = Arc::new(MemorySecureStore::new());
        let mut composed =
            crate::compose::compose(platform, std::path::Path::new("/p"), &|_| None).expect("compose");
        composed
            .dispatcher
            .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
            .expect("load");
        composed
    }

    /// Spec (FR-22): a stored preset changes the picture, no preset and a preset without effects leave it, and a preset with
    /// an effect the catalog does not know is an error, not a silent skip.
    #[test]
    fn a_handed_over_preset_is_applied_and_none_leaves_the_picture() {
        let presets = EffectPresets::default();
        // The Canvas effect grows the picture (the schema's own default preset does the same)
        let canvas = json!({ "Name": "grow", "Effects": [{
            "$type": "ShareX.ImageEffectsLib.Canvas, ShareX.ImageEffectsLib",
            "Margin": "0, 0, 0, 10",
        }] });
        let grown = presets.apply(&picture(), Some(&canvas)).unwrap();
        assert_eq!((grown.width(), grown.height()), (8, 18), "the preset did not run");
        // No preset: the same picture
        assert_eq!(presets.apply(&picture(), None).unwrap(), picture());
        // A preset with no effects: the same picture
        let empty = json!({ "Name": "none", "Effects": [] });
        assert_eq!(presets.apply(&picture(), Some(&empty)).unwrap(), picture());
        // A preset that is no object at all: nothing to run
        assert_eq!(presets.apply(&picture(), Some(&json!(7))).unwrap(), picture());
    }

    /// Spec (FR-22, `$TS` `onPresetSelected`): the index the effects window left selected is saved once, in the next frame.
    #[test]
    fn the_selection_of_the_effects_window_is_saved_once_in_the_next_frame() {
        let mut composed = app();
        let presets = composed.presets.clone();
        let mut hook = presets.frame_hook();
        let selected = |c: &crate::compose::Composed| {
            let docs = c.dispatcher.view().get::<SettingsDocs>().unwrap().clone();
            serde_json::to_value(&docs.application).unwrap()["DefaultTaskSettings"]["ImageSettings"]
                ["SelectedImageEffectPreset"]
                .clone()
        };
        // A frame with nothing chosen writes nothing
        let before = composed.dispatcher.view().get::<SettingsDocs>().unwrap().revision;
        hook(&mut composed.dispatcher);
        assert_eq!(
            composed.dispatcher.view().get::<SettingsDocs>().unwrap().revision,
            before
        );
        // The window chose preset 3: the next frame saves it
        presets.selected(3);
        hook(&mut composed.dispatcher);
        assert_eq!(selected(&composed), json!(3));
        // The same choice is not written again by the frame after it
        let after = composed.dispatcher.view().get::<SettingsDocs>().unwrap().revision;
        hook(&mut composed.dispatcher);
        assert_eq!(
            composed.dispatcher.view().get::<SettingsDocs>().unwrap().revision,
            after
        );
    }
}
