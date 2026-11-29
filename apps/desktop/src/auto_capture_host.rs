//! The desktop's auto capture host: the sink that turns each shot into a file task, the region picker of the window
//! and the hook that hides the main window while a run is minimized (S-CAP-05).
//!
//! Original: `AutoCaptureForm`. Ported from: `$TS` auto capture window. Real shots need the macOS Screen Recording
//! permission (NOT-VERIFIED).

use crate::logging::Logger;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::origin::Origin;
use sx_feature_auto_capture::ui::window::{AutoCaptureWindow, RegionPicker};
use sx_feature_auto_capture::{AUTO_CAPTURE_EN, AutoCaptureState, Region, Shot, ShotError, ShotSink};
use sx_feature_recording::hub::ScreenServices;
use sx_kernel::CommandRequest;
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_shell::{Shell, ViewportKind};

/// A sink that is wired once the shell (and with it the inbox) exists.
#[derive(Default)]
pub struct LateShotSink {
    inner: Mutex<Option<Arc<dyn ShotSink>>>,
}

impl LateShotSink {
    /// Sets the real sink.
    pub fn set(&self, sink: Arc<dyn ShotSink>) {
        // The slot is replaced as a whole
        *self.inner.lock().unwrap_or_else(PoisonError::into_inner) = Some(sink);
    }
}

impl ShotSink for LateShotSink {
    fn deliver(&self, shot: Shot) -> Result<(), ShotError> {
        let sink = self.inner.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Before the shell exists nothing can take a shot
        match sink {
            Some(sink) => sink.deliver(shot),
            None => Err(ShotError::Deliver),
        }
    }
}

/// Saves each shot as a PNG in the screenshots folder and starts a file task on it.
pub struct FileShotSink {
    sender: InboxSender,
    folder: PathBuf,
    log: Arc<Logger>,
}

impl FileShotSink {
    /// A sink writing to `folder`.
    pub fn new(sender: InboxSender, folder: PathBuf, log: Arc<Logger>) -> Self {
        Self { sender, folder, log }
    }
}

impl ShotSink for FileShotSink {
    fn deliver(&self, shot: Shot) -> Result<(), ShotError> {
        // The pixels go through the raster image the codec takes
        let image = sx_raster::RgbaImage::new(shot.image.width, shot.image.height, shot.image.data.to_vec())
            .map_err(|_| ShotError::Deliver)?;
        // A picture over the size limit has no bytes
        let png = sx_codecs::encode_png(&image, &sx_codecs::PngOptions::default())
            .map_err(|_| ShotError::Deliver)?
            .bytes
            .ok_or(ShotError::Deliver)?;
        // A name from the clock keeps shots apart
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let path = self.folder.join(format!("AutoCapture-{stamp}.png"));
        // A folder or file that cannot be written ends the run
        if std::fs::create_dir_all(&self.folder).is_err() || std::fs::write(&path, png).is_err() {
            self.log.info("auto capture: the shot could not be saved");
            return Err(ShotError::Deliver);
        }
        self.sender.post(InboxItem {
            request: CommandRequest {
                id: "tasks.start_file".into(),
                params: serde_json::json!({ "path": path.to_string_lossy() }),
            },
            origin: Origin::Ui,
            stamp: None,
        });
        Ok(())
    }
}

/// Opens the region overlay off the UI thread and stores the answer.
struct OverlayPicker {
    screens: Arc<dyn ScreenServices>,
    sender: InboxSender,
}

impl RegionPicker for OverlayPicker {
    fn pick(&self) {
        let screens = Arc::clone(&self.screens);
        let sender = self.sender.clone();
        // The overlay blocks until the user answers
        std::thread::spawn(move || {
            // A cancelled pick keeps the old region
            let Some(rect) = screens.pick_region() else {
                // Nothing to store
                return;
            };
            let region = Region {
                x: rect.x as i32,
                y: rect.y as i32,
                width: rect.width as i32,
                height: rect.height as i32,
            };
            sender.post(InboxItem {
                request: CommandRequest {
                    id: "auto_capture.set_region".into(),
                    params: serde_json::json!({ "region": region }),
                },
                origin: Origin::Ui,
                stamp: None,
            });
        });
    }
}

/// The frame hook: hides the main window while a minimized run goes and shows it again afterwards.
pub fn minimize_hook(ctx: eframe::egui::Context) -> crate::app::FrameHook {
    let mut hidden = false;
    Box::new(move |dispatcher| {
        let minimized = dispatcher
            .view()
            .get::<AutoCaptureState>()
            .is_some_and(|s| s.minimized);
        // Only a change of the flag moves the window
        if minimized != hidden {
            hidden = minimized;
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Visible(!minimized));
        }
    })
}

/// Registers the window and its strings; the sink is set on `late`.
pub fn install_auto_capture(
    shell: &mut Shell,
    log: &Arc<Logger>,
    screens: Arc<dyn ScreenServices>,
    late: &LateShotSink,
    folder: PathBuf,
) {
    let sender = shell.sender();
    late.set(Arc::new(FileShotSink::new(
        sender.clone(),
        folder,
        Arc::clone(log),
    )));
    let picker = Arc::new(OverlayPicker { screens, sender });
    // A strings file that does not parse is a build error of the crate, logged here
    if shell
        .i18n_mut()
        .add_resource("en", "auto-capture", AUTO_CAPTURE_EN)
        .is_err()
    {
        log.info("auto capture: strings did not load");
    }
    // A kind registered twice is logged, not fatal
    if shell
        .windows_mut()
        .register(
            ViewportKind::AutoCapture,
            Box::new(AutoCaptureWindow::new(picker)),
        )
        .is_err()
    {
        log.info("auto capture: window already registered");
    }
}
