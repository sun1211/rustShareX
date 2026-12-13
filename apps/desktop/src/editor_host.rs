//! The editor's app-side services: the screenshot name pattern, pinning, the upload hand-off and the Background panel's
//! wallpaper (R6-04, F-ED-02, F-BEA-02).
//!
//! Original: `ImageEditorForm` / `ImageBeautifierForm` calling into the task helpers. Ported from:
//! `$TS apps/desktop/src/main/editor-services.ts`.
use crate::logging::Logger;
use std::sync::{Arc, Mutex, PoisonError};
use sx_beautify::WallpaperLayout as BeautifyLayout;
use sx_feature_editor::background::BackgroundHost;
use sx_feature_editor::host::{EditorHost, EditorPlatform, EditorServices};
use sx_feature_pin::{PinHub, PinPicture};
use sx_feature_tasks::pipeline::Pipeline;
use sx_platform::bundle::Platform;
use sx_platform::capture::WallpaperLayout;
use sx_raster::RgbaImage;

/// The pictures the editor's Upload button handed over, until the next frame starts their tasks: the editor's services have
/// no dispatcher, so the request waits here and [`frame_hook`] sends it (`$TS` `index.ts:1182`, the editor's `upload`).
#[derive(Clone)]
pub struct EditorUploads {
    pipeline: Arc<Pipeline>,
    waiting: Arc<Mutex<Vec<RgbaImage>>>,
}

