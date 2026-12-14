//! One shot: capture the displays, join them into the virtual screen, crop the region, hand the picture over.
//!
//! Original: `Screenshot.CaptureRectangle`. Ported from: `$TS` `CaptureService.capture` as the auto capture calls it.
//! The task pipeline behind it (R5-10) is not built; [`ShotSink`] is the small handle it will implement.

use crate::model::{Region, ShotKind};
use std::sync::Arc;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::RgbaImage;
use sx_platform::capture::{CapturedFrame, DisplayCaptureRequest, ScreenCapturer};

/// Most bytes one joined virtual screen may take (guards against a hostile or broken layout).
pub const MAX_SCREEN_BYTES: u64 = 1 << 30;

/// One finished shot, ready for the task pipeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    /// Full screen or region.
    pub kind: ShotKind,
    /// The region that was cropped (`CaptureCustomRegion`); `None` for the full screen.
    pub region: Option<Region>,
    /// The pixels.
    pub image: RgbaImage,
    /// After-capture tasks this run chose (`AnnotateImage` already removed); `None` leaves them to the default task settings.
    pub after_capture: Option<u32>,
}

/// Why a shot did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotError {
    /// The screen could not be captured, or the region lies outside it.
    Capture,
    /// The run was stopped while the capture was under way.
    Cancelled,
    /// The pipeline refused the picture.
    Deliver,
}

/// Where finished shots go: the tasks feature (R5-10) turns them into a task per shot.
pub trait ShotSink: Send + Sync {
    /// Takes the shot; an error ends the run.
    fn deliver(&self, shot: Shot) -> Result<(), ShotError>;
}

/// The joined virtual screen and where its top-left corner sits in virtual-screen coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    /// All displays in one picture.
    pub image: RgbaImage,
    /// Virtual-screen x of the left edge.
    pub origin_x: i64,
    /// Virtual-screen y of the top edge.
    pub origin_y: i64,
}

/// Joins display frames into one picture; gaps stay transparent black. `None` for no frames, a frame whose pixel
/// buffer does not match its size, or a screen above [`MAX_SCREEN_BYTES`].
pub fn join_frames(frames: &[CapturedFrame]) -> Option<Screen> {
    // The frame positions in whole pixels and the outer edges of all frames.
    let placed: Vec<(i64, i64, &RgbaImage)> = frames
        .iter()
        .map(|f| (f.bounds.x.round() as i64, f.bounds.y.round() as i64, &f.image))
        .collect();
    let left = placed.iter().map(|p| p.0).min()?;
    let top = placed.iter().map(|p| p.1).min()?;
    let right = placed
        .iter()
        .map(|p| p.0.saturating_add(i64::from(p.2.width)))
        .max()?;
    let bottom = placed
        .iter()
        .map(|p| p.1.saturating_add(i64::from(p.2.height)))
        .max()?;
    let width = u32::try_from(right.checked_sub(left)?).ok()?;
    let height = u32::try_from(bottom.checked_sub(top)?).ok()?;
    // The byte size, checked before anything is allocated.
    let bytes = u64::from(width).checked_mul(u64::from(height))?.checked_mul(4)?;
    // An empty or oversized screen is refused.
    if bytes == 0 || bytes > MAX_SCREEN_BYTES {
        // Nothing sensible to join.
        return None;
    }
    let mut data = vec![0u8; usize::try_from(bytes).ok()?];
    let stride = usize::try_from(width).ok()?.checked_mul(4)?;
    // Copy every frame row by row into place.
    for (x, y, image) in &placed {
        let row_len = usize::try_from(image.width).ok()?.checked_mul(4)?;
        // A buffer of the wrong size would make the row slices wrong: refuse it.
        if image.data.len() != row_len.checked_mul(usize::try_from(image.height).ok()?)? {
            return None;
        }
        let dx = usize::try_from(x - left).ok()?;
        let dy = usize::try_from(y - top).ok()?;
        // One source row at a time.
        for row in 0..usize::try_from(image.height).ok()? {
            let src = image.data.get(row * row_len..(row + 1) * row_len)?;
            let start = (dy + row).checked_mul(stride)?.checked_add(dx.checked_mul(4)?)?;
            data.get_mut(start..start.checked_add(row_len)?)?
                .copy_from_slice(src);
        }
    }
    Some(Screen {
        image: RgbaImage {
            width,
            height,
            data: data.into(),
        },
        origin_x: left,
        origin_y: top,
    })
}

/// Crops `region` (virtual-screen coordinates) out of the screen, keeping the part that lies on it; `None` when the
/// region does not touch the screen.
pub fn crop_region(screen: &Screen, region: Region) -> Option<RgbaImage> {
    // The overlap of the region and the screen, in screen-picture coordinates.
    let x0 = i64::from(region.x).max(screen.origin_x) - screen.origin_x;
    let y0 = i64::from(region.y).max(screen.origin_y) - screen.origin_y;
    let x1 = (i64::from(region.x) + i64::from(region.width))
        .min(screen.origin_x + i64::from(screen.image.width))
        - screen.origin_x;
    let y1 = (i64::from(region.y) + i64::from(region.height))
        .min(screen.origin_y + i64::from(screen.image.height))
        - screen.origin_y;
    // No overlap: nothing to crop.
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let width = u32::try_from(x1 - x0).ok()?;
    let height = u32::try_from(y1 - y0).ok()?;
    let stride = usize::try_from(screen.image.width).ok()?.checked_mul(4)?;
    let row_len = usize::try_from(width).ok()?.checked_mul(4)?;
    let mut data = Vec::with_capacity(row_len.checked_mul(usize::try_from(height).ok()?)?);
    // One row at a time from the picture.
    for row in 0..usize::try_from(height).ok()? {
        let start = (usize::try_from(y0).ok()? + row)
            .checked_mul(stride)?
            .checked_add(usize::try_from(x0).ok()?.checked_mul(4)?)?;
        data.extend_from_slice(screen.image.data.get(start..start.checked_add(row_len)?)?);
    }
    Some(RgbaImage {
        width,
        height,
        data: data.into(),
    })
}

/// Takes one shot: the whole screen, or `region` of it.
pub fn take_shot(
    capturer: &Arc<dyn ScreenCapturer>,
    region: Option<Region>,
    after_capture: Option<u32>,
    cancel: &dyn Cancel,
) -> Result<Shot, ShotError> {
    // A run stopped before the capture starts takes no picture.
    if cancel.is_cancelled() {
        return Err(ShotError::Cancelled);
    }
    // 1. Every display, without the cursor (the original's auto capture draws none).
    let frames = capturer
        .capture_displays(&DisplayCaptureRequest::default(), cancel)
        .map_err(|_| ShotError::Capture)?;
    // 2. One picture of the virtual screen.
    let screen = join_frames(&frames).ok_or(ShotError::Capture)?;
    // 3. The region, when one is stored; the full screen otherwise.
    let (kind, image) = match region {
        Some(r) => (
            ShotKind::CustomRegion,
            crop_region(&screen, r).ok_or(ShotError::Capture)?,
        ),
        None => (ShotKind::Fullscreen, screen.image),
    };
    // A stop that arrived during the capture drops the picture.
    if cancel.is_cancelled() {
        return Err(ShotError::Cancelled);
    }
    Ok(Shot {
        kind,
        region,
        image,
        after_capture,
    })
}
