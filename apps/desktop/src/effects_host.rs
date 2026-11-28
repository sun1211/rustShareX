//! Registers the image effects window (S-FX-01) with the platform handles it needs.
//!
//! Original: `ImageEffectsForm`. Ported from: `$TS apps/desktop/src/main/effects-windows.ts`.

use crate::logging::Logger;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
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
    (
        root.get("ImageEffectPresets").cloned(),
        root.get("SelectedImageEffectPreset").and_then(Value::as_i64),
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