impl EditorUploads {
    /// An empty queue whose tasks run on `pipeline`.
    pub fn new(pipeline: Arc<Pipeline>) -> Self {
        Self {
            pipeline,
            waiting: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Queues a picture to upload.
    fn push(&self, image: RgbaImage) {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(image);
    }

    /// Starts one image task per waiting picture whose only after-capture job is "Upload image to host"; the destination
    /// and the after-upload job stay those of the default task settings (`$TS` `uploadOnlyTaskSettings`, original
    /// `UploadManager.UploadImage`: `AfterCaptureJob = UploadImageToHost`, then `RunImageTask`).
    fn start_waiting(&self, dispatcher: &mut sx_kernel::Dispatcher) {
        let waiting = std::mem::take(&mut *self.waiting.lock().unwrap_or_else(PoisonError::into_inner));
        // Each picture is a task of its own, in the order the user pressed Upload
        for image in waiting {
            // The next free id, read again for every picture: the task added before it has taken its id by now
            let id = dispatcher
                .view()
                .get::<sx_feature_tasks::TasksState>()
                .map_or(1, |state| state.queue.next_id);
            // The pixels wait in the pipeline under the id the task will have, like a captured picture's
            self.pipeline.put_image(sx_contracts::ids::TaskId(id), image);
            let started = dispatcher.dispatch(
                sx_kernel::Request::new("tasks.start_image", sx_contracts::origin::Origin::Ui).params(
                    serde_json::json!({
                        "task": id,
                        "blob": 0,
                        "afterCapture": sx_contracts::flags::AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST.bits(),
                    }),
                ),
            );
            // A refused start (the log has the detail) leaves no task to free the pixels; the editor still holds the picture
            if started.is_err() {
                self.pipeline.release(sx_contracts::ids::TaskId(id));
            }
        }
    }
}

/// Name pattern, pin and upload of the editor, over the pipeline settings and the pin hub.
pub struct DesktopEditorServices {
    pipeline: Arc<Pipeline>,
    pin: PinHub,
    documents: std::path::PathBuf,
    log: Arc<Logger>,
    uploads: EditorUploads,
}

impl DesktopEditorServices {
    /// Services over the capture `pipeline` and the `pin` hub; the Upload button queues its picture on `uploads`.
    pub fn new(
        pipeline: Arc<Pipeline>,
        pin: PinHub,
        documents: std::path::PathBuf,
        log: Arc<Logger>,
        uploads: EditorUploads,
    ) -> Self {
        Self {
            pipeline,
            pin,
            documents,
            log,
            uploads,
        }
    }
}

impl EditorServices for DesktopEditorServices {
    fn default_save_path(&self, width: u32, height: u32) -> String {
        let configured = self.pipeline.settings().save_dir;
        // Without a configured folder the pictures go below the documents folder
        let folder = if configured.is_empty() {
            self.documents.join("ShareX").join("Screenshots")
        } else {
            std::path::PathBuf::from(configured)
        };
        folder
            .join(format!("ShareX_{width}x{height}.png"))
            .to_string_lossy()
            .into_owned()
    }

    fn pin(&self, image: &RgbaImage) -> bool {
        // A picture without pixels cannot be pinned
        let Some(picture) = PinPicture::new(image.width(), image.height(), Arc::new(image.data().to_vec()))
        else {
            return false;
        };
        self.pin.pin_picture(picture, None);
        true
    }

    fn upload(&self, png: &[u8]) {
        // The editor hands over the PNG it encoded; the task wants pixels (the orientation is already applied)
        match sx_codecs::decode_image(png, false) {
            // The next frame starts the image task (this side has no dispatcher)
            Ok(image) => self.uploads.push(image),
            // A picture that cannot be read starts nothing; the editor still holds it (no content in the log)
            Err(error) => self.log.info(&format!(
                "editor upload: the picture could not be read ({error:?})"
            )),
        }
    }
}

/// The wallpaper and the background picture the Background panel reads.
pub struct DesktopBackground {
    platform: Platform,
    host: Arc<EditorHost>,
}

impl DesktopBackground {
    /// A reader over the platform's wallpaper reader and the editor host's picture opener.
    pub fn new(platform: Platform, host: Arc<EditorHost>) -> Self {
        Self { platform, host }
    }
}

impl BackgroundHost for DesktopBackground {
    fn offers_wallpaper(&self) -> bool {
        // The wallpaper is offered only when the OS gave one
        matches!(self.platform.wallpaper.read(), Ok(Some(_)))
    }

    fn read_wallpaper(&self) -> Option<(RgbaImage, BeautifyLayout)> {
        let wallpaper = self.platform.wallpaper.read().ok()??;
        let image = sx_codecs::decode_image(&wallpaper.image.bytes, false).ok()?;
        // The platform names the layouts of the OS; the beautifier has its own enum
        let layout = match wallpaper.layout {
            WallpaperLayout::Center => BeautifyLayout::Center,
            WallpaperLayout::Tile => BeautifyLayout::Tile,
            WallpaperLayout::Stretch => BeautifyLayout::Stretch,
            WallpaperLayout::Fit => BeautifyLayout::Fit,
            WallpaperLayout::Fill => BeautifyLayout::Fill,
        };
        Some((image, layout))
    }

    fn pick_image(&self) -> Option<(String, RgbaImage)> {
        let opened = self.host.open_file()?;
        Some((opened.path.unwrap_or_default(), opened.image))
    }
}

/// The host the editor window works through, over the platform.
pub fn editor_host(platform: &Platform, services: Arc<dyn EditorServices>) -> Arc<EditorHost> {
    Arc::new(EditorHost::new(
        EditorPlatform {
            fs: Arc::clone(&platform.fs),
            dialogs: Arc::clone(&platform.dialogs),
            clipboard: Arc::clone(&platform.clipboard),
            printer: Arc::clone(&platform.printer),
            http: Arc::clone(&platform.http),
        },
        services,
    ))
}

/// Adds the Editor viewport's content, wired to the hub, the host and the Background panel's readers.
pub fn install_editor_window(
    shell: &mut sx_shell::Shell,
    log: &Logger,
    platform: &Platform,
    hub: sx_feature_editor::EditorHub,
    services: Arc<dyn EditorServices>,
) {
    let host = editor_host(platform, services);
    let background = Arc::new(DesktopBackground::new(platform.clone(), Arc::clone(&host)));
    let window = sx_feature_editor::ui::EditorWindow::connected(
        std::env::consts::OS == "macos",
        hub,
        host,
        background,
    );
    // A window that cannot register is logged; the rest of the app still runs
    if let Err(error) = shell
        .windows_mut()
        .register(sx_shell::ViewportKind::Editor, Box::new(window))
    {
        log.info(&format!("editor content: {error}"));
    }
}

/// Every frame: opens a session for each task waiting in the editor, answers the tasks whose session ended and starts the
/// upload tasks of the pictures the editor's Upload button handed over.
pub fn frame_hook(
    bridge: sx_catalog::editor_tasks::EditorTasks,
    uploads: EditorUploads,
) -> crate::app::FrameHook {
    Box::new(move |dispatcher| {
        bridge.open_waiting(&dispatcher.view());
        // The Upload button of the editor asked for these since the last frame
        uploads.start_waiting(dispatcher);
        // Each finished session answers its task, in the order they ended
        for params in bridge.answers() {
            // A refused answer leaves the task waiting; the log has the detail
            let _ = dispatcher.dispatch(
                sx_kernel::Request::new("tasks.answer", sx_contracts::origin::Origin::Ui).params(params),
            );
        }
    })
}

/// The `ImageEditorOptions` booleans the window obeys, read from the application settings.
fn editor_settings(view: &sx_kernel::ReadView) -> sx_feature_editor::hub::EditorSettings {
    let defaults = sx_feature_editor::hub::EditorSettings::default();
    // Before the first load the defaults rule
    let Some(docs) = view.get::<sx_feature_settings::SettingsDocs>() else {
        return defaults;
    };
    // A settings document that cannot be serialised leaves the defaults
    let Ok(root) = serde_json::to_value(&docs.application) else {
        // Defaults stand in for the unreadable document
        return defaults;
    };
    // The options sit three levels down; a missing level leaves every default
    let options = &root["DefaultTaskSettings"]["ToolsSettings"]["ImageEditorOptions"];
    let flag = |key: &str, default: bool| options[key].as_bool().unwrap_or(default);
    sx_feature_editor::hub::EditorSettings {
        show_exit_confirmation: flag("ShowExitConfirmation", defaults.show_exit_confirmation),
        show_insert_image_dialog: flag("ShowInsertImageDialog", defaults.show_insert_image_dialog),
        auto_close_editor_on_task: flag("AutoCloseEditorOnTask", defaults.auto_close_editor_on_task),
        auto_copy_image_to_clipboard: flag("AutoCopyImageToClipboard", defaults.auto_copy_image_to_clipboard),
        quick_crop: flag("QuickCrop", defaults.quick_crop),
    }
}

/// Every frame: copies the editor options of the settings into the hub the window reads.
pub fn settings_hook(hub: sx_feature_editor::EditorHub) -> crate::app::FrameHook {
    let mut sync = sx_feature_editor::options_io::OptionsSync::default();
    Box::new(move |dispatcher| {
        let view = dispatcher.view();
        hub.set_settings(editor_settings(&view));
        // Before the first load there are no saved options to seed from
        let Some(docs) = view.get::<sx_feature_settings::SettingsDocs>() else {
            return;
        };
        // A document that cannot be serialised leaves the options alone
        let Ok(root) = serde_json::to_value(&docs.application) else {
            return;
        };
        let object = &root["DefaultTaskSettings"]["ToolsSettings"]["ImageEditorOptions"];
        // Each option the user changed in the editor is written to the settings file
        for (key, value) in sync.frame(&hub, object) {
            // A refused write is logged by the dispatcher; the next change retries the key
            let _ = dispatcher.dispatch(
                sx_kernel::Request::new("settings.set", sx_contracts::origin::Origin::Ui).params(
                    serde_json::json!({
                        "section": "application",
                        "path": format!("DefaultTaskSettings.ToolsSettings.ImageEditorOptions.{key}"),
                        "value": value,
                    }),
                ),
            );
        }
    })
}
