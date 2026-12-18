//! Zoom and pan of the editor canvas (S-ED-01): `screen = image * zoom + offset`, in logical pixels of the canvas.
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/viewport.ts`.

/// The smallest zoom.
pub const MIN_ZOOM: f64 = 0.05;
/// The largest zoom.
pub const MAX_ZOOM: f64 = 32.0;
/// Original: the zoom step of the wheel and the +/- keys.
pub const ZOOM_STEP: f64 = 1.1;

/// A width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// A point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
}

/// A rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

/// Zoom and the screen position of the image's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// Logical pixels per image pixel.
    pub zoom: f64,
    /// Screen x of the image's left edge.
    pub offset_x: f64,
    /// Screen y of the image's top edge.
    pub offset_y: f64,
}

/// Keeps a zoom inside the limits.
#[must_use]
pub const fn clamp_zoom(zoom: f64) -> f64 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Image coordinates under a screen point.
#[must_use]
pub fn screen_to_image(viewport: Viewport, point: Pt) -> Pt {
    Pt {
        x: (point.x - viewport.offset_x) / viewport.zoom,
        y: (point.y - viewport.offset_y) / viewport.zoom,
    }
}

/// Screen position of an image point.
#[must_use]
pub fn image_to_screen(viewport: Viewport, point: Pt) -> Pt {
    Pt {
        x: point.x.mul_add(viewport.zoom, viewport.offset_x),
        y: point.y.mul_add(viewport.zoom, viewport.offset_y),
    }
}

/// Centers an image of size `image` in a view of size `view` at `zoom`.
#[must_use]
pub fn centered(view: Size, image: Size, zoom: f64) -> Viewport {
    Viewport {
        zoom,
        offset_x: image.width.mul_add(-zoom, view.width) / 2.0,
        offset_y: image.height.mul_add(-zoom, view.height) / 2.0,
    }
}

/// The zoom at which one image pixel covers exactly one device pixel (`1 / pixel_ratio`), so a 150% display never blurs a capture.
#[must_use]
pub fn native_zoom(pixel_ratio: f64) -> f64 {
    1.0 / pixel_ratio.max(0.1)
}

/// Whether the picture is drawn smoothed: below 2 device pixels per picture pixel it is, from there on pixels stay square so
/// pixel art and text edges stay crisp (`$TS editor-canvas.tsx`: `imageSmoothingEnabled = zoom * dpr < 2`).
#[must_use]
pub fn is_smoothed(zoom: f64, pixel_ratio: f64) -> bool {
    zoom * pixel_ratio < 2.0
}

/// "Zoom to fit": the whole image visible with a margin, never beyond 100% unless `allow_enlarge`.
#[must_use]
pub fn fit_viewport(view: Size, image: Size, margin: f64, allow_enlarge: bool, pixel_ratio: f64) -> Viewport {
    // Nothing to fit yet (no image or no view): 100% at the origin
    if image.width <= 0.0 || image.height <= 0.0 || view.width <= 0.0 || view.height <= 0.0 {
        return Viewport {
            zoom: native_zoom(pixel_ratio),
            offset_x: 0.0,
            offset_y: 0.0,
        };
    }
    let available_w = margin.mul_add(-2.0, view.width).max(1.0);
    let available_h = margin.mul_add(-2.0, view.height).max(1.0);
    let fit = (available_w / image.width).min(available_h / image.height);
    // Small pictures stay at 1:1 device pixels
    let zoom = if allow_enlarge {
        fit
    } else {
        fit.min(native_zoom(pixel_ratio))
    };
    centered(view, image, clamp_zoom(zoom))
}

/// 100%: one image pixel per device pixel, centered.
#[must_use]
pub fn actual_size(view: Size, image: Size, pixel_ratio: f64) -> Viewport {
    centered(view, image, native_zoom(pixel_ratio))
}

/// Zooms by `factor` keeping the image point under `anchor` where it is.
#[must_use]
pub fn zoom_at(viewport: Viewport, anchor: Pt, factor: f64) -> Viewport {
    let zoom = clamp_zoom(viewport.zoom * factor);
    // The anchor's image point stays under the anchor
    let under = screen_to_image(viewport, anchor);
    Viewport {
        zoom,
        offset_x: under.x.mul_add(-zoom, anchor.x),
        offset_y: under.y.mul_add(-zoom, anchor.y),
    }
}

/// Mouse wheel: one step per notch; Ctrl+wheel (pinch) uses the finer smooth factor.
#[must_use]
pub fn wheel_factor(delta_y: f64, pinch: bool) -> f64 {
    // Pinch gestures arrive as ctrl+wheel with small deltas: exponential smoothing
    if pinch {
        return (-delta_y * 0.01).exp();
    }
    // Scrolling up zooms in
    if delta_y < 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP }
}

/// Moves the view by `dx`, `dy`.
#[must_use]
pub fn pan_by(viewport: Viewport, dx: f64, dy: f64) -> Viewport {
    Viewport {
        offset_x: viewport.offset_x + dx,
        offset_y: viewport.offset_y + dy,
        ..viewport
    }
}

/// Keeps part of the image in view: at least `keep` pixels (or all of it when smaller) stay visible on each axis.
#[must_use]
pub fn clamp_pan(viewport: Viewport, view: Size, image: Size, keep: f64) -> Viewport {
    // One axis: the offset range that leaves `visible` pixels of the picture inside the view
    let clamp_axis = |offset: f64, extent: f64, view_extent: f64| {
        let visible = keep.min(extent);
        offset.max(visible - extent).min(view_extent - visible)
    };
    Viewport {
        offset_x: clamp_axis(viewport.offset_x, image.width * viewport.zoom, view.width),
        offset_y: clamp_axis(viewport.offset_y, image.height * viewport.zoom, view.height),
        ..viewport
    }
}

/// The zoom shown in the status bar, e.g. `150%`; the display scale is part of it.
#[must_use]
pub fn zoom_percent_text(zoom: f64, pixel_ratio: f64) -> String {
    format!("{}%", (zoom * pixel_ratio * 100.0).round())
}

/// The image rectangle visible in the view, clipped to the image: the region worth repainting.
#[must_use]
pub fn visible_image_rect(viewport: Viewport, view: Size, image: Size) -> Rect {
    // Both corners of the view in image coordinates, clipped to the image
    let top_left = screen_to_image(viewport, Pt { x: 0.0, y: 0.0 });
    let bottom_right = screen_to_image(
        viewport,
        Pt {
            x: view.width,
            y: view.height,
        },
    );
    let x = top_left.x.floor().max(0.0);
    let y = top_left.y.floor().max(0.0);
    Rect {
        x,
        y,
        width: (image.width.min(bottom_right.x.ceil()) - x).max(0.0),
        height: (image.height.min(bottom_right.y.ceil()) - y).max(0.0),
    }
}
