//! Fakes for display, capture, window, cursor and wallpaper traits.
//!
//! Original: none. Ported from: `$TS apps/desktop/src/main/adapters/{fixture-screen-capturer,fake-windows}.ts` and
//! `packages/core/src/testing/fakes/fake-capture.ts`.

use super::lock;
use crate::capture::{
    CaptureSupport, CapturedFrame, CursorSnapshot, CursorSource, DesktopWallpaper, DisplayCaptureRequest,
    ScreenCapturer, WallpaperReader, WindowCaptureRequest,
};
use crate::displays::{DisplayInfo, Displays, DisplaysSink};
use crate::error::{PlatformError, PlatformResult};
use crate::windows::{ControlInfo, WindowController, WindowDetail, WindowInfo, WindowInspector};
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::cursor::CursorShape;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Point, Rect};

/// One display of a layout with its decoded picture.
#[derive(Clone)]
struct FixtureDisplay {
    info: DisplayInfo,
    image: RgbaImage,
}

/// Reads a number field of a layout rectangle.
fn num(v: &Value, key: &str) -> PlatformResult<f64> {
    v.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| PlatformError::Invalid(format!("layout field {key} is missing or not a number")))
}

/// Reads `{x, y, width, height}`.
fn rect(v: Option<&Value>, what: &str) -> PlatformResult<Rect<Physical>> {
    let v = v.ok_or_else(|| PlatformError::Invalid(format!("layout has no {what}")))?;
    Ok(Rect::new(
        num(v, "x")?,
        num(v, "y")?,
        num(v, "width")?,
        num(v, "height")?,
    ))
}

/// Decodes a PNG file to RGBA8.
fn decode_png(bytes: &[u8]) -> PlatformResult<RgbaImage> {
    let invalid = |e: png::DecodingError| PlatformError::Invalid(format!("png: {e}"));
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Expand palettes and low bit depths so the output is 8-bit samples.
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(invalid)?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(invalid)?;
    let raw = buf.get(..info.buffer_size()).unwrap_or(&[]);
    // Normalise every colour type to RGBA.
    let data: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        // The decoder was told to expand palettes, so this cannot happen.
        png::ColorType::Indexed => return Err(PlatformError::Invalid("indexed png was not expanded".into())),
    };
    Ok(RgbaImage {
        width: info.width,
        height: info.height,
        data: data.into(),
    })
}

/// The top-left corner of `image`, at most `limit` pixels on a side; the whole picture without a limit or under it.
fn limit_pixels(image: &RgbaImage, limit: Option<u32>) -> RgbaImage {
    // No limit: the whole display
    let Some(limit) = limit else {
        return image.clone();
    };
    let (w, h) = (image.width.min(limit), image.height.min(limit));
    // A picture already under the limit is returned as it is
    if (w, h) == (image.width, image.height) {
        return image.clone();
    }
    crop(image, 0, 0, w, h)
}

/// Cuts `area` (pixels, already inside the image) out of `image`.
fn crop(image: &RgbaImage, x: u32, y: u32, w: u32, h: u32) -> RgbaImage {
    let stride = image.width as usize * 4;
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    // Copy each row of the area.
    for row in y..y + h {
        let start = row as usize * stride + x as usize * 4;
        out.extend_from_slice(image.data.get(start..start + w as usize * 4).unwrap_or(&[]));
    }
    RgbaImage {
        width: w,
        height: h,
        data: out.into(),
    }
}

/// Serves captures from a display-layout fixture folder (`SHAREX_E2E_FAKE_CAPTURE` of `$TS`): one PNG per display, so
/// captures return known pixels on any machine. It is also the [`Displays`] source of that layout.
#[derive(Clone)]
pub struct FixtureScreenCapturer {
    displays: Arc<Vec<FixtureDisplay>>,
    windows: Arc<Mutex<Vec<WindowInfo>>>,
    window_requests: Arc<Mutex<Vec<WindowCaptureRequest>>>,
    denied: Arc<AtomicBool>,
    sink: Arc<Mutex<Option<DisplaysSink>>>,
}

