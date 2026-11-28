//! Registers the pin-to-screen and image viewer windows (S-PIN-01/02/03, S-VIEW-01) and feeds the capture pipeline's
//! pin step into the pin hub.
//!
//! Original: `PinToScreenForm`, `ImageViewer`. Ported from: `$TS apps/desktop/src/main/{pin-windows,viewer-windows}.ts`.

use crate::logging::Logger;
use std::sync::Arc;
use sx_feature_pin::ui::{PinOptionsWindow, PinStartupWindow, PinWindow};
use sx_feature_pin::{PIN_EN, PinHub, PinPicture};
use sx_feature_tasks::pipeline::{HookError, PipelineHooks};
use sx_feature_viewer::ui::ViewerWindow;
use sx_feature_viewer::{VIEWER_EN, ViewerHub};
use sx_platform::dialogs::Dialogs;
use sx_platform::fs::FileSystem;
use sx_raster::RgbaImage;
use sx_shell::{Shell, ViewportKind};

/// Pipeline hooks of the desktop: the after-capture pin step opens a pinned window.
pub struct PinHooks {
    hub: PinHub,
    presets: crate::effects_host::EffectPresets,
}

impl PinHooks {
    /// Hooks that pin into `hub` and apply the selected effect preset of `presets`.
    pub fn new(hub: PinHub, presets: crate::effects_host::EffectPresets) -> Self {
        Self { hub, presets }
    }
}

impl PipelineHooks for PinHooks {
    fn effects(&self, image: &RgbaImage) -> Result<Option<RgbaImage>, HookError> {
        // The selected preset's result replaces the picture
        self.presets.apply(image).map(Some).map_err(HookError::Failed)
    }

    fn pin(&self, image: &RgbaImage) -> Result<(), HookError> {
        // A picture without pixels cannot be pinned
        let picture = PinPicture::new(image.width(), image.height(), Arc::new(image.data().to_vec()))
            .ok_or(HookError::Unavailable)?;
        self.hub.pin_picture(picture, None);
        Ok(())
    }
}

/// What the windows work through.
pub struct ImagePlatform {
    /// The file system the pictures are read from.
    pub fs: Arc<dyn FileSystem>,
    /// The file pickers.
    pub dialogs: Arc<dyn Dialogs>,
}

/// Adds the catalogs and the contents of the pin and viewer viewports.
pub fn install_image_windows(
    shell: &mut Shell,
    log: &Logger,
    platform: ImagePlatform,
    pin: PinHub,
    viewer: ViewerHub,
) {
    // A rejected catalog leaves the keys showing as themselves; say so
    for (name, text) in [("pin", PIN_EN), ("viewer", VIEWER_EN)] {
        // A catalog that fails to load only costs its texts, not the window
        if let Err(error) = shell.i18n_mut().add_resource("en", name, text) {
            log.info(&format!("i18n {name}: {error}"));
        }
    }
    let contents: Vec<(ViewportKind, Box<dyn sx_shell::windows::WindowContent>)> = vec![
        (ViewportKind::Pin, Box::new(PinWindow::new(pin.clone()))),
        (
            ViewportKind::PinStartup,
            Box::new(PinStartupWindow::new(pin.clone(), Arc::clone(&platform.dialogs))),
        ),
        (ViewportKind::PinOptions, Box::new(PinOptionsWindow::new(pin))),
        (
            ViewportKind::Viewer,
            Box::new(ViewerWindow::new(viewer, platform.fs, platform.dialogs)),
        ),
    ];
    // One content per viewport
    for (kind, content) in contents {
        // A window that cannot register is logged and the rest still install
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("image window content: {error}"));
        }
    }
}
