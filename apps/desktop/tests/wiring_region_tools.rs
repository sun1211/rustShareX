//! R-03: the region jobs of OCR, the QR tool and Analyze image select a region through the screen overlay.
//!
//! Spec (`docs/flow/04-job-dispatch.md`): "`OCR` | ... | region selection -> OCR", "`QRCodeScanRegion` | - | QR window in
//! region-scan mode", "`AnalyzeImage` | ... | analyze window that captures a region itself". Card R-03 of
//! `docs/plan/v3/08-task-cards.md`: the overlay's `select` WAITS for the user and the overlay is drawn by the UI thread, so a
//! region pick that runs on the UI thread (`ocr.start`, the OCR window's Select region button, the QR window) would freeze the
//! app; the pick must run on a worker thread and answer through the state the window polls.
//!
//! Bug: `compose` passed `NoRegion` ("a source that never selects anything") to the three tools, so every region job did
//! nothing.
//!
//! The tests drive the real app path: `compose` with the real overlay hub, the desktop's `DesktopRegion`, the real OCR host,
//! QR service and image tools host, and the real window states (`OcrWindowState`, `QrState`, `AnalyzeState`). Only the OS is
//! scripted: the screen (the `two-mixed-dpi` layout of `fixtures/display-layouts`, whose pixels follow a documented formula, or
//! a layout whose one display shows a drawn QR code) and the OCR engine. The overlay is answered programmatically through the
//! hub's own `finish`, the way the overlay windows answer it. Expected pixels come from the fixture's formula: the pixel at
//! virtual (x, y) of display number n (counted from 0) is `[(3x) mod 256, (5y) mod 256, 100n + 50, 255]`
//! (`crates/platform/src/tests_r111.rs`).
//! Covers: [F-T-10] [F-T-11] [F-T-12]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use sharex_desktop::compose::{Composed, compose};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_feature_capture::overlay::hub::OverlayHub;
use sx_feature_capture::ports::Selection;
use sx_feature_tools_data::data_tools::hub::Tool;
use sx_feature_tools_data::ocr::feature::OcrState;
use sx_feature_tools_data::ocr::ui::model::{OcrAction, OcrWindowState};
use sx_feature_tools_data::qr::ui::model::{QrAction, QrState};
use sx_feature_tools_image::host::Behavior;
use sx_feature_tools_image::ui::analyze_model::{AnalyzeAction, AnalyzeState};
use sx_geometry::{Physical, Rect};
use sx_kernel::Request;
use sx_kernel::runtime::{Runtime, RuntimeConfig};
use sx_kernel::scheduler::SystemClock;
use sx_platform::bundle::Platform;
use sx_platform::fake::{FakeOcr, FakePaths, FixtureScreenCapturer, MemoryFileSystem, MemorySecureStore};

/// The personal folder of the app under test (in the memory file system).
const PERSONAL: &str = "/p";
/// How long a call on the UI thread may take before it counts as frozen (the overlay waits for the user, so a call that
/// waits for it never returns by itself).
const FREEZE_LIMIT: Duration = Duration::from_secs(3);

/// The two-display layout: 400 x 300 at scale 1, and 600 x 400 at x = 400 with scale 2.
fn two_displays() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/display-layouts/two-mixed-dpi")
}

/// The app as one run of it, over a screen laid out in `layout`.
struct App {
    composed: Composed,
}

/// Starts the app the way `main` does: compose over the scripted screen, load the settings.
fn start(layout: &Path) -> App {
    let fs = MemoryFileSystem::new();
    let mut platform = Platform::unsupported(Arc::new(fs.clone()), Arc::new(FakePaths::new("/p-root")));
    // The settings save splits secrets off first, so a secret store must exist
    platform.secure_store = Arc::new(MemorySecureStore::new());
    // The screen: the capturer and the display list of one fixture layout
    let screen = FixtureScreenCapturer::from_folder(layout).unwrap();
    platform.capturer = Arc::new(screen.clone());
    platform.displays = Arc::new(screen);
    // The OCR engine knows English; what it reads does not matter here, the cases look at the pictures
    platform.ocr = Arc::new(FakeOcr::new(&[("en-US", "English")], "read"));
    let mut composed = compose(platform, Path::new(PERSONAL), &|_| None).expect("compose");
    // The runtime the shell attaches in `Shell::new`
    let runtime = Runtime::new(RuntimeConfig::default(), Arc::new(SystemClock::new()), None)
        .expect("start the runtime");
    composed.dispatcher.attach_runtime(runtime);
    composed
        .dispatcher
        .dispatch(Request::new("settings.load", Origin::Launch).params(json!({})))
        .expect("load");
    App { composed }
}