impl FixtureScreenCapturer {
    /// Loads `<folder>/layout.json` and the PNG each display names; a layout without displays is `Invalid`.
    pub fn from_folder(folder: &Path) -> PlatformResult<Self> {
        let io = |e: std::io::Error| PlatformError::Io(e.to_string());
        let text = std::fs::read_to_string(folder.join("layout.json")).map_err(io)?;
        let layout: Value = serde_json::from_str(&text).map_err(|e| PlatformError::Invalid(e.to_string()))?;
        let entries = layout
            .get("displays")
            .and_then(Value::as_array)
            .filter(|d| !d.is_empty())
            .ok_or_else(|| PlatformError::Invalid("the fake display layout has no displays".into()))?;
        let mut displays = Vec::new();
        // One display per layout entry, its picture decoded now so a broken fixture fails at setup.
        for entry in entries {
            let text_of = |k: &str| entry.get(k).and_then(Value::as_str).map(str::to_owned);
            let file =
                text_of("image").ok_or_else(|| PlatformError::Invalid("display has no image".into()))?;
            let image = decode_png(&std::fs::read(folder.join(&file)).map_err(io)?)?;
            displays.push(FixtureDisplay {
                info: DisplayInfo {
                    id: text_of("id").ok_or_else(|| PlatformError::Invalid("display has no id".into()))?,
                    name: text_of("name").unwrap_or_default(),
                    bounds: rect(entry.get("bounds"), "bounds")?,
                    work_area: rect(entry.get("workArea"), "workArea")?,
                    scale_factor: num(entry, "scaleFactor")?,
                    is_primary: entry.get("isPrimary").and_then(Value::as_bool).unwrap_or(false),
                },
                image,
            });
        }
        Ok(Self {
            displays: Arc::new(displays),
            windows: Arc::default(),
            window_requests: Arc::default(),
            denied: Arc::default(),
            sink: Arc::default(),
        })
    }

    /// Makes `windows` capturable (and returns this capturer for chaining).
    pub fn with_windows(self, windows: Vec<WindowInfo>) -> Self {
        *lock(&self.windows) = windows;
        self
    }

    /// While true every capture fails like macOS without Screen Recording permission.
    pub fn set_screen_denied(&self, denied: bool) {
        self.denied.store(denied, Ordering::Release);
    }

    /// The window requests received so far.
    pub fn window_requests(&self) -> Vec<WindowCaptureRequest> {
        lock(&self.window_requests).clone()
    }

    /// Fires the layout-change notification, as the OS does after a monitor was plugged in.
    pub fn notify_layout_changed(&self) {
        if let Some(sink) = lock(&self.sink).as_ref() {
            sink();
        }
    }

    fn check(&self, cancel: &dyn Cancel) -> PlatformResult<()> {
        // A cancelled call stops before touching anything; a denied permission yields no picture.
        if cancel.is_cancelled() {
            // Report cancellation before anything else.
            return Err(PlatformError::Cancelled);
        }
        // Permission is revoked through the test switch.
        if self.denied.load(Ordering::Acquire) {
            // Same error a real denied capture gives.
            return Err(PlatformError::Permission("screen recording".into()));
        }
        Ok(())
    }
}

impl Displays for FixtureScreenCapturer {
    fn list(&self) -> PlatformResult<Vec<DisplayInfo>> {
        Ok(self.displays.iter().map(|d| d.info.clone()).collect())
    }

    fn set_change_sink(&self, sink: DisplaysSink) -> PlatformResult<()> {
        *lock(&self.sink) = Some(sink);
        Ok(())
    }
}

