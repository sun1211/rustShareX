//! The desktop's scrolling capture host: what the window's buttons do, the capture loop's OS services and the
//! registration of the window and its border (S-CAP-03, S-CAP-04).
//!
//! Original: `ScrollingCaptureForm` / `ScrollingCaptureManager`. Ported from: `$TS` scrolling capture window. The
//! region comes from the shared region overlay, frames from the screen capturer, scrolling from the input
//! synthesizer. Real scrolling needs the macOS Screen Recording and Accessibility permissions (NOT-VERIFIED).

use crate::logging::Logger;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use sx_contracts::cancel::CancelToken;
use sx_contracts::origin::Origin;
use sx_feature_recording::hub::ScreenServices;
use sx_feature_scrolling::hub::{ScrollingBackend, ScrollingHub};
use sx_feature_scrolling::ui::window::{ScrollBorderWindow, ScrollingCaptureWindow};
use sx_feature_scrolling::{SCROLLING_EN, ScrollingSignal};
use sx_geometry::{Physical, Point};
use sx_kernel::CommandRequest;
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_platform::bundle::Platform;
use sx_platform::capture::{DisplayCaptureRequest, ScreenCapturer};
use sx_platform::clipboard::Clipboard;
use sx_platform::input::InputSynthesizer;
use sx_platform::launcher::Launcher;
use sx_raster::RgbaImage;
use sx_shell::{Shell, ViewportKind};
use sx_stitching::{
    FrameBounds, HostError, ScrollMethod, ScrollingCapture, ScrollingEvent, ScrollingHost, ScrollingOptions,
    ScrollingTarget, StopHandle,
};

/// The OS services of one capture run; the scrolled "window" is the point under the region.
struct PlatformHost {
    screens: Arc<dyn ScreenServices>,
    capturer: Arc<dyn ScreenCapturer>,
    input: Arc<dyn InputSynthesizer>,
    hub: Arc<ScrollingHub>,
    region: Option<FrameBounds>,
    started: std::time::Instant,
}

impl PlatformHost {
    /// The middle of the captured region: where the wheel turns.
    fn centre(&self) -> Point<Physical> {
        let r = self.region.unwrap_or(FrameBounds {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        });
        Point::new(
            f64::from(r.x) + f64::from(r.width) / 2.0,
            f64::from(r.y) + f64::from(r.height) / 2.0,
        )
    }
}

impl ScrollingHost for PlatformHost {
    type Window = ();

    fn pick_target(&mut self) -> Result<Option<ScrollingTarget<()>>, HostError> {
        // The overlay answers with a rectangle, or nothing when the user cancelled
        let Some(rect) = self.screens.pick_region() else {
            return Ok(None);
        };
        let bounds = FrameBounds {
            x: rect.x as i32,
            y: rect.y as i32,
            width: rect.width as u32,
            height: rect.height as u32,
        };
        self.region = Some(bounds);
        Ok(Some(ScrollingTarget {
            rect: bounds,
            window: Some(()),
        }))
    }

    fn grab(&mut self, rect: FrameBounds) -> Result<RgbaImage, HostError> {
        let request = DisplayCaptureRequest {
            display_ids: None,
            include_cursor: false,
        };
        let frames = self
            .capturer
            .capture_displays(&request, &CancelToken::default())
            .map_err(|e| HostError::new(e.to_string()))?;
        // The display that holds the region's top-left corner supplies the pixels
        let frame = frames
            .iter()
            .find(|f| {
                f.bounds.x <= f64::from(rect.x)
                    && f.bounds.y <= f64::from(rect.y)
                    && f.bounds.x + f.bounds.width > f64::from(rect.x)
                    && f.bounds.y + f.bounds.height > f64::from(rect.y)
            })
            .ok_or_else(|| HostError::new("the region is on no display"))?;
        // Crop the region out of the frame, row by row, clamped to the frame
        let (fx, fy) = (
            (f64::from(rect.x) - frame.bounds.x).max(0.0) as usize,
            (f64::from(rect.y) - frame.bounds.y).max(0.0) as usize,
        );
        let (fw, fh) = (frame.image.width as usize, frame.image.height as usize);
        let w = (rect.width as usize).min(fw.saturating_sub(fx));
        let h = (rect.height as usize).min(fh.saturating_sub(fy));
        let mut data = Vec::with_capacity(w * h * 4);
        // For over `for row in fy..fy + h`
        for row in fy..fy + h {
            // One row of the region
            let start = (row * fw + fx) * 4;
            data.extend_from_slice(&frame.image.data[start..start + w * 4]);
        }
        RgbaImage::new(w as u32, h as u32, data).map_err(|e| HostError::new(e.to_string()))
    }

