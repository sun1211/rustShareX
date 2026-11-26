//! Effect annotations: blur, pixelate, highlight, magnify and the shared spotlight overlay.
//!
//! Original: `BaseEffectAnnotation` and its visuals, `SpotlightOverlayControl`. Ported from: `$TS .../editor/render/effects.ts`.
//! An effect annotation owns a bitmap the size of its bounds, computed from the picture without annotations and stretched
//! into the bounds when drawn. Every pixel of a blur reads only its 3-sigma neighbourhood, which the padding of the blurred
//! crop holds (real pixels inside the picture, clamped beyond), so a blur cut from a bigger area is the same as the blur of the
//! part alone.

use std::rc::Rc;

use sx_color::Rgba;
use sx_raster::{
    BlendMode, Image, ImageFilter, Paint, Path, RasterError, RgbaImage, Sampling, Shader, Surface, TileMode,
};

use crate::behavior::get_bounds;
use crate::colors::parse_annotation_color;
use crate::context::{CachedBitmap, Fingerprint, RenderCache, RenderContext, rect, with_rotation};
use crate::geometry::{bounds_height, bounds_mid_x, bounds_mid_y, bounds_width};
use crate::paints::fill_paint;
use crate::pixels::{crop_rect, to_u32, transparent};
use crate::region::PixelRect;
use crate::types::{Annotation, Kind};

/// How many whole-picture results a cache keeps; few amounts are ever live at once.
const MAX_WHOLE_RESULTS: usize = 4;

/// A rectangle by its edges, in integer picture pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IRect {
    left: i64,
    top: i64,
    right: i64,
    bottom: i64,
}

impl IRect {
    /// Width (0 for an inverted rectangle).
    fn width(&self) -> i64 {
        (self.right - self.left).max(0)
    }

    /// Height (0 for an inverted rectangle).
    fn height(&self) -> i64 {
        (self.bottom - self.top).max(0)
    }

