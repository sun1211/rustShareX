//! Shared macOS helpers: the screen table with point/physical conversions, and CoreGraphics images as RGBA.
//!
//! Original: `Screen.AllScreens` + `DpiHelper`. Ported from `$TS adapters/displays.ts` (`scaleDipRect`,
//! `pointsToPhysical`, `physicalToPoint`): macOS reports points, the traits speak physical pixels, and every display
//! converts with its own backing scale (the mixed-DPI rule).

use crate::displays::DisplayInfo;
use crate::error::{PlatformError, PlatformResult};
use crate::native::frame;
use objc2::rc::Retained;
use objc2_app_kit::{NSImage, NSScreen};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGBitmapInfo, CGDataProvider, CGDirectDisplayID, CGDisplayBounds, CGDisplayCopyDisplayMode,
    CGDisplayIsBuiltin, CGDisplayIsMain, CGDisplayMode, CGError, CGGetActiveDisplayList, CGImage,
};
use objc2_foundation::{MainThreadMarker, NSNumber, NSString};
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Point, Rect};

/// The most displays asked of the OS at once (macOS supports far fewer).
const MAX_DISPLAYS: usize = 32;

/// A rectangle in points, global top-left coordinates (what CoreGraphics reports).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PointRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// One active display with both coordinate systems.
#[derive(Clone, Debug)]
pub(super) struct Screen {
    /// The public description (physical pixels).
    pub info: DisplayInfo,
    /// The CoreGraphics display id (`info.id` is its decimal text).
    pub cg_id: CGDirectDisplayID,
    /// The display rectangle in points.
    pub points: PointRect,
}

/// Rounds like JS `Math.round` (halves up), the rule of `scaleDipRect`.
fn round_half_up(v: f64) -> f64 {
    (v + 0.5).floor()
}

impl Screen {
    /// Physical position of a point-space coordinate on this screen: the screen's own physical origin plus the offset
    /// from its point origin, scaled by its factor.
    pub fn to_physical(&self, x: f64, y: f64) -> Point<Physical> {
        let s = self.info.scale_factor;
        Point::new(
            self.info.bounds.x + (x - self.points.x) * s,
            self.info.bounds.y + (y - self.points.y) * s,
        )
    }

    /// The inverse of [`Screen::to_physical`]: point-space coordinate of a physical position on this screen.
    pub fn to_points(&self, p: Point<Physical>) -> (f64, f64) {
        let s = self.info.scale_factor;
        (
            self.points.x + (p.x - self.info.bounds.x) / s,
            self.points.y + (p.y - self.info.bounds.y) / s,
        )
    }

    /// True when the point-space coordinate lies on this screen.
    pub fn contains_point(&self, x: f64, y: f64) -> bool {
        x >= self.points.x
            && x < self.points.x + self.points.width
            && y >= self.points.y
            && y < self.points.y + self.points.height
    }
}

/// Backing pixels per point of a display's current mode (2 on Retina, 1 otherwise).
fn display_scale(id: CGDirectDisplayID) -> f64 {
    let mode = CGDisplayCopyDisplayMode(id);
    // The mode's pixel and point widths give the ratio
    match mode.as_deref() {
        Some(m) if CGDisplayMode::width(Some(m)) > 0 => {
            CGDisplayMode::pixel_width(Some(m)) as f64 / CGDisplayMode::width(Some(m)) as f64
        }
        // No mode, or a zero width: assume a plain 1x display
        _ => 1.0,
    }
}