    fn show_border(&mut self, rect: Option<FrameBounds>) {
        self.hub.set_border(rect.map(|r| (r.x, r.y, r.width, r.height)));
    }

    fn to_png(&mut self, image: &RgbaImage) -> Result<Vec<u8>, HostError> {
        sx_codecs::encode_png(image, &sx_codecs::PngOptions::default())
            .map_err(|e| HostError::new(e.to_string()))?
            .bytes
            .ok_or_else(|| HostError::new("the picture is over the size limit"))
    }

    fn run_image_task(&mut self, _image: &RgbaImage) {
        // The result is kept; Upload hands it on (the window's button)
    }

    fn copy_image(&mut self, _image: &RgbaImage) -> Result<(), HostError> {
        // The window's Copy button does the clipboard write from the kept result
        Ok(())
    }

    fn activate(&mut self, _window: &()) -> Result<(), HostError> {
        // The wheel goes to the window under the pointer: nothing to activate
        Ok(())
    }

    fn scroll_to_top(&mut self, _window: &()) -> Result<(), HostError> {
        self.input.key("Home").map_err(|e| HostError::new(e.to_string()))
    }

    fn scroll(&mut self, _window: &(), method: ScrollMethod, amount: u32) -> Result<(), HostError> {
        let at = self.centre();
        let lines = amount as i32;
        // Each method has its own input
        let result = match method {
            ScrollMethod::MouseWheel | ScrollMethod::ScrollMessage => self.input.scroll(at, lines),
            ScrollMethod::DownArrow => self.input.key("Down"),
            ScrollMethod::PageDown => self.input.key("PageDown"),
        };
        result.map_err(|e| HostError::new(e.to_string()))
    }

    fn sleep(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }
}

/// The buttons of the window.
struct DesktopScrolling {
    launcher: Arc<dyn Launcher>,
    clipboard: Arc<dyn Clipboard>,
    capturer: Arc<dyn ScreenCapturer>,
    input: Arc<dyn InputSynthesizer>,
    screens: Arc<dyn ScreenServices>,
    sender: InboxSender,
    folder: PathBuf,
    log: Arc<Logger>,
    hub: Mutex<Weak<ScrollingHub>>,
    service: Mutex<Option<ScrollingCapture>>,
    stop: StopHandle,
    last: Mutex<Option<Arc<Vec<u8>>>>,
    me: Mutex<Weak<DesktopScrolling>>,
}

impl DesktopScrolling {
    fn hub(&self) -> Option<Arc<ScrollingHub>> {
        self.hub.lock().unwrap_or_else(PoisonError::into_inner).upgrade()
    }

    /// The PNG of the last capture.
    fn last_png(&self) -> Option<Arc<Vec<u8>>> {
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Runs one capture on its own thread and keeps its result.
fn run_capture(me: Arc<DesktopScrolling>, mut service: ScrollingCapture, hub: Arc<ScrollingHub>) {
    let mut host = PlatformHost {
        screens: Arc::clone(&me.screens),
        capturer: Arc::clone(&me.capturer),
        input: Arc::clone(&me.input),
        hub: Arc::clone(&hub),
        region: None,
        started: std::time::Instant::now(),
    };
    let events = Arc::clone(&hub);
    service.start(&mut host, &mut |event: &ScrollingEvent| events.apply(event));
    // The finished picture becomes the preview and what Upload and Copy hand on
    if let Some(png) = service.result().and_then(|image| host.to_png(image).ok()) {
        *me.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(png.clone()));
        hub.set_preview(png);
    }
    *me.service.lock().unwrap_or_else(PoisonError::into_inner) = Some(service);
}

impl ScrollingBackend for DesktopScrolling {
    fn start_stop(&self) {
        // A missing value ends the step here
        let Some(hub) = self.hub() else {
            // Nothing more to do on this path
            return;
        };
        // A run in progress is asked to stop; the loop's own events finish the state
        let taken = self.service.lock().unwrap_or_else(PoisonError::into_inner).take();
        // A missing value ends the step here
        let Some(mut service) = taken else {
            self.stop.request_stop();
            // Nothing more to do on this path
            return;
        };
        service.set_options(hub.snapshot().options);
        // A missing value ends the step here
        let Some(me) = self.self_arc() else {
            // Nothing more to do on this path
            return;
        };
        std::thread::spawn(move || run_capture(me, service, hub));
    }

