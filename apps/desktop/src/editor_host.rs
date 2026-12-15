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

/// The after-capture tasks of a handed-over picture's run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunTasks {
    /// These tasks: the run named them (the editor's Upload names its one task).
    Own(u32),
    /// The tasks of the default task settings, read when the task starts (`$TS` `runImageTask` with the default task
    /// settings); `annotate: false` removes the annotation, for a run nobody can annotate (auto capture).
    Default {
        /// Whether `AnnotateImage` stays.
        annotate: bool,
    },
}

/// A picture of a window or a loop that has no dispatcher, with the tasks of its run.
type Waiting = (RgbaImage, RunTasks);

/// What wakes the UI thread when a picture is queued off it.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// The pictures that hosts without a dispatcher handed over (the editor's Upload button, an auto capture shot, the scrolling
/// capture's result), until the next frame starts their tasks: the request waits here and [`frame_hook`] sends it (`$TS`
/// `index.ts:1182`, the editor's `upload`; `runImageTask` of the scrolling and auto capture hosts).
#[derive(Clone)]
pub struct EditorUploads {
    pipeline: Arc<Pipeline>,
    waiting: Arc<Mutex<Vec<Waiting>>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl EditorUploads {
    /// An empty queue whose tasks run on `pipeline`.
    pub fn new(pipeline: Arc<Pipeline>) -> Self {
        Self {
            pipeline,
            waiting: Arc::new(Mutex::new(Vec::new())),
            waker: Arc::new(Mutex::new(None)),
        }
    }

    /// Sets what wakes the UI thread, so a picture queued while the windows are idle still gets its frame.
    pub fn set_waker(&self, waker: Waker) {
        *self.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(waker);
    }

    /// Queues a picture to upload (the editor's Upload button): the run's only task is "Upload image to host".
    fn push(&self, image: RgbaImage) {
        self.push_run(
            image,
            RunTasks::Own(sx_contracts::flags::AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST.bits()),
        );
    }

    /// Queues a picture for an image task of its own that runs `tasks`.
    pub fn push_run(&self, image: RgbaImage, tasks: RunTasks) {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((image, tasks));
        // The queue is read on the UI thread: wake it, a hidden window may draw no frame by itself
        self.wake();
    }

    /// Wakes the UI thread so a frame runs (a picture queued, or an option changed that a frame hook writes to the settings).
    pub fn wake(&self) {
        let waker = self.waker.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Before the app sets its waker (a test), the next frame finds what changed
        if let Some(wake) = waker {
            wake();
        }
    }

    /// The after-capture tasks a run starts with, as `AfterCaptureTasks` bits: its own, or the default task settings' as the
    /// settings feature last published them (the pipeline's own flags before the settings load).
    fn bits_of(&self, view: &sx_kernel::ReadView, tasks: RunTasks) -> u32 {
        // A run that named its tasks keeps them; the others read the document
        match tasks {
            RunTasks::Own(bits) => bits,
            RunTasks::Default { annotate } => {
                // The document's `DefaultTaskSettings.AfterCaptureJob`, as the menus read it
                let document = view
                    .get::<sx_contracts::shared::app_config_view::AppConfigView>()
                    .and_then(|c| c.menu_settings.get("DefaultTaskSettings").cloned())
                    .and_then(|task| sx_feature_tasks::commands::image_upload::after_capture_of(&task));
                let bits = document.unwrap_or_else(|| self.pipeline.settings().after_capture);
                // Nobody is there to annotate a shot of a loop (`$TS` `flags.delete("AnnotateImage")`)
                match annotate {
                    true => bits,
                    false => sx_feature_auto_capture::rules::run_flags(bits),
                }
            }
        }
    }

    /// Starts one image task per waiting picture, with the after-capture tasks its run chose; the editor's pictures only
    /// upload (the destination and the after-upload job stay those of the default task settings, `$TS`
    /// `uploadOnlyTaskSettings`, original `UploadManager.UploadImage`: `AfterCaptureJob = UploadImageToHost`).
    fn start_waiting(&self, dispatcher: &mut sx_kernel::Dispatcher) {
        let waiting = std::mem::take(&mut *self.waiting.lock().unwrap_or_else(PoisonError::into_inner));
        // Each picture is a task of its own, in the order it was handed over
        for (image, tasks) in waiting {
            let after_capture = self.bits_of(&dispatcher.view(), tasks);
            // The next free id, read again for every picture: the task added before it has taken its id by now
            let id = dispatcher
                .view()
                .get::<sx_feature_tasks::TasksState>()
                .map_or(1, |state| state.queue.next_id);
            // The pixels wait in the pipeline under the id the task will have, like a captured picture's
            self.pipeline.put_image(sx_contracts::ids::TaskId(id), image);
            // The run's tasks decide the task's steps and its completion, as a capture's flags do
            self.pipeline
                .put_flags(sx_contracts::ids::TaskId(id), after_capture);
            let started = dispatcher.dispatch(
                sx_kernel::Request::new("tasks.start_image", sx_contracts::origin::Origin::Ui).params(
                    serde_json::json!({
                        "task": id,
                        "blob": 0,
                        "afterCapture": after_capture,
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
    print: Arc<sx_feature_print::service::PrintService>,
}

impl DesktopEditorServices {
    /// Services over the capture `pipeline` and the `pin` hub; the Upload button queues its picture on `uploads`.
    pub fn new(
        pipeline: Arc<Pipeline>,
        pin: PinHub,
        documents: std::path::PathBuf,
        log: Arc<Logger>,
        uploads: EditorUploads,
        print: Arc<sx_feature_print::service::PrintService>,
    ) -> Self {
        Self {
            pipeline,
            pin,
            documents,
            log,
            uploads,
            print,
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

    fn print(&self, png: &[u8]) {
        // The service opens the options window, or prints at once when the settings dialog is switched off
        self.print.print_image(png.to_vec());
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

/// The `ImageEditorOptions` booleans the window obeys, read from the application settings document `root`.
fn editor_settings(root: &serde_json::Value) -> sx_feature_editor::hub::EditorSettings {
    let defaults = sx_feature_editor::hub::EditorSettings::default();
    // The options sit three levels down; a missing level leaves every default
    let options = &root["DefaultTaskSettings"]["ToolsSettings"]["ImageEditorOptions"];
    let flag = |key: &str, default: bool| options[key].as_bool().unwrap_or(default);
    sx_feature_editor::hub::EditorSettings {
        show_exit_confirmation: flag("ShowExitConfirmation", defaults.show_exit_confirmation),
        show_insert_image_dialog: flag("ShowInsertImageDialog", defaults.show_insert_image_dialog),
        auto_close_editor_on_task: flag("AutoCloseEditorOnTask", defaults.auto_close_editor_on_task),
        auto_copy_image_to_clipboard: flag("AutoCopyImageToClipboard", defaults.auto_copy_image_to_clipboard),
        quick_crop: flag("QuickCrop", defaults.quick_crop),
        zoom_to_fit_on_open: flag("ZoomToFitOnOpen", defaults.zoom_to_fit_on_open),
        show_notifications: flag("ShowNotifications", defaults.show_notifications),
    }
}

/// Every frame: copies the editor options of the settings into the hub the window reads.
pub fn settings_hook(hub: sx_feature_editor::EditorHub) -> crate::app::FrameHook {
    let mut sync = sx_feature_editor::options_io::OptionsSync::default();
    // The revision of the document that was last read, and the options object it held: the document is serialised only
    // when its revision moves, while the options the user changes in the editor are compared with it every frame
    let mut seen: Option<u64> = None;
    let mut object = serde_json::Value::Null;
    Box::new(move |dispatcher| {
        let view = dispatcher.view();
        // Before the first load the defaults rule and there are no saved options to seed from
        let Some(docs) = view.get::<sx_feature_settings::SettingsDocs>() else {
            hub.set_settings(sx_feature_editor::hub::EditorSettings::default());
            return;
        };
        // The document changed since it was last read: serialise it once and keep what this hook needs
        if seen != Some(docs.revision) {
            seen = Some(docs.revision);
            // A document that cannot be serialised leaves the defaults and the options alone
            let Ok(root) = serde_json::to_value(&docs.application) else {
                hub.set_settings(sx_feature_editor::hub::EditorSettings::default());
                return;
            };
            hub.set_settings(editor_settings(&root));
            object = root["DefaultTaskSettings"]["ToolsSettings"]["ImageEditorOptions"].clone();
        }
        // Each option the user changed in the editor is written to the settings file
        for (key, value) in sync.frame(&hub, &object) {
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