impl ScreenCapturer for FixtureScreenCapturer {
    fn supports(&self) -> Vec<CaptureSupport> {
        // Window capture is served only when a fake window list exists.
        if lock(&self.windows).is_empty() {
            vec![CaptureSupport::Displays]
        } else {
            vec![
                CaptureSupport::Displays,
                CaptureSupport::Window,
                CaptureSupport::TransparentWindow,
            ]
        }
    }

    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>> {
        self.check(cancel)?;
        // No pixels at all is a bad request
        if request.max_pixels == Some(0) {
            return Err(PlatformError::Invalid("max_pixels must be positive".into()));
        }
        // An unknown display id is an error, not an empty result.
        if let Some(ids) = &request.display_ids {
            if let Some(bad) = ids
                .iter()
                .find(|id| !self.displays.iter().any(|d| &d.info.id == *id))
            {
                // Fail the whole call rather than return a partial set.
                return Err(PlatformError::NotFound(format!("display {bad}")));
            }
        }
        Ok(self
            .displays
            .iter()
            .filter(|d| {
                request
                    .display_ids
                    .as_ref()
                    .is_none_or(|ids| ids.contains(&d.info.id))
            })
            .map(|d| CapturedFrame {
                image: limit_pixels(&d.image, request.max_pixels),
                bounds: d.info.bounds,
                scale_factor: d.info.scale_factor,
            })
            .collect())
    }

    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        self.check(cancel)?;
        lock(&self.window_requests).push(request.clone());
        let window = lock(&self.windows)
            .iter()
            .find(|w| w.id == request.window_id)
            .cloned()
            .ok_or_else(|| PlatformError::NotFound(format!("window {}", request.window_id)))?;
        // The display holding the window's top-left corner supplies the pixels.
        let corner = Point::<Physical>::new(window.bounds.x, window.bounds.y);
        let display = self
            .displays
            .iter()
            .find(|d| d.info.bounds.contains(corner))
            .ok_or_else(|| PlatformError::NotFound("the window is on no display".into()))?;
        // Cut the window out in display-image pixels, clipped to the display.
        let area = window.bounds.intersect(&display.info.bounds);
        let ox = area.x - display.info.bounds.x;
        let oy = area.y - display.info.bounds.y;
        let image = crop(
            &display.image,
            to_px(ox),
            to_px(oy),
            to_px(area.width),
            to_px(area.height),
        );
        Ok(CapturedFrame {
            image,
            bounds: area,
            scale_factor: display.info.scale_factor,
        })
    }
}

/// A layout coordinate as a pixel index; negative values clamp to 0.
fn to_px(v: f64) -> u32 {
    // Layout values are whole numbers inside the image, so the rounding only guards against float noise.
    v.max(0.0).round() as u32
}

/// A window list the test controls; also records what the controller was asked to do.
#[derive(Clone, Default)]
pub struct ScriptedWindowInspector {
    state: Arc<Mutex<WindowState>>,
}

#[derive(Default)]
struct WindowState {
    windows: Vec<WindowInfo>,
    active: Option<String>,
    details: Vec<(String, Vec<WindowDetail>)>,
    fullscreen: bool,
    calls: Vec<String>,
    cursor: Option<Point<Physical>>,
    /// The platform refuses to change another app's window level and opacity, like macOS.
    refuses_window_settings: bool,
}

impl ScriptedWindowInspector {
    /// An empty desktop.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the windows (z-order, top first) and the active one.
    pub fn set_windows(&self, windows: Vec<WindowInfo>, active: Option<&str>) {
        let mut s = lock(&self.state);
        s.windows = windows;
        s.active = active.map(str::to_owned);
    }

    /// Sets the inspect rows of one window.
    pub fn set_details(&self, id: &str, rows: Vec<WindowDetail>) {
        lock(&self.state).details.push((id.to_owned(), rows));
    }

    /// Makes the desktop refuse Always on top and opacity like macOS does: the capability answers are `false` and the calls fail.
    pub fn refuse_window_settings(&self) {
        lock(&self.state).refuses_window_settings = true;
    }

    /// Sets whether a fullscreen app owns the display.
    pub fn set_fullscreen(&self, on: bool) {
        lock(&self.state).fullscreen = on;
    }

    /// Controller calls so far, as `name:id:value` lines.
    pub fn calls(&self) -> Vec<String> {
        lock(&self.state).calls.clone()
    }

    /// Where the cursor was last put.
    pub fn cursor(&self) -> Option<Point<Physical>> {
        lock(&self.state).cursor
    }

    fn known(&self, id: &str) -> PlatformResult<()> {
        // Every controller call needs an existing window.
        if lock(&self.state).windows.iter().any(|w| w.id == id) {
            Ok(())
        } else {
            Err(PlatformError::NotFound(format!("window {id}")))
        }
    }
}

impl WindowInspector for ScriptedWindowInspector {
    fn active_window(&self) -> PlatformResult<Option<WindowInfo>> {
        let s = lock(&self.state);
        Ok(s.active
            .as_ref()
            .and_then(|id| s.windows.iter().find(|w| &w.id == id).cloned()))
    }

