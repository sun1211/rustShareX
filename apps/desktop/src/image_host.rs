//! Registers the pin-to-screen and image viewer windows (S-PIN-01/02/03, S-VIEW-01) and feeds the capture pipeline's
//! pin step into the pin hub.
//!
//! Original: `PinToScreenForm`, `ImageViewer`. Ported from: `$TS apps/desktop/src/main/{pin-windows,viewer-windows}.ts`.

use crate::logging::Logger;
use std::path::Path;
use std::sync::{Arc, Weak};
use sx_feature_actions::ExternalProgram;
use sx_feature_actions::run::{RunEnv, run_all};
use sx_feature_pin::ui::{PinOptionsWindow, PinStartupWindow, PinWindow};
use sx_feature_pin::{PIN_EN, PinHub, PinPicture};
use sx_feature_tasks::pipeline::{HookError, Pipeline, PipelineHooks};
use sx_feature_tools_data::hash::ui::HashWindow;
use sx_feature_tools_data::indexer::ui::IndexerWindow;
use sx_feature_tools_data::metadata::ui::MetadataWindow;
use sx_feature_tools_data::ocr::ui::{OcrPacksWindow, OcrWindow};
use sx_feature_tools_data::qr::ui::QrWindow;
use sx_feature_tools_data::{DataTools, OcrHost, TOOLS_DATA_EN};
use sx_feature_tools_image::TOOLS_IMAGE_EN;
use sx_feature_tools_image::host::ImageToolsHost;
use sx_feature_tools_image::tools::Tool;
use sx_feature_tools_image::ui::{AnalyzeOptionsWindow, AnalyzeWindow, RemoverWindow, ToolWindow};
use sx_feature_tools_screen::TOOLS_SCREEN_EN;
use sx_feature_tools_screen::host::ScreenToolsHost;
use sx_feature_tools_screen::ui::{
    BorderlessWindow, ClipboardViewerWindow, ColorWindow, InspectWindow, MonitorTestWindow,
    MouseHighlighterWindow, MouseOverlayWindow, NetworkMonitorWindow, RulerWindow, ScreenPickerWindow,
};
use sx_feature_viewer::ui::ViewerWindow;
use sx_feature_viewer::{VIEWER_EN, ViewerHub};
use sx_platform::dialogs::Dialogs;
use sx_platform::fs::FileSystem;
use sx_platform::process::ProcessRunner;
use sx_raster::RgbaImage;
use sx_shell::{Shell, ViewportKind};

/// Pipeline hooks of the desktop: the after-capture pin step opens a pinned window.
pub struct PinHooks {
    hub: PinHub,
    presets: crate::effects_host::EffectPresets,
    printer: Arc<dyn sx_platform::print::Printer>,
    actions: Option<ActionsRun>,
    tools: Option<AfterCaptureTools>,
}

/// The tool hosts the after-capture steps "Recognize text (OCR)", "Analyze image" and "Scan QR code" open their windows
/// through: the same hosts the Tools menu opens (R-12).
#[derive(Clone)]
pub struct AfterCaptureTools {
    /// The OCR tool: silent mode recognizes at once, otherwise its window opens on the picture.
    pub ocr: OcrHost,
    /// The QR, hash, metadata and indexer tools.
    pub data_tools: DataTools,
    /// The image tools (Analyze image among them).
    pub image_tools: ImageToolsHost,
}

/// The PNG bytes of a picture, for the windows that take a picture as a file's bytes.
fn png_of(image: &RgbaImage) -> Result<Vec<u8>, HookError> {
    // An encoder failure is the step's failure
    let result = sx_codecs::encode_png(image, &sx_codecs::PngOptions::default())
        .map_err(|e| HookError::Failed(e.to_string()))?;
    // Without a size limit the bytes are always there
    result
        .bytes
        .ok_or_else(|| HookError::Failed("the picture could not be encoded".to_owned()))
}

/// What the "Perform actions" step runs the user's programs with: the platform's files and processes, and the pipeline whose
/// settings hold the Actions list (`DefaultTaskSettings.ExternalPrograms`, which the runtime settings hook keeps current).
struct ActionsRun {
    fs: Arc<dyn FileSystem>,
    process: Arc<dyn ProcessRunner>,
    // Weak: the pipeline owns these hooks, so a strong handle would keep both alive for ever
    pipeline: Weak<Pipeline>,
    // Says that a program did not run
    say: Box<dyn Fn(&str) + Send + Sync>,
}

/// What the user is told when programs of the "Perform actions" step did not run.
const ACTIONS_FAILED: &str =
    "A program of your actions was not found or could not be started. Check it in Task settings.";

