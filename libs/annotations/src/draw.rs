//! Draws a list of annotations over a base picture.
//!
//! Original: the `EditorView` layers: picture, shared spotlight overlay, annotation layer sorted by `ZIndex`; effect annotations
//! sample the picture without annotations. Ported from: `$TS .../editor/render/draw.ts`. An annotation whose numbers make the
//! raster refuse it (NaN, infinite, absurd sizes) is skipped instead of failing the render, so a capture is never lost to one
//! bad annotation; only an engine failure is an error.

use sx_raster::{Image, ImageFilter, Paint, RasterError, RgbaImage, Sampling, Surface};

use crate::colors::parse_annotation_color;
use crate::context::{Fingerprint, RenderContext, rect};
use crate::effects::{draw_effect_annotation, draw_spotlights};
use crate::pixels::{crop_rect, to_u32};
use crate::region::{
    PaintExtent, PixelRect, annotation_content_extent, annotation_paint_extent, extent_touches, pixel_rect_of,
};
use crate::shapes::{
    draw_arrow, draw_ellipse, draw_freehand, draw_line, draw_picture, draw_rectangle, draw_smart_eraser,
};
use crate::text::{draw_number_annotation, draw_speech_balloon, draw_text_annotation};
use crate::types::{Annotation, Kind};

/// The picture rectangle being rendered; `partial` is false for the whole picture (export), true for a region (live editing).
#[derive(Debug, Clone, Copy)]
struct Frame {
    rect: PixelRect,
    partial: bool,
}

/// Turns a refused annotation (bad numbers, empty sizes) into a skip; an engine failure stays an error.
fn tolerate(result: Result<(), RasterError>) -> Result<(), RasterError> {
    match result {
        Err(RasterError::Engine(message)) => Err(RasterError::Engine(message)),
        // The remaining errors all describe input the raster cannot draw
        Err(
            RasterError::NonFinite(_)
            | RasterError::InvalidArgument(_)
            | RasterError::ZeroSize { .. }
            | RasterError::TooLarge { .. }
            | RasterError::BadBuffer { .. },
        )
        | Ok(()) => Ok(()),
    }
}

/// Draws one annotation onto the surface (no shadow). Spotlights, crop and cut-out are not part of the annotation layer.
fn draw_one(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    source: &RgbaImage,
    a: &Annotation,
) -> Result<(), RasterError> {
    // One renderer per type
    match &a.kind {
        Kind::Rectangle { .. } => draw_rectangle(surface, a),
        Kind::Ellipse { .. } => draw_ellipse(surface, a),
        Kind::Line { .. } => draw_line(surface, a),
        Kind::Arrow { .. } => draw_arrow(surface, a),
        Kind::Freehand { .. } => draw_freehand(surface, a),
        Kind::Image { .. } | Kind::Cursor { .. } | Kind::Emoji { .. } => draw_picture(surface, a),
        Kind::SmartEraser { .. } => draw_smart_eraser(surface, a),
        Kind::Text { .. } => draw_text_annotation(context, surface, a),
        Kind::Number { .. } => draw_number_annotation(context, surface, a),
        Kind::SpeechBalloon { .. } => draw_speech_balloon(context, surface, a),
        Kind::Blur(_) | Kind::Pixelate(_) | Kind::Highlight(_) | Kind::Magnify(_) => {
            draw_effect_annotation(context, surface, source, a)
        }
        // Spotlights are one shared overlay; crop and cut-out are interaction overlays that never reach the output
        Kind::Spotlight { .. } | Kind::Crop {} | Kind::CutOut { .. } => Ok(()),
    }
}

/// The part of the picture a shadow layer must hold: the whole extent of the annotation, cut to the picture like the original's
/// picture-sized layer. A path that crosses the edge of its surface rasterizes differently from one that fits, so the layer must
/// hold all of the annotation (not just the region being rendered); it need not be larger.
fn shadow_layer_rect(context: &RenderContext<'_>, a: &Annotation, source: &RgbaImage) -> Option<PixelRect> {
    // Only boxes can be narrowed; anything else keeps the picture-sized layer
    match annotation_content_extent(a, context.text) {
        PaintExtent::Box(b) => pixel_rect_of(&b, source.width(), source.height()),
        PaintExtent::All | PaintExtent::None => Some(PixelRect {
            x: 0,
            y: 0,
            width: i64::from(source.width()),
            height: i64::from(source.height()),
        }),
    }
}