    fn list_windows(&self, include_children: bool) -> PlatformResult<Vec<WindowInfo>> {
        // Child windows appear only when asked for.
        Ok(lock(&self.state)
            .windows
            .iter()
            .filter(|w| include_children || w.parent_id.is_none())
            .cloned()
            .collect())
    }

    fn describe(&self, id: &str) -> PlatformResult<Vec<WindowDetail>> {
        self.known(id)?;
        Ok(lock(&self.state)
            .details
            .iter()
            .find(|(w, _)| w == id)
            .map(|(_, rows)| rows.clone())
            .unwrap_or_default())
    }

    fn control_at(&self, point: Point<Physical>) -> PlatformResult<Option<ControlInfo>> {
        // The deepest (last listed) window containing the point stands in for the control.
        Ok(lock(&self.state)
            .windows
            .iter()
            .rev()
            .find(|w| w.bounds.contains(point))
            .map(|w| ControlInfo {
                window: w.clone(),
                details: Vec::new(),
            }))
    }

    fn is_fullscreen_active(&self) -> PlatformResult<bool> {
        Ok(lock(&self.state).fullscreen)
    }
}

impl WindowController for ScriptedWindowInspector {
    fn can_set_top_most(&self) -> bool {
        !lock(&self.state).refuses_window_settings
    }

    fn can_set_opacity(&self) -> bool {
        !lock(&self.state).refuses_window_settings
    }

    fn set_top_most(&self, id: &str, on: bool) -> PlatformResult<()> {
        self.known(id)?;
        // A platform that refuses answers like macOS does
        if !self.can_set_top_most() {
            return Err(PlatformError::Unsupported("window.topMost"));
        }
        lock(&self.state).calls.push(format!("top-most:{id}:{on}"));
        Ok(())
    }

    fn set_borderless(&self, id: &str, on: bool) -> PlatformResult<()> {
        self.known(id)?;
        lock(&self.state).calls.push(format!("borderless:{id}:{on}"));
        Ok(())
    }

    fn set_opacity(&self, id: &str, percent: u8) -> PlatformResult<()> {
        // Opacity below 10 % would make a window impossible to find again.
        if !(10..=100).contains(&percent) {
            return Err(PlatformError::Invalid(format!("opacity {percent}")));
        }
        self.known(id)?;
        // A platform that refuses answers like macOS does
        if !self.can_set_opacity() {
            return Err(PlatformError::Unsupported("window.opacity"));
        }
        lock(&self.state).calls.push(format!("opacity:{id}:{percent}"));
        Ok(())
    }

    fn set_cursor_position(&self, point: Point<Physical>) -> PlatformResult<()> {
        lock(&self.state).cursor = Some(point);
        Ok(())
    }
}

/// A cursor and a wallpaper the test sets.
#[derive(Clone, Default)]
pub struct FakeCursorAndWallpaper {
    cursor: Arc<Mutex<Option<CursorSnapshot>>>,
    shape: Arc<Mutex<Option<CursorShape>>>,
    wallpaper: Arc<Mutex<Option<DesktopWallpaper>>>,
}

impl FakeCursorAndWallpaper {
    /// Nothing set: both reads give `None`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the cursor (`None` hides it).
    pub fn set_cursor(&self, cursor: Option<CursorSnapshot>) {
        *lock(&self.cursor) = cursor;
    }

    /// Sets the kind of the cursor.
    pub fn set_shape(&self, shape: Option<CursorShape>) {
        *lock(&self.shape) = shape;
    }

    /// Sets the wallpaper.
    pub fn set_wallpaper(&self, wallpaper: Option<DesktopWallpaper>) {
        *lock(&self.wallpaper) = wallpaper;
    }
}

impl CursorSource for FakeCursorAndWallpaper {
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>> {
        Ok(lock(&self.cursor).clone())
    }

    fn shape(&self) -> Option<CursorShape> {
        *lock(&self.shape)
    }
}

impl WallpaperReader for FakeCursorAndWallpaper {
    fn read(&self) -> PlatformResult<Option<DesktopWallpaper>> {
        Ok(lock(&self.wallpaper).clone())
    }
}