impl ActionsRun {
    /// Runs the active programs of the settings on `path`; the file the task continues with, `None` when the programs left
    /// a different file that is gone (the task ends quietly, `image-task-service.ts:363-376`).
    ///
    /// Original: `WorkerTask.PerformActions` over `ExternalProgram.Run`. Ported from: `$TS` `actions-service.ts` `runAll`.
    fn run(&self, path: &str) -> Result<Option<String>, HookError> {
        // Without the pipeline there are no settings to take the list from
        let Some(pipeline) = self.pipeline.upgrade() else {
            return Err(HookError::Unavailable);
        };
        // The list as the settings document spells it; an entry that is not a program is left out, it cannot run
        let programs: Vec<ExternalProgram> = pipeline
            .settings()
            .external_programs
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
            .collect();
        // The program path is used as written (the Actions feature of the catalog does the same)
        let env = RunEnv {
            fs: self.fs.as_ref(),
            process: self.process.as_ref(),
            expand: &|program| program.to_owned(),
        };
        // A missing program, one that cannot start or one that writes nothing leaves the file as it is (never an error)
        let run = run_all(&env, &programs, path);
        // The task goes on without them, but the user set them up and has to know
        if run.failed > 0 {
            (self.say)(ACTIONS_FAILED);
        }
        // The programs made a different file and it is not there: nothing is left to go on with
        if run.changed && self.fs.stat(Path::new(&run.file_path)).is_err() {
            return Ok(None);
        }
        // The file the last program left; the capture itself when none changed it
        Ok(Some(run.file_path))
    }
}

impl PinHooks {
    /// Hooks that pin into `hub`, apply the effect preset the pipeline hands over through `presets` and print through `printer`.
    pub fn new(
        hub: PinHub,
        presets: crate::effects_host::EffectPresets,
        printer: Arc<dyn sx_platform::print::Printer>,
    ) -> Self {
        Self {
            hub,
            presets,
            printer,
            actions: None,
            tools: None,
        }
    }

    /// The same hooks that also open the OCR, Analyze image and QR windows of the after-capture steps.
    pub fn with_tools(mut self, tools: AfterCaptureTools) -> Self {
        self.tools = Some(tools);
        self
    }

    /// The same hooks that also run the Actions list of `pipeline`'s settings with the platform's files and processes.
    pub fn with_actions(
        mut self,
        fs: Arc<dyn FileSystem>,
        process: Arc<dyn ProcessRunner>,
        pipeline: &Arc<Pipeline>,
        say: Box<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        self.actions = Some(ActionsRun {
            fs,
            process,
            pipeline: Arc::downgrade(pipeline),
            say,
        });
        self
    }
}

impl PipelineHooks for PinHooks {
    fn effects(
        &self,
        image: &RgbaImage,
        preset: Option<&serde_json::Value>,
    ) -> Result<Option<RgbaImage>, HookError> {
        // The result of the preset the pipeline picked replaces the picture
        self.presets
            .apply(image, preset)
            .map(Some)
            .map_err(HookError::Failed)
    }

    fn effect_preset_selected(&self, index: usize) {
        // The next frame saves the choice as the selected preset
        self.presets.selected(index);
    }

    fn pin(&self, image: &RgbaImage) -> Result<(), HookError> {
        // A picture without pixels cannot be pinned
        let picture = PinPicture::new(image.width(), image.height(), Arc::new(image.data().to_vec()))
            .ok_or(HookError::Unavailable)?;
        self.hub.pin_picture(picture, None);
        Ok(())
    }

    fn run_actions(&self, path: &str) -> Result<Option<String>, HookError> {
        // Hooks built without the platform pieces cannot run a program: the step is skipped
        let Some(actions) = &self.actions else {
            return Err(HookError::Unavailable);
        };
        actions.run(path)
    }

    fn ocr(&self, image: &RgbaImage, file_path: Option<&str>) -> Result<(), HookError> {
        // Hooks built without the tool hosts cannot read text: the step is skipped
        let tools = self.tools.as_ref().ok_or(HookError::Unavailable)?;
        // Silent mode recognizes at once (copy and `.txt` beside the file); otherwise the window opens on the picture
        tools.ocr.start(png_of(image)?, file_path);
        Ok(())
    }

    fn analyze(&self, image: &RgbaImage, file_path: Option<&str>) -> Result<(), HookError> {
        // Hooks built without the tool hosts cannot open the window: the step is skipped
        let tools = self.tools.as_ref().ok_or(HookError::Unavailable)?;
        // The window shows the file's name; a picture that was not saved is the "Captured region"
        let name = file_path
            .and_then(|path| path.rsplit(['/', '\\']).next())
            .unwrap_or("Captured region");
        tools
            .image_tools
            .hub()
            .open_analyze(Some(png_of(image)?), name, file_path.map(str::to_owned));
        Ok(())
    }