/// Original: the `DropShadowEffect` of an annotation visual: the content with a blurred, offset, tinted copy behind it.
fn draw_with_shadow(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    source: &RgbaImage,
    a: &Annotation,
) -> Result<(), RasterError> {
    // No shadow: draw directly
    if !a.shadow_enabled {
        return draw_one(context, surface, source, a);
    }
    // Nothing of it on the picture: draw without the shadow
    let Some(layer_rect) = shadow_layer_rect(context, a, source) else {
        return draw_one(context, surface, source, a);
    };
    let mut layer = Surface::new(to_u32(layer_rect.width)?, to_u32(layer_rect.height)?)?;
    // The layer holds picture pixels layer_rect.x.. at its origin
    layer.translate(-(layer_rect.x as f64), -(layer_rect.y as f64))?;
    draw_one(context, &mut layer, source, a)?;
    let color = parse_annotation_color(&a.shadow_color);
    let sigma = a.shadow_blur_radius.max(0.0) / 2.0;
    let mut shadow_color = color;
    // The opacity scales the colour's own alpha
    shadow_color.a = (f64::from(color.a) * a.shadow_opacity.clamp(0.0, 1.0)).round() as u8;
    let paint = Paint {
        image_filter: ImageFilter::drop_shadow(
            a.shadow_offset_x,
            a.shadow_offset_y,
            sigma,
            sigma,
            shadow_color,
        ),
        ..Paint::default()
    };
    surface.draw_image(
        &layer.snapshot(),
        layer_rect.x as f64,
        layer_rect.y as f64,
        Some(&paint),
    )
}

/// Draws an annotation that crosses the border of a region on a layer holding all of it, then copies the layer in. Drawn
/// straight onto the region surface, rotated shapes, curves and arrow heads cut by its edge come out different from the full
/// render; an image copy is exact.
fn draw_on_own_layer(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    source: &RgbaImage,
    a: &Annotation,
    layer_rect: PixelRect,
    frame: PixelRect,
) -> Result<(), RasterError> {
    let mut layer = Surface::new(to_u32(layer_rect.width)?, to_u32(layer_rect.height)?)?;
    layer.translate(-(layer_rect.x as f64), -(layer_rect.y as f64))?;
    draw_one(context, &mut layer, source, a)?;
    // Only the part of the layer inside the frame is copied out (a long stroke's layer can be far larger than the frame)
    let left = layer_rect.x.max(frame.x);
    let top = layer_rect.y.max(frame.y);
    let right = (layer_rect.x + layer_rect.width).min(frame.x + frame.width);
    let bottom = (layer_rect.y + layer_rect.height).min(frame.y + frame.height);
    // The annotation's box misses the frame: nothing to copy
    if right <= left || bottom <= top {
        return Ok(());
    }
    // The snapshot keeps the layer's premultiplied pixels, so copying a part of it at whole pixels is exact (a read-back and
    // upload would round the translucent edge pixels)
    surface.draw_image_rect(
        &layer.snapshot(),
        rect(
            (left - layer_rect.x) as f64,
            (top - layer_rect.y) as f64,
            (right - left) as f64,
            (bottom - top) as f64,
        ),
        rect(
            left as f64,
            top as f64,
            (right - left) as f64,
            (bottom - top) as f64,
        ),
        Sampling::Nearest,
        None,
    )
}

/// Draws one annotation of a render of `frame` (the whole picture for an export). Every annotation with a box is drawn on a
/// layer of its whole extent and the part inside the frame is composited, in the full render too: drawing the same pixels two
/// ways (straight onto the surface, or through a layer) rounds translucent edge pixels differently, which would break the
/// exactness of region renders.
fn draw_annotation(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    source: &RgbaImage,
    a: &Annotation,
    frame: PixelRect,
) -> Result<(), RasterError> {
    // Shadowed annotations already draw on a layer of their whole extent
    if a.shadow_enabled {
        return draw_with_shadow(context, surface, source, a);
    }
    // Whole-picture or off-picture ones have no box to use and draw directly
    match annotation_content_extent(a, context.text) {
        PaintExtent::Box(b) => match pixel_rect_of(&b, source.width(), source.height()) {
            Some(layer_rect) => draw_on_own_layer(context, surface, source, a, layer_rect, frame),
            None => draw_one(context, surface, source, a),
        },
        PaintExtent::All | PaintExtent::None => draw_one(context, surface, source, a),
    }
}