/// The active displays now, in the order of the OS.
pub(super) fn screens() -> PlatformResult<Vec<Screen>> {
    let mut ids = [0 as CGDirectDisplayID; MAX_DISPLAYS];
    let mut count = 0u32;
    // SAFETY: `ids` has room for MAX_DISPLAYS entries, the function writes at most that many, and `count` is a valid
    // out pointer; both outlive the call.
    let status = unsafe { CGGetActiveDisplayList(MAX_DISPLAYS as u32, ids.as_mut_ptr(), &mut count) };
    // Any CoreGraphics error means no reliable layout
    if status != CGError::Success {
        return Err(PlatformError::Io(format!(
            "CGGetActiveDisplayList failed ({})",
            status.0
        )));
    }
    let names = cocoa_screens();
    let active = &ids[..(count as usize).min(MAX_DISPLAYS)];
    // The primary display's scale fixes the grid the origins are laid out in (1.0 when no display is primary)
    let primary_scale = active
        .iter()
        .find(|&&id| CGDisplayIsMain(id))
        .map_or(1.0, |&id| display_scale(id));
    let mut out = Vec::new();
    // One entry per reported display
    for &id in active {
        let b = CGDisplayBounds(id);
        let points = PointRect {
            x: b.origin.x,
            y: b.origin.y,
            width: b.size.width,
            height: b.size.height,
        };
        // Backing scale = backing pixels of the current mode / its width in points (2 on Retina, 1 otherwise)
        let scale = display_scale(id);
        // Physical rectangle: the origin is laid out in the primary display's pixel grid (so displays of different
        // scales never overlap), the size is the display's own pixels
        let bounds = Rect::<Physical>::new(
            round_half_up(points.x * primary_scale),
            round_half_up(points.y * primary_scale),
            round_half_up(points.width * scale),
            round_half_up(points.height * scale),
        );
        let cocoa = names.iter().find(|c| c.cg_id == id);
        let screen = Screen {
            info: DisplayInfo {
                id: id.to_string(),
                // Name from Cocoa, else built-in or by id
                name: match cocoa {
                    Some(c) => c.name.clone(),
                    // Without a Cocoa name: built-in or by id
                    None if CGDisplayIsBuiltin(id) => "Built-in Display".to_owned(),
                    None => format!("Display {id}"),
                },
                bounds,
                work_area: bounds,
                scale_factor: scale,
                is_primary: CGDisplayIsMain(id),
            },
            cg_id: id,
            points,
        };
        // The visible frame (menu bar and Dock removed) is Cocoa data; convert it like the bounds
        let mut screen = screen;
        // Displays Cocoa does not list keep work area = bounds
        if let Some(c) = cocoa {
            let (x0, y0) = (c.visible.x, c.visible.y);
            let tl = screen.to_physical(x0, y0);
            let work = Rect::<Physical>::new(
                round_half_up(tl.x),
                round_half_up(tl.y),
                round_half_up(c.visible.width * scale),
                round_half_up(c.visible.height * scale),
            );
            // Keep the work area inside the bounds even if rounding pushed it out
            screen.info.work_area = work.intersect(&bounds);
        }
        out.push(screen);
    }
    Ok(out)
}

/// What Cocoa knows about a display, converted to global top-left points.
struct CocoaScreen {
    cg_id: CGDirectDisplayID,
    name: String,
    visible: PointRect,
}

/// `NSScreen` names and visible frames, matched to CoreGraphics ids by `NSScreenNumber`.
fn cocoa_screens() -> Vec<CocoaScreen> {
    // SAFETY: NSScreen frame/name reads are plain getters; AppKit documents them for the main thread, but they are
    // safe to read from any thread in practice (no UI state is touched). The marker is only used to call them.
    let mtm = MainThreadMarker::new().unwrap_or_else(|| unsafe { MainThreadMarker::new_unchecked() });
    let all = NSScreen::screens(mtm);
    // Cocoa's y axis points up from the bottom of the primary display: flip with the primary's height
    let primary_height = all.iter().next().map_or(0.0, |s| s.frame().size.height);
    let key = NSString::from_str("NSScreenNumber");
    let mut out = Vec::new();
    // One entry per NSScreen that exposes its display number
    for s in all.iter() {
        let desc = s.deviceDescription();
        // Only screens with a display number
        let Some(number) = desc
            .objectForKey(&key)
            .and_then(|n| n.downcast::<NSNumber>().ok())
        else {
            // A screen without a number cannot be matched
            continue;
        };
        let v = s.visibleFrame();
        out.push(CocoaScreen {
            cg_id: number.unsignedIntValue(),
            name: s.localizedName().to_string(),
            // Flip y: top-left origin = primary height - (bottom + height)
            visible: PointRect {
                x: v.origin.x,
                y: primary_height - (v.origin.y + v.size.height),
                width: v.size.width,
                height: v.size.height,
            },
        });
    }
    out
}

/// The screen that holds a point-space coordinate; the primary one when none does (a pointer in a gap).
pub(super) fn screen_at_point(screens: &[Screen], x: f64, y: f64) -> Option<&Screen> {
    // Prefer the display that really contains the coordinate
    screens
        .iter()
        .find(|s| s.contains_point(x, y))
        .or_else(|| screens.iter().find(|s| s.info.is_primary))
        .or_else(|| screens.first())
}

/// The screen whose physical bounds contain `p`.
pub(super) fn screen_at_physical(screens: &[Screen], p: Point<Physical>) -> Option<&Screen> {
    screens.iter().find(|s| s.info.bounds.contains(p))
}