    fn upload(&self) {
        // A missing value ends the step here
        let Some(png) = self.last_png() else {
            // Nothing more to do on this path
            return;
        };
        let path = self.folder.join(format!(
            "ScrollingCapture-{}.png",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        ));
        // The file task takes over from the saved file
        if let Err(error) =
            std::fs::create_dir_all(&self.folder).and_then(|()| std::fs::write(&path, png.as_slice()))
        {
            self.log.info(&format!("scrolling capture save: {error}"));
            // Nothing more to do on this path
            return;
        }
        self.sender.post(InboxItem {
            request: CommandRequest {
                id: "tasks.start_file".into(),
                params: serde_json::json!({ "path": path.to_string_lossy() }),
            },
            origin: Origin::Ui,
            stamp: None,
        });
    }

    fn copy(&self) {
        // A missing value ends the step here
        let Some(png) = self.last_png() else {
            // Nothing more to do on this path
            return;
        };
        // A clipboard that refuses is logged
        if let Err(error) = self.clipboard.write_image(&png) {
            self.log.info(&format!("scrolling capture copy: {error}"));
        }
    }

    fn save_options(&self, _options: ScrollingOptions) {
        self.log.info("scrolling capture: options kept for this session");
    }

    fn open_url(&self, url: &str) {
        // A launcher that cannot open the page is logged, not fatal
        if let Err(error) = self.launcher.open_url(url) {
            self.log.info(&format!("scrolling capture help: {error}"));
        }
    }
}

impl DesktopScrolling {
    /// The shared handle this backend lives in (set once by the installer).
    fn self_arc(&self) -> Option<Arc<DesktopScrolling>> {
        self.me.lock().unwrap_or_else(PoisonError::into_inner).upgrade()
    }
}

/// Registers the scrolling capture window, its border and strings; returns the hub the capture loop feeds.
pub fn install_scrolling_window(
    shell: &mut Shell,
    log: &Arc<Logger>,
    platform: &Platform,
    screens: Arc<dyn ScreenServices>,
    signal: Arc<ScrollingSignal>,
    folder: PathBuf,
) -> Arc<ScrollingHub> {
    // A rejected catalog only costs the texts
    if let Err(error) = shell.i18n_mut().add_resource("en", "scrolling", SCROLLING_EN) {
        log.info(&format!("i18n scrolling: {error}"));
    }
    let service = ScrollingCapture::new(ScrollingOptions::default());
    let backend = Arc::new_cyclic(|me| DesktopScrolling {
        launcher: Arc::clone(&platform.launcher),
        clipboard: Arc::clone(&platform.clipboard),
        capturer: Arc::clone(&platform.capturer),
        input: Arc::clone(&platform.input),
        screens,
        sender: shell.sender(),
        folder,
        log: Arc::clone(log),
        hub: Mutex::new(Weak::new()),
        stop: service.stop_handle(),
        service: Mutex::new(Some(service)),
        last: Mutex::new(None),
        me: Mutex::new(me.clone()),
    });
    let hub = ScrollingHub::new(backend.clone(), ScrollingOptions::default());
    *backend.hub.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(&hub);
    let contents: Vec<(ViewportKind, Box<dyn sx_shell::windows::WindowContent>)> = vec![
        (
            ViewportKind::ScrollingCapture,
            Box::new(ScrollingCaptureWindow::new(Arc::clone(&hub)).with_signal(signal)),
        ),
        (
            ViewportKind::ScrollBorder,
            Box::new(ScrollBorderWindow::new(Arc::clone(&hub))),
        ),
    ];
    // One content per viewport
    for (kind, content) in contents {
        // A window that cannot register is logged and the other still installs
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("scrolling window content: {error}"));
        }
    }
    hub
}