/// The uploaded base picture: the cached one when a cache is given.
fn picture_image(context: &RenderContext<'_>, base: &RgbaImage) -> Result<std::rc::Rc<Image>, RasterError> {
    // Without a cache every render uploads
    let Some(cache) = context.cache else {
        return Ok(std::rc::Rc::new(Image::from_rgba(base)?));
    };
    let print = Fingerprint::of(base);
    // Same picture as the last render: the cached upload
    if let Some(hit) = cache.state.try_borrow().ok().and_then(|state| {
        state
            .picture
            .as_ref()
            .filter(|(known, _)| *known == print)
            .map(|(_, image)| std::rc::Rc::clone(image))
    }) {
        // Cache hit
        return Ok(hit);
    }
    let image = std::rc::Rc::new(Image::from_rgba(base)?);
    // Remember it for the next region
    if let Ok(mut state) = cache.state.try_borrow_mut() {
        state.picture = Some((print, std::rc::Rc::clone(&image)));
    }
    Ok(image)
}

/// Draws the base, the spotlight overlay and the annotations of `frame` onto a frame-sized surface and reads it back.
fn render_frame(
    context: &RenderContext<'_>,
    base: &RgbaImage,
    annotations: &[Annotation],
    frame: Frame,
) -> Result<RgbaImage, RasterError> {
    let area = frame.rect;
    let mut surface = Surface::new(to_u32(area.width)?, to_u32(area.height)?)?;
    // A region without a cached upload only uploads its own part
    let cached = context.cache.is_some();
    // Everything below draws in picture coordinates; the surface shows the frame
    surface.translate(-(area.x as f64), -(area.y as f64))?;
    // 0. The picture
    match (
        frame.partial && !cached,
        crop_rect(base, area.x, area.y, area.width, area.height),
    ) {
        (true, Some(part)) => {
            surface.draw_image(&Image::from_rgba(&part)?, area.x as f64, area.y as f64, None)?
        }
        _ => surface.draw_image(picture_image(context, base)?.as_ref(), 0.0, 0.0, None)?,
    }
    // 1. One overlay for all spotlights, below the annotation layer
    let spotlights: Vec<&Annotation> = annotations
        .iter()
        .filter(|a| matches!(a.kind, Kind::Spotlight { .. }))
        .collect();
    tolerate(draw_spotlights(
        context,
        &mut surface,
        base,
        &spotlights,
        frame.partial.then_some(area),
    ))?;
    // 2. The rest in z-order (the sort is stable, so equal z-index keep the list order)
    let mut ordered: Vec<&Annotation> = annotations.iter().collect();
    ordered.sort_by_key(|a| a.z_index);
    // Draw each annotation with its own shadow
    for a in ordered {
        // A region skips annotations that cannot paint into it (their effect bitmaps and shadow layers are the expensive part)
        if frame.partial && !extent_touches(&annotation_paint_extent(a, context.text), &area) {
            continue;
        }
        // Both the full render and a region draw through the same layers, so their pixels are identical
        tolerate(draw_annotation(context, &mut surface, base, a, area))?;
    }
    surface.read_rgba()
}

/// Renders `base` with the annotations on top. Order: the picture, the shared spotlight overlay, then the other annotations by
/// ascending z-index (equal z-index keep their list order).
pub fn render_annotations(
    context: &RenderContext<'_>,
    base: &RgbaImage,
    annotations: &[Annotation],
) -> Result<RgbaImage, RasterError> {
    let rect = PixelRect {
        x: 0,
        y: 0,
        width: i64::from(base.width()),
        height: i64::from(base.height()),
    };
    render_frame(context, base, annotations, Frame { rect, partial: false })
}

/// Renders only `region` of what [`render_annotations`] would produce (the same pixels there), as a region-sized picture. The
/// editor canvas uses it to repaint just the part a stroke or drag changed. `None` when the region misses the picture.
pub fn render_annotations_region(
    context: &RenderContext<'_>,
    base: &RgbaImage,
    annotations: &[Annotation],
    region: PixelRect,
) -> Result<Option<RgbaImage>, RasterError> {
    let bounds = crate::types::Bounds {
        left: region.x as f64,
        top: region.y as f64,
        right: (region.x + region.width) as f64,
        bottom: (region.y + region.height) as f64,
    };
    // Nothing of the region lies on the picture
    let Some(clipped) = pixel_rect_of(&bounds, base.width(), base.height()) else {
        return Ok(None);
    };
    // The whole picture: the exact full render
    if clipped.width == i64::from(base.width()) && clipped.height == i64::from(base.height()) {
        return render_annotations(context, base, annotations).map(Some);
    }
    render_frame(
        context,
        base,
        annotations,
        Frame {
            rect: clipped,
            partial: true,
        },
    )
    .map(Some)
}
