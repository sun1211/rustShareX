//! `ScreenCapturer`, `CursorSource` and `WallpaperReader` (architect §7.11).
//!
//! Original: `Screenshot.CaptureRectangle` / `CaptureActiveWindow`, `CursorData`, `IDesktopWallpaperService`.
//! Ported from: `$TS packages/core/src/interfaces/capture.ts`. Pixels cross as [`RgbaImage`], never as JSON.

use crate::error::PlatformResult;
use sx_contracts::cancel::Cancel;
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
    /// Draw the cursor into the frames.
    pub include_cursor: bool,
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
