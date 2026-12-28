//! What the canvas shows: the picture with its annotations drawn in. After the first full render a stroke or drag re-renders
//! only the region that changed (a full 4K render is far too slow for every pointer move).
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/editor-canvas.tsx` (`renderPass`, `newComposite`, `putPixels`).

use sx_annotations::{
    Annotation, PixelRect, Region, RenderContext, pixel_rect_of, render_annotations,
    render_annotations_region,
};
use sx_editor_core::EditorCore;

/// What a sync did, so the host knows what to upload and repaint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncOutcome {
    /// No picture: nothing is shown.
    Cleared,
    /// The whole picture was rendered.
    Full,
    /// Only this part of the picture was rendered and patched in.
    Region(PixelRect),
    /// No annotation pixels changed (selection handles, crop overlay): only the screen is repainted.
    Repaint,
    /// A change that paints nothing, or a render that failed: what is shown stays.
    Kept,
}

/// The pixels on screen with what they were rendered from.
#[derive(Debug)]
struct Shown {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    /// The base picture the pixels were rendered over (address and size: the core keeps the picture until it loads another).
    base: (usize, u32, u32),
    list: Vec<Annotation>,
}

/// The composite of one editor.
#[derive(Debug, Default)]
pub struct Composite {
    shown: Option<Shown>,
}

impl Composite {
    /// Forgets what is shown: the next sync renders everything.
    pub fn reset(&mut self) {
        self.shown = None;
    }

    /// The RGBA pixels shown.
    #[must_use]
    pub fn pixels(&self) -> Option<&[u8]> {
        self.shown.as_ref().map(|s| s.pixels.as_slice())
    }

    /// Width and height of the shown picture.
    #[must_use]
    pub fn size(&self) -> Option<(u32, u32)> {
        self.shown.as_ref().map(|s| (s.width, s.height))
    }

    /// The shown picture (annotations drawn in) as an image, for export.
    #[must_use]
    pub fn image(&self) -> Option<sx_raster::RgbaImage> {
        let (width, height) = self.size()?;
        sx_raster::RgbaImage::new(width, height, self.pixels()?.to_vec()).ok()
    }

    /// The RGBA bytes of `rect` (row by row), for uploading a patch; `None` when the rect leaves the picture.
    #[must_use]
    pub fn region_rgba(&self, rect: PixelRect) -> Option<Vec<u8>> {
        let shown = self.shown.as_ref()?;
        let inside = rect.x >= 0
            && rect.y >= 0
            && rect.x + rect.width <= i64::from(shown.width)
            && rect.y + rect.height <= i64::from(shown.height);
        // A rect outside the picture has nothing to copy
        if !inside {
            return None;
        }
        let stride = shown.width as usize * 4;
        let row_bytes = rect.width as usize * 4;
        // Copy one row of the region at a time
        let mut bytes = Vec::with_capacity(row_bytes * rect.height as usize);
        // Copy one row of the region at a time
        for row in 0..rect.height as usize {
            let start = (rect.y as usize + row) * stride + rect.x as usize * 4;
            bytes.extend_from_slice(shown.pixels.get(start..start + row_bytes)?);
        }
        Some(bytes)
    }

    /// Brings the composite up to date with the core and says what changed.
    pub fn sync(&mut self, core: &EditorCore, context: &RenderContext<'_>) -> SyncOutcome {
        // No picture: nothing to draw
        let Some(base) = core.source_image() else {
            self.shown = None;
            return SyncOutcome::Cleared;
        };
        let list = core.render_list();
        let identity = (std::ptr::from_ref(base) as usize, base.width(), base.height());
        // A new picture: render everything once
        let Some(shown) = self.shown.as_mut().filter(|s| s.base == identity) else {
            return self.render_full(base, list, identity, context);
        };
        // The part of the picture the changed annotations cover (old and new places)
        let Some(changed) = core.changed_region(&shown.list, &list) else {
            return SyncOutcome::Repaint;
        };
        // A spotlight changes the whole picture; a box is cut to the picture
        let whole = PixelRect {
            x: 0,
            y: 0,
            width: i64::from(base.width()),
            height: i64::from(base.height()),
        };
        // A spotlight changes the whole picture; a box is cut to the picture
        let rect = match changed {
            Region::All => Some(whole),
            Region::Box(bounds) => pixel_rect_of(&bounds, base.width(), base.height()),
        };
        // A change off the picture shows nothing
        let Some(rect) = rect else {
            shown.list = list;
            return SyncOutcome::Kept;
        };
        // The whole picture is the exact full render
        if rect == whole {
            return self.render_full(base, list, identity, context);
        }
        // A failed or empty render keeps what is shown; the next change tries again from the same state
        let Ok(Some(patch)) = render_annotations_region(context, base, &list, rect) else {
            return SyncOutcome::Kept;
        };
        blit(shown, &patch, rect);
        shown.list = list;
        SyncOutcome::Region(rect)
    }

    /// Renders the whole picture.
    fn render_full(
        &mut self,
        base: &sx_raster::RgbaImage,
        list: Vec<Annotation>,
        identity: (usize, u32, u32),
        context: &RenderContext<'_>,
    ) -> SyncOutcome {
        // Out of memory or a render error: show the bare picture rather than nothing
        let rendered = render_annotations(context, base, &list).unwrap_or_else(|_| base.clone());
        let (width, height) = (rendered.width(), rendered.height());
        self.shown = Some(Shown {
            // The render owns its buffer, so it moves; only the bare picture after a failed render is copied, because the core
            // still holds it
            pixels: rendered.into_data(),
            width,
            height,
            base: identity,
            list,
        });
        SyncOutcome::Full
    }
}

/// Copies the region's rows into the composite at the region's place.
fn blit(shown: &mut Shown, patch: &sx_raster::RgbaImage, rect: PixelRect) {
    let row_bytes = patch.width() as usize * 4;
    let stride = shown.width as usize * 4;
    // One row at a time: the region is narrower than the picture
    for (row, source) in patch.data().chunks_exact(row_bytes).enumerate() {
        let start = (rect.y as usize + row) * stride + rect.x as usize * 4;
        // A row that does not fit the picture is skipped
        if let Some(target) = shown.pixels.get_mut(start..start + row_bytes) {
            target.copy_from_slice(source);
        }
    }
}
