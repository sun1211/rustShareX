//! Registers the pin-to-screen and image viewer windows (S-PIN-01/02/03, S-VIEW-01) and feeds the capture pipeline's
//! pin step into the pin hub.
//!
//! Original: `PinToScreenForm`, `ImageViewer`. Ported from: `$TS apps/desktop/src/main/{pin-windows,viewer-windows}.ts`.

use crate::logging::Logger;
use std::sync::Arc;
use sx_feature_pin::ui::{PinOptionsWindow, PinStartupWindow, PinWindow};
use sx_feature_pin::{PIN_EN, PinHub, PinPicture};
use sx_feature_tasks::pipeline::{HookError, PipelineHooks};
use sx_feature_tools_data::ocr::ui::{OcrPacksWindow, OcrWindow};
use sx_feature_tools_data::hash::ui::HashWindow;
use sx_feature_tools_data::indexer::ui::IndexerWindow;
use sx_feature_tools_data::metadata::ui::MetadataWindow;
use sx_feature_tools_data::qr::ui::QrWindow;
use sx_feature_tools_data::{DataTools, OcrHost, TOOLS_DATA_EN};
use sx_feature_tools_image::TOOLS_IMAGE_EN;
use sx_feature_tools_image::host::ImageToolsHost;
use sx_feature_tools_image::ui::{AnalyzeOptionsWindow, AnalyzeWindow, RemoverWindow};
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::host::ScreenToolsHost;
use sx_feature_tools_screen::ui::{
    ColorWindow, MouseHighlighterWindow, MouseOverlayWindow, RulerWindow, ScreenPickerWindow,
};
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
    ocr: OcrHost,
    data_tools: DataTools,
    tools_image: ImageToolsHost,
    screen_tools: ScreenToolsHost,
) {
    // A rejected catalog leaves the keys showing as themselves; say so
    for (name, text) in [
        ("pin", PIN_EN),
        ("viewer", VIEWER_EN),
        ("tools-data", TOOLS_DATA_EN),
        ("tools-image", TOOLS_IMAGE_EN),
        ("tools-screen", TOOLS_SCREEN_EN),
    ] {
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
        (ViewportKind::Ocr, Box::new(OcrWindow::new(ocr.clone()))),
        (ViewportKind::OcrPacks, Box::new(OcrPacksWindow::new(ocr))),
        (ViewportKind::QrCode, Box::new(QrWindow::new(data_tools.clone()))),
        (ViewportKind::HashChecker, Box::new(HashWindow::new(data_tools.clone()))),
        (ViewportKind::MetadataTool, Box::new(MetadataWindow::new(data_tools.clone()))),
        (ViewportKind::DirectoryIndexer, Box::new(IndexerWindow::new(data_tools))),
        (
            ViewportKind::AnalyzeImage,
            Box::new(AnalyzeWindow::new(tools_image.clone())),
        ),
        (
            ViewportKind::AnalyzeOptions,
            Box::new(AnalyzeOptionsWindow::new(tools_image.clone())),
        ),
        (
            ViewportKind::BackgroundRemover,
            Box::new(RemoverWindow::new(tools_image)),
        ),
        (
            ViewportKind::ColorPicker,
            Box::new(ColorWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::ScreenColorPicker,
            Box::new(ScreenPickerWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::Ruler,
            Box::new(RulerWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::MouseHighlighter,
            Box::new(MouseHighlighterWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::MouseOverlay,
            Box::new(MouseOverlayWindow::new(screen_tools)),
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