    fn scan_qr(&self, path: &str) -> Result<(), HookError> {
        // Hooks built without the tool hosts cannot open the window: the step is skipped
        let tools = self.tools.as_ref().ok_or(HookError::Unavailable)?;
        // The QR window understands this argument: it decodes the file as soon as it opens
        tools.data_tools.hub().open(
            sx_feature_tools_data::data_tools::hub::Tool::Qr,
            Some(format!("scan:file:{path}")),
        );
        Ok(())
    }

    fn print(&self, image: &RgbaImage) -> Result<(), HookError> {
        // The OS printer takes straight pixels
        let picture = sx_contracts::image::RgbaImage {
            width: image.width(),
            height: image.height(),
            data: image.data().into(),
        };
        // The workflow prints without asking: default printer, one copy, fitted, turned to the page
        let settings = sx_platform::print::PrintSettings {
            printer: None,
            copies: 1,
            landscape: image.width() > image.height(),
            fit_to_page: true,
        };
        self.printer
            .print(&picture, &settings)
            .map_err(|e| HookError::Failed(e.to_string()))
    }
}

/// What the windows work through.
pub struct ImagePlatform {
    /// The file system the pictures are read from.
    pub fs: Arc<dyn FileSystem>,
    /// The file pickers.
    pub dialogs: Arc<dyn Dialogs>,
}

/// The feature hubs and hosts the image, pin, viewer and tool windows draw from.
pub struct ImageHubs {
    /// The pinned pictures.
    pub pin: PinHub,
    /// The image viewer.
    pub viewer: ViewerHub,
    /// The OCR tool.
    pub ocr: OcrHost,
    /// The QR, hash, metadata and indexer tools.
    pub data_tools: DataTools,
    /// The image tools (combiner, splitter, resizer, analyzer, …).
    pub tools_image: ImageToolsHost,
    /// The screen tools (colour picker, ruler, …).
    pub screen_tools: ScreenToolsHost,
    /// The settings form the mouse highlighter window holds (a page of the Task settings).
    pub highlighter_form: sx_feature_tools_screen::ui::window::FormFn,
}

/// Adds the catalogs and the contents of the pin and viewer viewports.
pub fn install_image_windows(shell: &mut Shell, log: &Logger, platform: ImagePlatform, hubs: ImageHubs) {
    // Take the hubs apart once; every window below owns the clone it needs
    let ImageHubs {
        pin,
        viewer,
        ocr,
        data_tools,
        tools_image,
        screen_tools,
        highlighter_form,
    } = hubs;
    // A rejected catalog leaves the keys showing as themselves; say so
    for (name, text) in [
        ("pin", PIN_EN),
        ("viewer", VIEWER_EN),
        ("tools-data", TOOLS_DATA_EN),
        ("tools-image", TOOLS_IMAGE_EN),
        ("tools-screen", TOOLS_SCREEN_EN),
    ] {
        // Kept as text until a key is missing from the parsed catalogs (row K7-03)
        shell.i18n_mut().add_lazy_resource("en", name, text);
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
        (
            ViewportKind::HashChecker,
            Box::new(HashWindow::new(data_tools.clone())),
        ),
        (
            ViewportKind::MetadataTool,
            Box::new(MetadataWindow::new(data_tools.clone())),
        ),
        (
            ViewportKind::DirectoryIndexer,
            Box::new(IndexerWindow::new(data_tools)),
        ),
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
            Box::new(RemoverWindow::new(tools_image.clone())),
        ),
        (
            ViewportKind::ImageCombiner,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Combiner)),
        ),
        (
            ViewportKind::ImageSplitter,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Splitter)),
        ),
        (
            ViewportKind::ImageResizer,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Resizer)),
        ),
        (
            ViewportKind::ImageConverter,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Converter)),
        ),
        (
            ViewportKind::ImageWatermark,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Watermark)),
        ),
        (
            ViewportKind::ImageThumbnailer,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Thumbnailer)),
        ),
        (
            ViewportKind::ImageComparer,
            Box::new(ToolWindow::new(tools_image.clone(), Tool::Comparer)),
        ),
        (
            ViewportKind::IconConverter,
            Box::new(ToolWindow::new(tools_image, Tool::Icon)),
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
            Box::new(MouseHighlighterWindow::new(screen_tools.clone()).with_form(highlighter_form)),
        ),
        (
            ViewportKind::MouseOverlay,
            Box::new(MouseOverlayWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::BorderlessWindow,
            Box::new(BorderlessWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::InspectWindow,
            Box::new(InspectWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::ClipboardViewer,
            Box::new(ClipboardViewerWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::MonitorTest,
            Box::new(MonitorTestWindow::new(screen_tools.clone())),
        ),
        (
            ViewportKind::NetworkMonitor,
            Box::new(NetworkMonitorWindow::new(screen_tools)),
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