    /// The part inside `other`.
    fn intersect(&self, other: &IRect) -> IRect {
        IRect {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    /// The rectangle moved out by `by` on every side.
    fn grow(&self, by: i64) -> IRect {
        IRect {
            left: self.left - by,
            top: self.top - by,
            right: self.right + by,
            bottom: self.bottom + by,
        }
    }
}

/// The whole picture as a rectangle.
fn picture_rect(picture: &RgbaImage) -> IRect {
    IRect {
        left: 0,
        top: 0,
        right: i64::from(picture.width()),
        bottom: i64::from(picture.height()),
    }
}

/// A new surface and its content after `draw`.
fn render_to(
    width: u32,
    height: u32,
    draw: impl FnOnce(&mut Surface) -> Result<(), RasterError>,
) -> Result<RgbaImage, RasterError> {
    let mut surface = Surface::new(width, height)?;
    draw(&mut surface)?;
    surface.read_rgba()
}

/// Whole-picture result `key` of `source`: from the cache when it is there, else made (and cached).
fn whole_result(
    cache: Option<&RenderCache>,
    source: &RgbaImage,
    key: String,
    make: impl FnOnce() -> Result<RgbaImage, RasterError>,
) -> Result<Rc<RgbaImage>, RasterError> {
    // Without a cache every call computes
    let Some(cache) = cache else {
        return make().map(Rc::new);
    };
    let print = Fingerprint::of(source);
    // Same picture and key: the cached result
    if let Some(hit) = cache.state.try_borrow().ok().and_then(|state| {
        state
            .whole
            .iter()
            .find(|(p, k, _)| *p == print && *k == key)
            .map(|(_, _, hit)| Rc::clone(hit))
    }) {
        // Cache hit
        return Ok(hit);
    }
    let made = Rc::new(make()?);
    // Remember it; a full cache is emptied first to bound memory
    if let Ok(mut state) = cache.state.try_borrow_mut() {
        if state.whole.len() >= MAX_WHOLE_RESULTS {
            state.whole.clear();
        }
        state.whole.push((print, key, Rc::clone(&made)));
    }
    Ok(made)
}

/// The blur of `source` inside `wanted` (inside the picture): the crop with a 3-sigma padding of real pixels, clamped beyond the
/// picture, blurred with transparent edges, cut back to `wanted`.
fn blur_area(source: &RgbaImage, sigma: f64, wanted: IRect) -> Result<RgbaImage, RasterError> {
    let (width, height) = (to_u32(wanted.width())?, to_u32(wanted.height())?);
    let area = crop_rect(source, wanted.left, wanted.top, wanted.width(), wanted.height())
        .ok_or(RasterError::InvalidArgument("blur area outside the picture"))?;
    // No blur: a copy
    if sigma <= 0.0 || !sigma.is_finite() {
        return Ok(area);
    }
    let padding = (sigma * 3.0).ceil() as i64;
    let padded = wanted.grow(padding);
    // The part of the padded area that really exists
    let actual = padded.intersect(&picture_rect(source));
    let crop = crop_rect(source, actual.left, actual.top, actual.width(), actual.height())
        .ok_or(RasterError::InvalidArgument("blur crop outside the picture"))?;
    let (full_w, full_h) = (to_u32(padded.width())?, to_u32(padded.height())?);
    let (offset_x, offset_y) = (
        (actual.left - padded.left) as f64,
        (actual.top - padded.top) as f64,
    );
    // 1. Extend: the crop as a clamped shader fills the whole padded canvas
    let extended = render_to(full_w, full_h, |s| {
        let image = Image::from_rgba(&crop)?;
        let shader = Shader::image(&image, TileMode::Clamp, Sampling::Nearest)?;
        let paint = Paint {
            shader: Some(shader),
            ..Paint::default()
        };
        s.save();
        let result = s.translate(offset_x, offset_y).and_then(|()| {
            s.draw_rect(
                rect(-offset_x, -offset_y, f64::from(full_w), f64::from(full_h)),
                &paint,
            )
        });
        s.restore();
        result
    })?;
    // 2. Blur the extension (transparent beyond the canvas, like the original's decal mode)
    let blurred = render_to(full_w, full_h, |s| {
        let paint = Paint {
            image_filter: Some(ImageFilter::blur(sigma, sigma, TileMode::Decal)?),
            ..Paint::default()
        };
        s.draw_image(&Image::from_rgba(&extended)?, 0.0, 0.0, Some(&paint))
    })?;
    // 3. Keep the middle
    crop_rect(&blurred, padding, padding, i64::from(width), i64::from(height))
        .ok_or(RasterError::InvalidArgument("blur result outside the canvas"))
}

/// Original: `CreateBlurredSourceCache`: the whole picture blurred with its edges extended by clamping.
pub fn blur_whole_picture(source: &RgbaImage, amount: f64) -> Result<RgbaImage, RasterError> {
    blur_area(source, amount.max(0.0), picture_rect(source))
}

/// Original: `CreatePixelatedSourceCache`: down with linear sampling, up with nearest.
pub fn pixelate_whole_picture(source: &RgbaImage, amount: f64) -> Result<RgbaImage, RasterError> {
    // 1. Pixel size at least 1; the small picture keeps at least one pixel
    let size = amount.max(1.0).trunc();
    let w = ((f64::from(source.width()) / size).trunc() as u32).max(1);
    let h = ((f64::from(source.height()) / size).trunc() as u32).max(1);
    let (sw, sh) = (f64::from(source.width()), f64::from(source.height()));
    let image = Image::from_rgba(source)?;
    let small = render_to(w, h, |s| {
        s.draw_image_rect(
            &image,
            rect(0.0, 0.0, sw, sh),
            rect(0.0, 0.0, f64::from(w), f64::from(h)),
            Sampling::Linear,
            None,
        )
    })?;
    // 2. Up again with nearest sampling
    let small_image = Image::from_rgba(&small)?;
    render_to(source.width(), source.height(), |s| {
        s.draw_image_rect(
            &small_image,
            rect(0.0, 0.0, f64::from(w), f64::from(h)),
            rect(0.0, 0.0, sw, sh),
            Sampling::Nearest,
            None,
        )
    })
}

/// Original: `ApplyHighlightToBitmap`: every colour channel is capped at the highlight colour (a multiply-like darken).
pub fn highlight_pixels(picture: &RgbaImage, fill_color: &str) -> Result<RgbaImage, RasterError> {
    // An empty colour means the default yellow
    let color = parse_annotation_color(if fill_color.is_empty() {
        "#FFFF00"
    } else {
        fill_color
    });
    let mut data = picture.data().to_vec();
    // Cap R, G and B; alpha stays
    for pixel in data.as_chunks_mut::<4>().0 {
        for (channel, cap) in pixel.iter_mut().zip([color.r, color.g, color.b]) {
            *channel = (*channel).min(cap);
        }
    }
    RgbaImage::new(picture.width(), picture.height(), data)
}

/// Original: `UpdateEffectFromProcessedSource`: the processed picture placed in annotation space, counter-rotated.
fn from_processed_source(
    processed: &RgbaImage,
    left: f64,
    top: f64,
    full_w: u32,
    full_h: u32,
    angle: f64,
) -> Result<RgbaImage, RasterError> {
    let image = Image::from_rgba(processed)?;
    render_to(full_w, full_h, |s| {
        let (cx, cy) = (f64::from(full_w) / 2.0, f64::from(full_h) / 2.0);
        // Rotation around the local centre so the control's own rotation brings it back in line
        if angle != 0.0 {
            s.translate(cx, cy)?;
            s.rotate(-angle)?;
            s.translate(-cx, -cy)?;
        }
        s.draw_image(&image, -left, -top, None)
    })
}

/// Original: the unrotated path: the region of a processed picture that overlaps the source, placed at its offset inside the
/// annotation (a 1:1 copy of rows into a transparent bitmap).
fn from_aligned_region(
    region: &RgbaImage,
    offset_x: i64,
    offset_y: i64,
    full_w: u32,
    full_h: u32,
) -> Result<RgbaImage, RasterError> {
    // Already the whole annotation: nothing to place
    if offset_x == 0 && offset_y == 0 && region.width() == full_w && region.height() == full_h {
        return Ok(region.clone());
    }
    let mut out = vec![0u8; full_w as usize * full_h as usize * 4];
    let left = offset_x.max(0);
    let right = (i64::from(full_w)).min(offset_x + i64::from(region.width()));
    // Row by row where the region and the bitmap overlap
    for y in offset_y.max(0)..(i64::from(full_h)).min(offset_y + i64::from(region.height())) {
        // No columns overlap
        if left >= right {
            break;
        }
        let from = ((y - offset_y) as usize * region.width() as usize + (left - offset_x) as usize) * 4;
        let to = (y as usize * full_w as usize + left as usize) * 4;
        let len = (right - left) as usize * 4;
        // Both slices exist for in-range rows; a short buffer just leaves the row transparent
        if let (Some(src), Some(dst)) = (region.data().get(from..from + len), out.get_mut(to..to + len)) {
            dst.copy_from_slice(src);
        }
    }
    RgbaImage::new(full_w, full_h, out)
}

/// The magnified bitmap of a rotated annotation: the source scaled about the centre in the annotation's rotated frame.
fn magnify_rotated(
    source: &RgbaImage,
    a: &Annotation,
    zoom: f64,
    full_w: u32,
    full_h: u32,
) -> Result<RgbaImage, RasterError> {
    // The picture is uploaded once, then drawn zoomed and counter-rotated around the annotation's centre
    let bounds = get_bounds(a, None);
    let image = Image::from_rgba(source)?;
    render_to(full_w, full_h, |s| {
        s.translate(f64::from(full_w) / 2.0, f64::from(full_h) / 2.0)?;
        s.scale(zoom, zoom)?;
        s.rotate(-a.rotation_angle)?;
        s.translate(-bounds_mid_x(&bounds), -bounds_mid_y(&bounds))?;
        s.draw_image_rect(
            &image,
            rect(0.0, 0.0, f64::from(source.width()), f64::from(source.height())),
            rect(0.0, 0.0, f64::from(source.width()), f64::from(source.height())),
            Sampling::Mitchell,
            None,
        )
    })
}

/// The magnified bitmap of an unrotated annotation: a smaller area around the centre of the visible part, scaled up to fill it.
fn magnify_aligned(
    source: &RgbaImage,
    zoom: f64,
    valid: IRect,
    annotation_rect: IRect,
    full_w: u32,
    full_h: u32,
) -> Result<RgbaImage, RasterError> {
    let picture = picture_rect(source);
    let capture_w = valid.width() as f64 / zoom;
    let capture_h = valid.height() as f64 / zoom;
    let capture_x = valid.left as f64 + valid.width() as f64 / 2.0 - capture_w / 2.0;
    let capture_y = valid.top as f64 + valid.height() as f64 / 2.0 - capture_h / 2.0;
    let capture = IRect {
        left: capture_x.trunc() as i64,
        top: capture_y.trunc() as i64,
        right: (capture_x + capture_w).trunc() as i64,
        bottom: (capture_y + capture_h).trunc() as i64,
    }
    .intersect(&picture);
    // The captured area is empty
    if capture.width() <= 0 || capture.height() <= 0 {
        return transparent(full_w, full_h);
    }
    // Only the captured area is uploaded, with a margin wider than the Mitchell filter reaches (2 source pixels), so the samples
    // are the same as from the whole picture; at the picture's edges the crop ends there too and clamps the same way
    let around = capture.grow(4).intersect(&picture);
    // The crop is empty only for a degenerate area: nothing to magnify
    let Some(crop) = crop_rect(source, around.left, around.top, around.width(), around.height()) else {
        // A transparent result leaves the picture unchanged
        return transparent(full_w, full_h);
    };
    let image = Image::from_rgba(&crop)?;
    render_to(full_w, full_h, |s| {
        s.draw_image_rect(
            &image,
            rect(
                (capture.left - around.left) as f64,
                (capture.top - around.top) as f64,
                capture.width() as f64,
                capture.height() as f64,
            ),
            rect(
                (valid.left - annotation_rect.left) as f64,
                (valid.top - annotation_rect.top) as f64,
                valid.width() as f64,
                valid.height() as f64,
            ),
            Sampling::Mitchell,
            None,
        )
    })
}

/// Computes the effect bitmap of a blur, pixelate, highlight or magnify annotation against `source` (the picture without
/// annotations): annotation-sized, transparent where the annotation lies outside the picture. `None` when the annotation has no
/// area or is not an effect.
pub fn effect_bitmap(
    cache: Option<&RenderCache>,
    source: &RgbaImage,
    a: &Annotation,
) -> Result<Option<RgbaImage>, RasterError> {
    // Only the four effect kinds have a bitmap
    let Some(params) = a.effect() else {
        return Ok(None);
    };
    let bounds = get_bounds(a, None);
    let (full_w, full_h) = (bounds_width(&bounds).trunc(), bounds_height(&bounds).trunc());
    // An annotation without area has no effect (NaN fails both comparisons and is refused too)
    if full_w.is_nan() || full_h.is_nan() || full_w <= 0.0 || full_h <= 0.0 {
        return Ok(None);
    }
    // Absurd sizes cannot become a bitmap
    if full_w > f64::from(u16::MAX) || full_h > f64::from(u16::MAX) {
        return Err(RasterError::InvalidArgument("effect area too large"));
    }
    let (full_w, full_h) = (full_w as u32, full_h as u32);
    let angle = a.rotation_angle;
    let annotation_rect = IRect {
        left: bounds.left.trunc() as i64,
        top: bounds.top.trunc() as i64,
        right: bounds.right.trunc() as i64,
        bottom: bounds.bottom.trunc() as i64,
    };
    let valid = annotation_rect.intersect(&picture_rect(source));
    let has_overlap = valid.width() > 0 && valid.height() > 0;
    let (offset_x, offset_y) = (valid.left - annotation_rect.left, valid.top - annotation_rect.top);
    // Per type: rotated annotations process the whole picture, unrotated ones only their region
    let bitmap = match &a.kind {
        Kind::Blur(_) => {
            // Rotated: blur everything, then place it counter-rotated
            if angle != 0.0 {
                let amount = params.amount;
                let whole = whole_result(cache, source, format!("blur:{amount}"), || {
                    blur_whole_picture(source, amount)
                })?;
                from_processed_source(&whole, bounds.left, bounds.top, full_w, full_h, angle)?
            } else if !has_overlap {
                // No overlap with the picture: fully transparent
                transparent(full_w, full_h)?
            } else {
                let region = blur_area(source, params.amount.max(0.0), valid)?;
                from_aligned_region(&region, offset_x, offset_y, full_w, full_h)?
            }
        }
        Kind::Pixelate(_) => {
            // Rotated: pixelate everything, then place it counter-rotated
            if angle != 0.0 {
                let amount = params.amount;
                let whole = whole_result(cache, source, format!("pixelate:{amount}"), || {
                    pixelate_whole_picture(source, amount)
                })?;
                from_processed_source(&whole, bounds.left, bounds.top, full_w, full_h, angle)?
            } else if let Some(crop) = has_overlap
                .then(|| crop_rect(source, valid.left, valid.top, valid.width(), valid.height()))
                .flatten()
            {
                let region = pixelate_whole_picture(&crop, params.amount)?;
                from_aligned_region(&region, offset_x, offset_y, full_w, full_h)?
            } else {
                // No overlap with the picture: fully transparent
                transparent(full_w, full_h)?
            }
        }
        Kind::Highlight(_) => {
            // Rotated: highlight everything, then place it counter-rotated
            if angle != 0.0 {
                let color = a.fill_color.clone();
                let whole = whole_result(cache, source, format!("highlight:{color}"), || {
                    highlight_pixels(source, &color)
                })?;
                from_processed_source(&whole, bounds.left, bounds.top, full_w, full_h, angle)?
            } else if let Some(crop) = has_overlap
                .then(|| crop_rect(source, valid.left, valid.top, valid.width(), valid.height()))
                .flatten()
            {
                let region = highlight_pixels(&crop, &a.fill_color)?;
                from_aligned_region(&region, offset_x, offset_y, full_w, full_h)?
            } else {
                // No overlap with the picture: fully transparent
                transparent(full_w, full_h)?
            }
        }
        Kind::Magnify(_) => {
            let zoom = params.amount.max(1.0);
            // Rotated: scale the source around the centre in the annotation's rotated frame
            if angle != 0.0 {
                magnify_rotated(source, a, zoom, full_w, full_h)?
            } else if !has_overlap {
                // No overlap with the picture: fully transparent
                transparent(full_w, full_h)?
            } else {
                magnify_aligned(source, zoom, valid, annotation_rect, full_w, full_h)?
            }
        }
        // Everything else has no effect bitmap (refused above already)
        Kind::Rectangle { .. }
        | Kind::Ellipse { .. }
        | Kind::Line { .. }
        | Kind::Arrow { .. }
        | Kind::Freehand { .. }
        | Kind::Crop {}
        | Kind::CutOut { .. }
        | Kind::Image { .. }
        | Kind::Cursor { .. }
        | Kind::Emoji { .. }
        | Kind::SmartEraser { .. }
        | Kind::Text { .. }
        | Kind::Number { .. }
        | Kind::SpeechBalloon { .. }
        // Nothing to draw for the remaining types
        | Kind::Spotlight { .. } => return Ok(None),
    };
    Ok(Some(bitmap))
}

/// The effect bitmap of `a` over `source`, computed once per annotation value and picture when a cache is given.
fn cached_effect_bitmap(
    cache: Option<&RenderCache>,
    source: &RgbaImage,
    a: &Annotation,
) -> Result<Option<Rc<RgbaImage>>, RasterError> {
    // Without a cache every draw computes
    let Some(cache) = cache else {
        return Ok(effect_bitmap(None, source, a)?.map(Rc::new));
    };
    let print = Fingerprint::of(source);
    // Same annotation over the same picture: the same bitmap
    if let Some(hit) = cache.state.try_borrow().ok().and_then(|state| {
        state
            .bitmaps
            .get(&a.id)
            .filter(|known| known.source == print && known.annotation == *a)
            .map(|known| known.bitmap.clone())
    }) {
        // Cache hit
        return Ok(hit);
    }
    let bitmap = effect_bitmap(Some(cache), source, a)?.map(Rc::new);
    // Remember it under the annotation id
    if let Ok(mut state) = cache.state.try_borrow_mut() {
        state.bitmaps.insert(
            a.id.clone(),
            CachedBitmap {
                source: print,
                annotation: a.clone(),
                bitmap: bitmap.clone(),
            },
        );
    }
    Ok(bitmap)
}

/// Draws an effect annotation: its bitmap stretched into the bounds, rotated, with a magnifier clipped to an ellipse when asked.
pub fn draw_effect_annotation(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    source: &RgbaImage,
    a: &Annotation,
) -> Result<(), RasterError> {
    // Nothing to draw without a bitmap
    let Some(bitmap) = cached_effect_bitmap(context.cache, source, a)? else {
        return Ok(());
    };
    let bounds = get_bounds(a, None);
    let (w, h) = (bounds_width(&bounds).max(1.0), bounds_height(&bounds).max(1.0));
    let image = Image::from_rgba(&bitmap)?;
    let clip_ellipse = matches!(&a.kind, Kind::Magnify(p) if p.is_ellipse);
    with_rotation(
        surface,
        a.rotation_angle,
        bounds.left + w / 2.0,
        bounds.top + h / 2.0,
        |s| {
            s.save();
            let result = (|| {
                // Only the magnifier clips to an ellipse
                if clip_ellipse {
                    let mut ellipse = Path::new();
                    ellipse.add_oval(rect(bounds.left, bounds.top, w, h));
                    s.clip_path(&ellipse, true)?;
                }
                s.draw_image_rect(
                    &image,
                    rect(0.0, 0.0, f64::from(bitmap.width()), f64::from(bitmap.height())),
                    rect(bounds.left, bounds.top, w, h),
                    Sampling::Linear,
                    None,
                )
            })();
            // The clip is released on every path
            s.restore();
            result
        },
    )
}

/// Original: `SpotlightOverlayControl.UpdateSpotlights`: one overlay for all spotlights: the (optionally blurred) picture under a
/// black layer of the strongest darkening, with every spotlight area cleared out. Drawn above the picture, below the annotations.
pub fn draw_spotlights(
    context: &RenderContext<'_>,
    surface: &mut Surface,
    source: &RgbaImage,
    spotlights: &[&Annotation],
    frame: Option<PixelRect>,
) -> Result<(), RasterError> {
    // No spotlight, no overlay
    if spotlights.is_empty() {
        return Ok(());
    }
    let (mut darken, mut blur) = (0.0f64, 0.0f64);
    // The strongest darkening and blur of all spotlights
    for a in spotlights {
        // Only spotlight members count
        if let Kind::Spotlight {
            darken_opacity,
            blur_amount,
            ..
        } = &a.kind
        {
            darken = darken.max(*darken_opacity);
            blur = blur.max(*blur_amount);
        }
    }
    // The overlay only needs the rendered part of the picture (all of it without a frame)
    let area = frame.unwrap_or(PixelRect {
        x: 0,
        y: 0,
        width: i64::from(source.width()),
        height: i64::from(source.height()),
    });
    let (width, height) = (to_u32(area.width)?, to_u32(area.height)?);
    // No blur amount means the sharp picture stays under the overlay
    let blurred = if blur > 0.0 {
        Some(whole_result(
            context.cache,
            source,
            format!("blur:{blur}"),
            || blur_whole_picture(source, blur),
        )?)
    } else {
        None
    };
    let overlay = render_to(width, height, |layer| {
        // The layer draws in picture coordinates
        layer.translate(-(area.x as f64), -(area.y as f64))?;
        // The blurred picture is the overlay's base when a blur is asked for
        if let Some(part) = blurred
            .as_ref()
            .and_then(|b| crop_rect(b, area.x, area.y, area.width, area.height))
        {
            layer.draw_image(&Image::from_rgba(&part)?, area.x as f64, area.y as f64, None)?;
        }
        let alpha = darken.round().clamp(0.0, 255.0) as u8;
        layer.draw_rect(
            rect(
                area.x as f64,
                area.y as f64,
                area.width as f64,
                area.height as f64,
            ),
            &fill_paint(Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: alpha,
            }),
        )?;
        let clear = Paint {
            blend_mode: BlendMode::Clear,
            anti_alias: true,
            ..Paint::default()
        };
        // Cut each spotlight area out of the dark layer
        for a in spotlights {
            let bounds = get_bounds(a, None);
            let hole = rect(
                bounds.left,
                bounds.top,
                bounds_width(&bounds),
                bounds_height(&bounds),
            );
            // Ellipse or rectangle
            if matches!(&a.kind, Kind::Spotlight { is_ellipse: true, .. }) {
                layer.draw_oval(hole, &clear)?;
            } else {
                layer.draw_rect(hole, &clear)?;
            }
        }
        Ok(())
    })?;
    surface.draw_image(&Image::from_rgba(&overlay)?, area.x as f64, area.y as f64, None)
}