/// Converts a point-space rectangle (windows) to a physical one by the screen holding its centre.
pub(super) fn rect_to_physical(screens: &[Screen], r: PointRect) -> Rect<Physical> {
    // The display holding the centre decides the scale (a window straddling two displays counts for the larger part)
    let Some(screen) = screen_at_point(screens, r.x + r.width / 2.0, r.y + r.height / 2.0) else {
        // No display known: leave the rectangle as it is
        return Rect::new(r.x, r.y, r.width, r.height);
    };
    let tl = screen.to_physical(r.x, r.y);
    let s = screen.info.scale_factor;
    Rect::new(
        round_half_up(tl.x),
        round_half_up(tl.y),
        round_half_up(r.width * s),
        round_half_up(r.height * s),
    )
}

/// The pointer position in global points (top-left origin), `None` when the OS gives no event.
pub(super) fn pointer_points() -> Option<CGPoint> {
    // An event created from nothing carries the current pointer location
    let event = objc2_core_graphics::CGEvent::new(None)?;
    Some(objc2_core_graphics::CGEvent::location(Some(&event)))
}

/// The byte order of a 32-bit CoreGraphics pixel as indexes of R, G, B, A in memory; `None` for other layouts.
fn channel_order(info: CGBitmapInfo) -> Option<([usize; 4], bool)> {
    let alpha = info.0 & 0x1F;
    let order = info.0 & 0x7000;
    // Alpha first (ARGB-like) or last (RGBA-like); 5 and 6 are "none": the byte is padding
    let first = matches!(alpha, 2 | 4 | 6);
    let last = matches!(alpha, 1 | 3 | 5);
    let premultiplied = matches!(alpha, 1 | 2);
    let little = order == 0x2000;
    let big = order == 0x0000 || order == 0x4000;
    // Memory order of the four bytes for each combination
    let idx = match (little, big, first, last) {
        // 32-bit little endian with alpha first reads B, G, R, A in memory
        (true, _, true, _) => [2, 1, 0, 3],
        // 32-bit little endian with alpha last reads A, B, G, R in memory
        (true, _, _, true) => [3, 2, 1, 0],
        // Big endian (the default) with alpha first reads A, R, G, B
        (_, true, true, _) => [1, 2, 3, 0],
        // Big endian with alpha last reads R, G, B, A
        (_, true, _, true) => [0, 1, 2, 3],
        // 16-bit orders, float components, or no alpha info at all
        _ => return None,
    };
    Some((idx, premultiplied))
}

/// A CoreGraphics image as straight-alpha RGBA. `opaque` forces alpha 255 (screen grabs). Only 8-bit, 32-bit-per-pixel
/// images are supported; anything else (HDR, 16 bit) is `Unsupported`.
pub(super) fn cg_image_to_rgba(image: &CGImage, opaque: bool) -> PlatformResult<RgbaImage> {
    let (w, h) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    // Only the common 8-bit BGRA/RGBA layouts are decoded
    if CGImage::bits_per_pixel(Some(image)) != 32 || CGImage::bits_per_component(Some(image)) != 8 {
        return Err(PlatformError::Unsupported("capture.pixel-format"));
    }
    // Layouts with no alpha position or other widths
    let Some((order, premultiplied)) = channel_order(CGImage::bitmap_info(Some(image))) else {
        // Not decodable here
        return Err(PlatformError::Unsupported("capture.pixel-format"));
    };
    let provider = CGImage::data_provider(Some(image))
        .ok_or_else(|| PlatformError::Io("the image has no pixel data".into()))?;
    let data = CGDataProvider::data(Some(&provider))
        .ok_or_else(|| PlatformError::Io("the image data could not be copied".into()))?;
    let (w32, h32) = (
        u32::try_from(w).map_err(|_| PlatformError::Io("image too wide".into()))?,
        u32::try_from(h).map_err(|_| PlatformError::Io("image too tall".into()))?,
    );
    // SAFETY: `data` is the copy the provider made for this call and no other handle to it exists, so its bytes do not change
    // while they are read; reading them in place saves a second full-size copy (row K-01)
    let bytes = unsafe { data.as_bytes_unchecked() };
    // One pass from the OS bytes into the picture's own buffer; premultiplied sources (cursors) become straight alpha
    frame::rgba_image_from_rows(
        bytes,
        w32,
        h32,
        CGImage::bytes_per_row(Some(image)),
        order,
        opaque,
        premultiplied && !opaque,
    )
    .ok_or_else(|| PlatformError::Io("the image data does not match its size".into()))
}

/// The PNG bytes of an `NSImage`, `None` when it cannot be rendered.
pub(super) fn ns_image_png(image: &Retained<NSImage>) -> Option<Vec<u8>> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::NSDictionary;
    // TIFF is the lingua franca of NSImage; the bitmap rep re-encodes it
    let tiff = image.TIFFRepresentation()?;
    let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
    // SAFETY: an empty property dictionary is a valid argument of representationUsingType:properties:.
    let png =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}