/// A rectangle in physical virtual-screen pixels.
fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect<Physical> {
    Rect::new(x, y, width, height)
}

/// Runs `call` the way the UI thread does and says whether it froze. A watchdog cancels the overlay when the call has not
/// returned after `limit`, so a call that waits for the user ends instead of hanging the test.
fn watched<T>(overlay: &Arc<OverlayHub>, limit: Duration, call: impl FnOnce() -> T) -> (T, bool) {
    let (done, finished) = channel::<()>();
    let dog_overlay = Arc::clone(overlay);
    // The watchdog: a call that ends in time sends `done`; otherwise the overlay is cancelled to free the caller
    let dog = std::thread::spawn(move || {
        // A timeout (or a dropped sender) means the call did not report in time
        if finished.recv_timeout(limit).is_err() {
            dog_overlay.cancel();
            return true;
        }
        false
    });
    let result = call();
    let _ = done.send(());
    (result, dog.join().unwrap())
}

/// [`watched`] with the freeze limit, failing the test by name when the call waited for the overlay.
fn on_ui_thread<T>(overlay: &Arc<OverlayHub>, call: impl FnOnce() -> T) -> T {
    let (result, froze) = watched(overlay, FREEZE_LIMIT, call);
    assert!(
        !froze,
        "the call waited for the overlay: the UI thread would freeze while the user chooses"
    );
    result
}

