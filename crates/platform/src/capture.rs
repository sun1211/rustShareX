//! `ScreenCapturer`, `CursorSource` and `WallpaperReader` (architect §7.11).
//!
//! Original: `Screenshot.CaptureRectangle` / `CaptureActiveWindow`, `CursorData`, `IDesktopWallpaperService`.
//! Ported from: `$TS packages/core/src/interfaces/capture.ts`. Pixels cross as [`RgbaImage`], never as JSON.

use crate::error::{PlatformError, PlatformResult};
use std::time::Duration;
use sx_contracts::cancel::Cancel;
use sx_contracts::cursor::CursorShape;
use sx_contracts::image::{EncodedImage, RgbaImage};
use sx_geometry::{Physical, Point, Rect};

/// One captured display or window.
#[derive(Clone, Debug, PartialEq)]
pub struct CapturedFrame {
    /// The pixels.
    pub image: RgbaImage,
    /// Where the frame sits, in physical virtual-screen pixels.
    pub bounds: Rect<Physical>,
    /// Backing scale of the display it came from.
    pub scale_factor: f64,
}

/// What a capturer can do beyond whole displays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaptureSupport {
    /// Whole displays.
    Displays,
    /// One window.
    Window,
    /// The cursor drawn into the frame.
    Cursor,
    /// A window with a transparent background.
    TransparentWindow,
    /// HDR displays.
    Hdr,
}

/// Which displays to capture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DisplayCaptureRequest {
    /// Display ids; `None` captures every display.
    pub display_ids: Option<Vec<String>>,
    /// Draw the cursor into the frames. Ignored when `max_pixels` is set.
    pub include_cursor: bool,
    /// When set, each frame is cut to at most this many pixels on a side, taken from the display's top-left corner, before it
    /// is handed over (a warm-up needs the OS set-up of a grab, not the picture). `bounds` and `scale_factor` still describe
    /// the whole display. `Some(0)` is `Invalid`; `None` is the whole display.
    pub max_pixels: Option<u32>,
}

/// Which window of this process to photograph by its own pixels ([`ScreenCapturer::capture_own_window`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnWindowRequest {
    /// The window's title (empty when it has none); it tells apart two windows at one place.
    pub title: String,
    /// Where the whole window (title bar included) sits on the screen, in points: x, y, width, height.
    pub outer: [f64; 4],
}

/// Which window to capture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowCaptureRequest {
    /// Id from the `WindowInspector`.
    pub window_id: String,
    /// Draw the cursor into the frame.
    pub include_cursor: bool,
    /// Transparent background (needs [`CaptureSupport::TransparentWindow`]).
    pub transparent: bool,
    /// Only the client area.
    pub client_area_only: bool,
}

/// Takes screenshots.
pub trait ScreenCapturer: Send + Sync {
    /// What this capturer supports.
    fn supports(&self) -> Vec<CaptureSupport>;
    /// One frame per requested display; `Permission` when the OS refuses, `Cancelled` when `cancel` is set.
    fn capture_displays(
        &self,
        request: &DisplayCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Vec<CapturedFrame>>;
    /// One frame of one window; `NotFound` for an unknown id.
    fn capture_window(
        &self,
        request: &WindowCaptureRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame>;
    /// One frame of one window of this process, made of that window's own pixels only: a window in front of it, the wallpaper
    /// and other apps never show in it (the window server renders the one window). The e2e screenshot uses it (owner decision
    /// D7). `Unsupported` where the OS has no such call (the caller then crops a screen capture), `NotFound` when no window
    /// of this process is at that place.
    fn capture_own_window(
        &self,
        request: &OwnWindowRequest,
        cancel: &dyn Cancel,
    ) -> PlatformResult<CapturedFrame> {
        // Not every OS can: the default says so and changes nothing
        let _ = (request, cancel);
        Err(PlatformError::Unsupported("capture.window.own"))
    }
}

/// The mouse cursor at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorSnapshot {
    /// The cursor picture rendered at `scale_factor`.
    pub image: RgbaImage,
    /// Hotspot in points from the image's top-left corner.
    pub hotspot: Point<Physical>,
    /// Where the hotspot is, in physical virtual-screen pixels.
    pub position: Point<Physical>,
    /// Backing scale of the display under the cursor.
    pub scale_factor: f64,
}

/// Reads the cursor.
pub trait CursorSource: Send + Sync {
    /// `None` when the cursor is hidden or the OS cannot tell.
    fn snapshot(&self) -> PlatformResult<Option<CursorSnapshot>>;

    /// Which known cursor is shown; `None` for a program's own cursor or when the OS cannot tell.
    fn shape(&self) -> Option<CursorShape> {
        None
    }
}

/// How the OS lays the wallpaper out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WallpaperLayout {
    /// Centred, original size.
    Center,
    /// Tiled.
    Tile,
    /// Stretched to the display.
    Stretch,
    /// Scaled to fit inside.
    Fit,
    /// Scaled to cover.
    Fill,
}

/// The wallpaper picture and its layout.
#[derive(Clone, Debug, PartialEq)]
pub struct DesktopWallpaper {
    /// The file as stored.
    pub image: EncodedImage,
    /// The OS layout.
    pub layout: WallpaperLayout,
}

/// Reads the desktop wallpaper.
pub trait WallpaperReader: Send + Sync {
    /// `None` when it cannot be located or read.
    fn read(&self) -> PlatformResult<Option<DesktopWallpaper>>;
}

/// A part of the screen to deliver as a stream of pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenStreamRequest {
    /// The part, on one display.
    pub area: Rect<Physical>,
    /// The most pictures per second.
    pub fps: u32,
    /// Titles of windows of this app that are not in the pictures: what lies behind them is.
    pub hidden: Vec<String>,
}

/// One picture of a stream.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamPicture {
    /// NV12 without gaps between the lines, BT.709 with values from 16 to 235.
    pub nv12: Vec<u8>,
    /// When it is on the screen (at most the next refresh of the display), in milliseconds of [`crate::time::Clock::uptime_ms`].
    pub time_ms: f64,
}

/// A running stream of the screen without the pointer. Dropping it ends it.
pub trait ScreenStream: Send {
    /// Width and height of every picture, both even.
    fn size(&self) -> (u32, u32);
    /// The next picture, waiting at most `timeout`: `None` when nothing on the screen changed. An error is the end of the stream.
    fn next(&mut self, timeout: Duration) -> PlatformResult<Option<StreamPicture>>;
}

/// Records the screen through the OS itself.
pub trait ScreenStreamer: Send + Sync {
    /// Starts a stream; `Permission` or `Unsupported` leaves the recording to FFmpeg's own device.
    fn start(&self, request: &ScreenStreamRequest) -> PlatformResult<Box<dyn ScreenStream>>;
}
