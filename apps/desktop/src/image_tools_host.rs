//! The desktop edge of the image tools windows (S-TOOL-09, S-TOOL-13): pickers, launcher, clipboard and sound over the
//! platform traits, and the host the windows and the job handlers share.
//!
//! Original: `BackgroundRemoverForm`, `AnalyzeImageForm`. Ported from:
//! `$TS apps/desktop/src/main/{background-remover-host,analyze-host}.ts`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use sx_feature_tools_data::ocr::real::RegionPng;
use sx_feature_tools_image::host::{ImageToolsHost, ToolsImageIo};
use sx_feature_tools_image::real::{PlatformAnalysis, PlatformRemoverFiles, platform_deps};
use sx_platform::bundle::Platform;
use sx_platform::clipboard::Clipboard;
use sx_platform::dialogs::{Dialogs, FileDialogOptions};
use sx_platform::launcher::Launcher;
use sx_platform::sound::{Sound, SoundPlayer};

/// The pickers and system services of the image tools windows.
struct DesktopImageIo {
    region: Arc<dyn RegionPng>,
    dialogs: Arc<dyn Dialogs>,
    launcher: Arc<dyn Launcher>,
    clipboard: Arc<dyn Clipboard>,
    sound: Arc<dyn SoundPlayer>,
}

impl ToolsImageIo for DesktopImageIo {
    fn region_png(&self) -> Option<Vec<u8>> {
        self.region.region_png()
    }

    fn pick_image(&self) -> Option<String> {
        let options = FileDialogOptions {
            title: "Select image".to_owned(),
            directory: None,
            extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"]
                .map(str::to_owned)
                .to_vec(),
            file_name: None,
        };
        // A failed or cancelled dialog is a cancel
        let picked = self.dialogs.open_files(&options).ok()?;
        picked.first().map(|p| p.to_string_lossy().into_owned())
    }

    fn pick_images(&self) -> Vec<String> {
        let options = FileDialogOptions {
            title: "Select images".to_owned(),
            directory: None,
            extensions: ["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff"]
                .map(str::to_owned)
                .to_vec(),
            file_name: None,
        };
        // A failed or cancelled dialog is a cancel
        let picked = self.dialogs.open_files(&options).unwrap_or_default();
        picked.iter().map(|p| p.to_string_lossy().into_owned()).collect()
    }

    fn pick_folder(&self) -> Option<String> {
        let options = FileDialogOptions {
            title: "Select folder".to_owned(),
            directory: None,
            extensions: Vec::new(),
            file_name: None,
        };
        // A failed or cancelled dialog is a cancel
        let picked: Option<PathBuf> = self.dialogs.pick_folder(&options).ok()?;
        picked.map(|p| p.to_string_lossy().into_owned())
    }

    fn pick_save_path(&self, suggested_name: &str) -> Option<String> {
        let options = FileDialogOptions {
            title: "Save image".to_owned(),
            directory: None,
            // The dialog offers the extension of the suggested name (an icon is saved as .ico)
            extensions: vec![
                Path::new(suggested_name)
                    .extension()
                    .map_or_else(|| "png".to_owned(), |e| e.to_string_lossy().into_owned()),
            ],
            file_name: Some(suggested_name.to_owned()),
        };
        // A failed or cancelled dialog is a cancel
        let picked: Option<PathBuf> = self.dialogs.save_file(&options).ok()?;
        picked.map(|p| p.to_string_lossy().into_owned())
    }

    fn open_url(&self, url: &str) {
        let _ = self.launcher.open_url(url);
    }

    fn open_folder(&self, path: &str) {
        let _ = self.launcher.open_path(Path::new(path));
    }

    fn copy_text(&self, text: &str) {
        let _ = self.clipboard.write_text(text);
    }

    fn play_sound(&self) {
        let _ = self.sound.play(&Sound::Builtin("taskCompleted".to_owned()));
    }
}

/// The image tools host over the real platform; Analyze image picks its regions from `region` (the overlay). Models live
/// in `<personal>/Models`; a `-sandbox` run (`sandbox`) has no Models folder.
pub fn build(
    platform: &Platform,
    personal: &Path,
    sandbox: bool,
    (region, options): (Arc<dyn RegionPng>, &crate::tool_options::ToolOptions),
) -> ImageToolsHost {
    let io = DesktopImageIo {
        region,
        dialogs: Arc::clone(&platform.dialogs),
        launcher: Arc::clone(&platform.launcher),
        clipboard: Arc::clone(&platform.clipboard),
        sound: Arc::clone(&platform.sound),
    };
    let mut deps = platform_deps(
        Arc::clone(&platform.fs),
        Arc::clone(&platform.http),
        Arc::clone(&platform.secure_store),
        Arc::clone(&platform.ml),
        personal,
    );
    // The remover's model and device are kept in the settings document, so they survive a restart
    deps.store = Arc::new(options.remover.clone());
    // So are the Analyze image provider, models and prompt; the API keys stay in the secret store
    deps.analysis = Arc::new(
        PlatformAnalysis::new(Arc::clone(&platform.http), Arc::clone(&platform.secure_store))
            .with_options(Arc::new(options.ai.clone())),
    );
    // A sandbox run writes nothing: the Models folder is neither read nor created
    if sandbox {
        deps.files = Arc::new(PlatformRemoverFiles::sandboxed(Arc::clone(&platform.fs)));
    }
    // The window's three behaviour switches are kept in the settings document too
    ImageToolsHost::new(Arc::new(deps), Arc::new(io)).with_behavior_store(Arc::new(options.behavior.clone()))
}