/// The user's answer to the overlay: waits (5 s at most) until it is on screen, then picks `region` or cancels with `None`.
fn answer_overlay(overlay: &OverlayHub, region: Option<Rect<Physical>>) {
    let end = Instant::now() + Duration::from_secs(5);
    // The overlay opens once the worker thread asks for it
    loop {
        // The request on screen is the one to answer
        if let Some(session) = overlay.session() {
            overlay.finish(
                session.id,
                region.map(|rect| Selection {
                    rect,
                    window_id: None,
                    annotated: None,
                }),
            );
            // The request is answered once
            return;
        }
        assert!(Instant::now() < end, "the overlay never opened");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Polls `look` (5 s at most) until it gives a value.
fn wait_for<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(5);
    // One look per pass until the value shows up
    loop {
        // The value is there
        if let Some(value) = look() {
            return value;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A decoded PNG: width, height and the RGBA bytes.
fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
    assert!(png.starts_with(b"\x89PNG"), "the picture is a PNG");
    let image = sx_codecs::decode_image(png, false).expect("the picture decodes");
    (image.width(), image.height(), image.data().to_vec())
}

/// Checks every pixel of `png` against the fixture's formula for the area that starts at virtual (x0, y0) of display `n`.
fn assert_area(png: &[u8], x0: u32, y0: u32, width: u32, height: u32, n: u32) {
    let (w, h, data) = decode(png);
    assert_eq!((w, h), (width, height), "the picture's size");
    // One pixel at a time against `[(3x) mod 256, (5y) mod 256, 100n + 50, 255]`
    for j in 0..height {
        for i in 0..width {
            let at = ((j * width + i) * 4) as usize;
            let want = [
                (((x0 + i) * 3) & 255) as u8,
                (((y0 + j) * 5) & 255) as u8,
                (100 * n + 50) as u8,
                255,
            ];
            assert_eq!(
                data[at..at + 4],
                want,
                "pixel ({i},{j}) of the area at ({x0},{y0})"
            );
        }
    }
}

impl App {
    /// Dispatches the OCR region job (`ocr.start` without a file) as the job handler is called.
    fn start_ocr(&mut self) {
        let overlay = Arc::clone(&self.composed.overlay);
        let dispatcher = &mut self.composed.dispatcher;
        // The job handler runs on the UI thread: it must come back at once
        on_ui_thread(&overlay, || {
            dispatcher
                .dispatch(
                    Request::new("ocr.start", Origin::Job)
                        .params(json!({ "taskSettings": {}, "file": null })),
                )
                .expect("the OCR job is accepted")
        });
    }

    /// The picture of the OCR session, when a window was asked for.
    fn ocr_picture(&self) -> Option<Vec<u8>> {
        self.composed
            .ocr
            .hub()
            .session()
            .and_then(|s| s.png)
            .map(|png| png.as_ref().clone())
    }

    /// The counters of the OCR feature.
    fn ocr_state(&self) -> OcrState {
        self.composed.dispatcher.view().get::<OcrState>().unwrap().clone()
    }
}

/// Control for the freeze tests: the blocking entry point (`start_from_region`, what `ocr.start` called before the fix) DOES
/// wait for the overlay when called on the UI thread, and the watchdog catches it. Without this the tests below could pass
/// because the instrument never fires.
#[test]
fn control_the_watchdog_catches_a_call_that_waits_for_the_overlay() {
    let app = start(&two_displays());
    let host = app.composed.ocr.clone();
    // The call blocks in the overlay's `select`; after the short limit the watchdog cancels the overlay and the call ends
    let (started, froze) = watched(&app.composed.overlay, Duration::from_millis(300), || {
        host.start_from_region()
    });
    assert!(froze, "the blocking call was not caught");
    assert!(!started, "the cancelled pick opens no window");
}

/// Covers: [F-T-10] R-03 row "start the OCR region job, do not answer for 2 s -> frames keep being drawn (the probe answers)"
#[test]
fn the_ocr_region_job_leaves_the_app_drawing_while_the_overlay_waits() {
    let mut app = start(&two_displays());
    // 1. The job comes back at once (the watchdog fails the test when it waits for the overlay)
    app.start_ocr();
    // 2. For two seconds nobody answers; every frame the dispatcher runs and a command round-trips (the probe)
    let begin = Instant::now();
    let mut probes = 0;
    // One frame per pass: pump the queue, open the hash tool, see it open, close it, see it closed
    while begin.elapsed() < Duration::from_secs(2) {
        let frame_start = Instant::now();
        app.composed.dispatcher.pump(256);
        app.composed
            .dispatcher
            .dispatch(Request::new("tools.hash.open", Origin::Ui).params(json!({})))
            .unwrap();
        assert!(
            app.composed.data_tools.hub().is_open(Tool::Hash),
            "the probe command answered"
        );
        app.composed
            .dispatcher
            .dispatch(Request::new("tools.hash.close", Origin::Ui).params(json!({})))
            .unwrap();
        assert!(!app.composed.data_tools.hub().is_open(Tool::Hash));
        // A frame is quick: the UI thread was never held by the overlay
        assert!(
            frame_start.elapsed() < Duration::from_millis(500),
            "a frame took {:?}",
            frame_start.elapsed()
        );
        probes += 1;
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(probes >= 10, "only {probes} frames were drawn in two seconds");
    // 3. The overlay is still waiting for the user, no OCR window was opened, and nothing failed
    assert!(
        app.composed.overlay.session().is_some(),
        "the overlay waits for the user"
    );
    assert_eq!(app.ocr_picture(), None, "no window before the user chose");
    assert_eq!((app.ocr_state().started, app.ocr_state().refused), (1, 0));
    // 4. The user finally picks: the window opens on the picture
    answer_overlay(&app.composed.overlay, Some(rect(10.0, 10.0, 200.0, 100.0)));
    let picture = wait_for("the OCR session", || app.ocr_picture());
    assert_eq!(decode(&picture).0, 200);
}

/// Covers: [F-T-10] R-03 row "answer 200x100 at (10, 10) -> the OCR session picture is 200x100 with the pixels of that area"
#[test]
fn the_picked_region_becomes_the_ocr_picture_with_the_pixels_of_that_area() {
    let mut app = start(&two_displays());
    app.start_ocr();
    // The user drags 200 x 100 at (10, 10) of the first display
    answer_overlay(&app.composed.overlay, Some(rect(10.0, 10.0, 200.0, 100.0)));
    let picture = wait_for("the OCR session", || app.ocr_picture());
    // Every pixel is the fixture's pixel of that area, and the picture belongs to no file
    assert_area(&picture, 10, 10, 200, 100, 0);
    assert_eq!(app.composed.ocr.hub().session().unwrap().source, None);
    // The job is counted once
    assert_eq!((app.ocr_state().started, app.ocr_state().refused), (1, 0));
}

/// Covers: [F-T-10] R-03 row "cancel -> no window, no toast with an error; a second start works"
#[test]
fn a_cancelled_ocr_region_opens_nothing_and_a_second_start_works() {
    let mut app = start(&two_displays());
    // 1. The user cancels the first region
    app.start_ocr();
    answer_overlay(&app.composed.overlay, None);
    // 2. A second start, answered at (20, 30) of the first display, opens the window
    app.start_ocr();
    answer_overlay(&app.composed.overlay, Some(rect(20.0, 30.0, 40.0, 20.0)));
    let picture = wait_for("the OCR session", || app.ocr_picture());
    assert_area(&picture, 20, 30, 40, 20, 0);
    // 3. Only one session was ever opened: the cancelled run left no window behind (session ids count from 1)
    assert_eq!(app.composed.ocr.hub().session().unwrap().id, 1);
    // 4. Nothing was reported as an error: both starts were accepted and none was refused (a refusal is the error toast)
    assert_eq!((app.ocr_state().started, app.ocr_state().refused), (2, 0));
}

/// Covers: [F-T-10] R-03 row "region on the second display with another scale -> the picture has the physical pixel size"
#[test]
fn a_region_on_the_scaled_second_display_has_the_physical_pixel_size() {
    let mut app = start(&two_displays());
    app.start_ocr();
    // The second display sits at x = 400 with scale 2; 300 x 200 physical pixels at (450, 50)
    answer_overlay(&app.composed.overlay, Some(rect(450.0, 50.0, 300.0, 200.0)));
    let picture = wait_for("the OCR session", || app.ocr_picture());
    // The size is physical (300 x 200, not the 150 x 100 of the scaled coordinates) and the pixels are display 2's
    assert_area(&picture, 450, 50, 300, 200, 1);
}

/// Covers: [F-T-10] R-03 "the OCR window's Select region button" must not wait for the overlay on the UI thread
#[test]
fn the_ocr_window_select_region_button_returns_at_once_and_takes_the_picture_later() {
    let app = start(&two_displays());
    // 1. A window that already shows a picture (a 1 x 1 PNG)
    let first = sx_codecs::encode_png(
        &sx_raster::RgbaImage::new(1, 1, vec![9, 9, 9, 255]).unwrap(),
        &sx_codecs::PngOptions::default(),
    )
    .unwrap()
    .bytes
    .unwrap();
    app.composed.ocr.hub().open(Some(first.clone()), None);
    let mut window = OcrWindowState::new(app.composed.ocr.clone());
    window.sync();
    // The first picture is read by the engine (it reads "read" in every picture); the result box is then emptied, so a text
    // that shows up later can only come from a new recognition
    wait_for("the first recognition to end", || {
        window.poll();
        (!window.needs_polling()).then_some(())
    });
    assert_eq!(window.text, "read");
    window.text.clear();
    // 2. The user presses Select region: the call comes back at once and the window waits for the answer
    let overlay = Arc::clone(&app.composed.overlay);
    on_ui_thread(&overlay, || window.apply(OcrAction::SelectRegion));
    assert!(
        window.needs_polling(),
        "the window looks for the answer every frame"
    );
    assert_eq!(window.picture().map(|p| p.as_ref().clone()), Some(first));
    // 3. The user picks 120 x 80 at (30, 40): the next frames take the new picture
    answer_overlay(&overlay, Some(rect(30.0, 40.0, 120.0, 80.0)));
    let picked = wait_for("the window's new picture", || {
        window.poll();
        window
            .picture()
            .map(|p| p.as_ref().clone())
            .filter(|p| decode(p).0 == 120)
    });
    assert_area(&picked, 30, 40, 120, 80, 0);
    // The picked region is read: afterwards the window waits for nothing and shows the recognized text without an error
    wait_for("the picked region to be read", || {
        window.poll();
        (!window.needs_polling()).then_some(())
    });
    assert!(!window.is_busy());
    assert_eq!(window.text, "read");
    assert_eq!(window.view().error, None);
    // 4. A cancelled second pick keeps that picture and the result box as the user left it (a cancel reads nothing again)
    window.text = "typed by the user".to_owned();
    on_ui_thread(&overlay, || window.apply(OcrAction::SelectRegion));
    answer_overlay(&overlay, None);
    wait_for("the cancelled pick to end", || {
        window.poll();
        (!window.needs_polling()).then_some(())
    });
    assert!(!window.is_busy());
    assert_eq!(window.picture().map(|p| p.as_ref().clone()), Some(picked));
    assert_eq!(window.text, "typed by the user");
    assert_eq!(window.view().error, None);
}

/// A PNG of the QR code of `text`, 200 pixels wide, as the generator of the QR tool draws it.
fn qr_png(text: &str) -> Vec<u8> {
    let pixels = sx_tools_data::qr::generate_qr_code(text, 200).expect("a code");
    let raster = sx_raster::RgbaImage::new(pixels.width as u32, pixels.height as u32, pixels.data).unwrap();
    sx_codecs::encode_png(&raster, &sx_codecs::PngOptions::default())
        .unwrap()
        .bytes
        .unwrap()
}

/// Writes a layout folder with one display that shows `png` (its size is the display's size); returns the folder.
fn qr_screen(png: &[u8], tag: &str) -> PathBuf {
    let side = decode(png).0;
    let folder = std::env::temp_dir().join(format!("sx-r03-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("display-1.png"), png).unwrap();
    // One display at the origin, scale 1, as big as the picture
    let bounds = json!({ "x": 0, "y": 0, "width": side, "height": side });
    let layout = json!({ "displays": [{
        "id": "1", "name": "QR", "bounds": bounds, "workArea": bounds,
        "scaleFactor": 1, "isPrimary": true, "image": "display-1.png",
    }] });
    std::fs::write(folder.join("layout.json"), layout.to_string()).unwrap();
    folder
}

/// Covers: [F-T-11] R-03 "`QRCodeScanRegion` | QR window in region-scan mode": the picked region's code is decoded into the window
#[test]
fn the_qr_window_scans_a_drawn_code_in_the_picked_region_without_holding_the_ui_thread() {
    // 1. A screen that shows the code of a known text
    let text = "https://example.test/qr-region?id=42";
    let png = qr_png(text);
    let side = f64::from(decode(&png).0);
    let layout = qr_screen(&png, "qr");
    let mut app = start(&layout);
    // 2. The job opens the QR window in region-scan mode (the command of the `QRCodeScanRegion` job)
    app.composed
        .dispatcher
        .dispatch(Request::new("tools.qr.scan_region", Origin::Job).params(json!({})))
        .unwrap();
    let mut window = QrState::new(app.composed.data_tools.clone());
    let overlay = Arc::clone(&app.composed.overlay);
    // The window takes the request on its first frame: that frame must come back at once
    on_ui_thread(&overlay, || window.sync());
    assert!(window.is_scanning(), "the window waits for the overlay's answer");
    assert_eq!(window.text(), "", "nothing is shown before the user chose");
    // 3. The user picks the whole display; the next frames decode the code into the window
    answer_overlay(&overlay, Some(rect(0.0, 0.0, side, side)));
    wait_for("the scan's answer", || {
        window.poll();
        (!window.is_scanning()).then_some(())
    });
    assert_eq!(window.text(), text);
    // 4. The Scan region button does the same from an open window, and a cancel leaves the text
    on_ui_thread(&overlay, || window.apply(QrAction::ScanRegion));
    assert!(window.is_scanning());
    answer_overlay(&overlay, None);
    wait_for("the cancelled scan to end", || {
        window.poll();
        (!window.is_scanning()).then_some(())
    });
    assert_eq!(window.text(), text, "a cancelled region changes nothing");
    let _ = std::fs::remove_dir_all(layout);
}

/// Covers: [F-T-12] R-03 "`AnalyzeImage` | analyze window that captures a region itself": the region comes through the overlay
#[test]
fn analyze_image_captures_its_region_through_the_overlay() {
    let mut app = start(&two_displays());
    // 1. The window selects a region itself when the option is on
    app.composed.image_tools.hub().set_behavior(Behavior {
        auto_region: true,
        auto_analyze: false,
        auto_copy: false,
    });
    app.composed
        .dispatcher
        .dispatch(Request::new("tools_image.analyze.start", Origin::Job).params(json!({ "file": null })))
        .unwrap();
    let mut window = AnalyzeState::new(app.composed.image_tools.clone());
    let overlay = Arc::clone(&app.composed.overlay);
    // 2. The window's first frame asks for the region and comes back at once
    on_ui_thread(&overlay, || window.sync());
    assert!(window.is_busy(), "the window waits for the overlay's answer");
    assert!(window.picture().is_none());
    // 3. The user picks 200 x 100 at (10, 10): the picture has those pixels
    answer_overlay(&overlay, Some(rect(10.0, 10.0, 200.0, 100.0)));
    let picture = wait_for("the Analyze picture", || {
        window.poll();
        window.picture().map(|p| p.as_ref().clone())
    });
    assert_area(&picture, 10, 10, 200, 100, 0);
    // 4. The Region button again: a cancel keeps the picture
    on_ui_thread(&overlay, || window.apply(AnalyzeAction::Region));
    answer_overlay(&overlay, None);
    wait_for("the cancelled pick to end", || {
        window.poll();
        (!window.is_busy()).then_some(())
    });
    assert_eq!(window.picture().map(|p| p.as_ref().clone()), Some(picture));
}
