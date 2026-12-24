//! Beautify an image: the editor's Background panel rendered to pixels.
//!
//! Original: `EditorView.axaml` `PreviewFrame` → `GetSnapshot`, with the sizes of `MainViewModel.CanvasState` /
//! `BackgroundState`. Ported from: `$TS packages/core/src/features/beautifier/beautify.ts`. Layers, outside in: the
//! background fill, the framed card (shadow, rounded corners, filled with the picture's top-left colour), the picture
//! inset by the frame padding.

use crate::options::{
    BackgroundType, BeautifyOptions, CANVAS_SHADOW_OFFSET_Y, Thickness, WallpaperLayout,
    calculate_output_padding, canvas_shadow_color, non_negative, parse_aspect_ratio, parse_background_color,
};
use crate::smart_padding::{Insets, detect_smart_padding_insets};
use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point, Rect};
use sx_raster::{
    Image, ImageFilter, Paint, Path, PathOp, RasterError, RgbaImage, Sampling, Shader, Surface, TileMode,
};

/// Pixels the host supplies for the Image and Wallpaper background types (reading files is the host's job).
#[derive(Debug, Clone, Default)]
pub struct BackgroundSources {
    /// The picture of `BackgroundImagePath` (drawn with the Fill layout).
    pub image: Option<RgbaImage>,
    /// The desktop wallpaper and the layout the operating system reports for it.
    pub wallpaper: Option<(RgbaImage, WallpaperLayout)>,
}

/// Sizes of one beautified output; separate from drawing so the maths is testable without a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct BeautifyLayout {
    /// Output width in pixels (at least 1).
    pub width: u32,
    /// Output height in pixels (at least 1).
    pub height: u32,
    /// Space around the framed card (margin plus any ratio padding).
    pub canvas_padding: Thickness,
    /// The cropped part of the picture shown inside the frame: `(x, y, width, height)`.
    pub viewport: (u32, u32, u32, u32),
    /// Card width (viewport plus frame padding on both sides).
    pub card_width: f64,
    /// Card height.
    pub card_height: f64,
    /// Requested corner radius (not yet clamped to the card).
    pub corner_radius: f64,
}

/// An output size from a float: C# `Math.Round(x, AwayFromZero)`, at least 1, saturating instead of wrapping.
fn output_size(value: f64) -> u32 {
    // f64::round is away from zero; the cast saturates (NaN → 0), then the 1 px minimum applies
    (value.round() as u32).max(1)
}

/// Works out every size of the output for `image` and the options.
pub fn plan_beautify(image: &RgbaImage, options: &BeautifyOptions) -> BeautifyLayout {
    // 1. Smart padding crops the uniform border first
    let insets = if options.smart_padding {
        detect_smart_padding_insets(image)
    } else {
        Insets::default()
    };
    let view_width = image.width().saturating_sub(insets.left + insets.right);
    let view_height = image.height().saturating_sub(insets.top + insets.bottom);
    let margin = non_negative(options.margin);
    let padding = options.frame_padding();
    // 2. The margin grows on two sides when an output ratio is chosen
    let canvas_padding = calculate_output_padding(
        margin,
        f64::from(view_width),
        f64::from(view_height),
        parse_aspect_ratio(&options.output_ratio),
    );
    // 3. The framed card is the picture plus the frame padding; the output adds the canvas padding
    let card_width = f64::from(view_width) + (padding.left + padding.right);
    let card_height = f64::from(view_height) + (padding.top + padding.bottom);
    BeautifyLayout {
        width: output_size(card_width + canvas_padding.left + canvas_padding.right),
        height: output_size(card_height + canvas_padding.top + canvas_padding.bottom),
        canvas_padding,
        viewport: (insets.left, insets.top, view_width, view_height),
        card_width,
        card_height,
        corner_radius: non_negative(options.rounded_corner).min(f64::from(u32::MAX)),
    }
}

/// A solid fill paint.
fn fill(color: Rgba) -> Paint {
    Paint {
        color,
        ..Paint::default()
    }
}

/// Fills the whole canvas with a background picture the way the WPF-style image-brush layouts do.
fn draw_background_picture(
    surface: &mut Surface,
    picture: &RgbaImage,
    layout: WallpaperLayout,
    width: f64,
    height: f64,
) -> Result<(), RasterError> {
    let raw = Image::from_rgba(picture)?;
    let canvas = Rect::<ImageSpace>::new(0.0, 0.0, width, height);
    // Tile repeats the picture at its own size from the top-left corner
    if layout == WallpaperLayout::Tile {
        let shader = Shader::image(&raw, TileMode::Repeat, Sampling::Nearest)?;
        return surface.draw_rect(
            canvas,
            &Paint {
                shader: Some(shader),
                ..Paint::default()
            },
        );
    }
    let (pw, ph) = (f64::from(picture.width()), f64::from(picture.height()));
    // Stretch and Span fill the canvas exactly; the other layouts are scaled and centred
    let target = match layout {
        WallpaperLayout::Fill | WallpaperLayout::Fit | WallpaperLayout::Center => {
            // Center keeps the size, Fill covers the canvas, Fit shows everything
            let scale = match layout {
                WallpaperLayout::Center => 1.0,
                WallpaperLayout::Fill => (width / pw).max(height / ph),
                WallpaperLayout::Fit
                | WallpaperLayout::Stretch
                | WallpaperLayout::Tile
                | WallpaperLayout::Span => (width / pw).min(height / ph),
            };
            let (w, h) = (pw * scale, ph * scale);
            Rect::new((width - w) / 2.0, (height - h) / 2.0, w, h)
        }
        WallpaperLayout::Stretch | WallpaperLayout::Span | WallpaperLayout::Tile => canvas,
    };
    surface.draw_image_rect(&raw, Rect::new(0.0, 0.0, pw, ph), target, Sampling::Linear, None)
}

/// Original: the `PreviewFrame` background — a diagonal two-colour gradient, a flat colour, nothing, a picture or the wallpaper.
fn fill_background(
    surface: &mut Surface,
    options: &BeautifyOptions,
    sources: &BackgroundSources,
    width: f64,
    height: f64,
) -> Result<(), RasterError> {
    // Each background type draws its own way
    match options.kind {
        // Gradient runs from the top-left corner to the bottom-right corner of the output
        BackgroundType::Gradient => {
            let c1 = parse_background_color(
                &options.gradient_color1_hex,
                Rgba {
                    r: 255,
                    g: 126,
                    b: 95,
                    a: 255,
                },
            );
            let c2 = parse_background_color(
                &options.gradient_color2_hex,
                Rgba {
                    r: 254,
                    g: 180,
                    b: 123,
                    a: 255,
                },
            );
            let shader = Shader::linear_gradient(Point::new(0.0, 0.0), Point::new(width, height), &[c1, c2])?;
            surface.draw_rect(
                Rect::new(0.0, 0.0, width, height),
                &Paint {
                    shader: Some(shader),
                    ..Paint::default()
                },
            )
        }
        // A flat colour
        BackgroundType::Color => {
            surface.clear(parse_background_color(
                &options.color_hex,
                Rgba {
                    r: 34,
                    g: 34,
                    b: 34,
                    a: 255,
                },
            ));
            Ok(())
        }
        // The image background uses the Fill layout; a missing picture leaves the background transparent
        BackgroundType::Image => match &sources.image {
            Some(picture) => draw_background_picture(surface, picture, WallpaperLayout::Fill, width, height),
            None => Ok(()),
        },
        // The wallpaper uses the layout the system reports
        BackgroundType::Wallpaper => match &sources.wallpaper {
            Some((picture, layout)) => draw_background_picture(surface, picture, *layout, width, height),
            None => Ok(()),
        },
        // Nothing behind the card
        BackgroundType::Transparent => Ok(()),
    }
}

/// Fills a surface with the background of the options, blurred when they ask for it. The blur works on a layer of its own, so
/// it cannot reach what is on the surface already.
///
/// # Errors
/// Any error of the drawing engine.
pub fn draw_background(
    surface: &mut Surface,
    options: &BeautifyOptions,
    sources: &BackgroundSources,
) -> Result<(), RasterError> {
    let (width, height) = (f64::from(surface.width()), f64::from(surface.height()));
    let sigma = non_negative(options.background_blur);
    // Off: straight onto the output, as before the option existed
    if sigma == 0.0 {
        return fill_background(surface, options, sources, width, height);
    }
    let mut layer = Surface::new(surface.width(), surface.height())?;
    fill_background(&mut layer, options, sources, width, height)?;
    // Clamp repeats the edge pixels outwards: the border of the output stays opaque
    let paint = Paint {
        image_filter: Some(ImageFilter::blur(sigma, sigma, TileMode::Clamp)?),
        ..Paint::default()
    };
    surface.draw_image(&layer.snapshot(), 0.0, 0.0, Some(&paint))
}

/// The card rectangle in output pixels.
fn card_rect(layout: &BeautifyLayout) -> Rect<ImageSpace> {
    Rect::new(
        layout.canvas_padding.left,
        layout.canvas_padding.top,
        layout.card_width,
        layout.card_height,
    )
}

/// Original: the box shadow — clipped out of the card's own area, blurred with sigma = radius / 2, offset 10 px down.
fn draw_card_shadow(
    surface: &mut Surface,
    card: Rect<ImageSpace>,
    radius: f64,
    options: &BeautifyOptions,
    layout: &BeautifyLayout,
) -> Result<(), RasterError> {
    let color = canvas_shadow_color(&options.shadow_color_hex);
    // A fully transparent shadow draws nothing
    if color.a == 0 {
        return Ok(());
    }
    let mut hole = Path::new();
    hole.add_round_rect(card, radius, radius);
    let mut everything = Path::new();
    let (w, h) = (f64::from(layout.width), f64::from(layout.height));
    everything.add_rect(Rect::new(-w, -h, w * 3.0, h * 3.0));
    let outside = everything.op(&hole, PathOp::Difference);
    surface.save();
    // The path boolean may be unsupported: the shadow is then drawn unclipped (the card covers most of it)
    if let Some(outside) = &outside {
        surface.clip_path(outside, true)?;
    }
    // Box-shadow blur radius → Gaussian sigma = radius / 2
    let sigma = non_negative(options.shadow_radius) / 2.0;
    // Only blur when the shadow has a positive radius; a zero radius is a hard-edged shadow
    let image_filter = if sigma > 0.0 {
        Some(ImageFilter::blur(sigma, sigma, TileMode::Decal)?)
    } else {
        None
    };
    let paint = Paint {
        color,
        anti_alias: true,
        image_filter,
        ..Paint::default()
    };
    let drawn = surface.draw_round_rect(
        Rect::new(card.x, card.y + CANVAS_SHADOW_OFFSET_Y, card.width, card.height),
        radius,
        radius,
        &paint,
    );
    // Restore the clip even when drawing failed
    surface.restore();
    drawn
}

/// The card: filled with the picture's top-left colour, clipping its content to the rounded shape.
fn draw_card(
    surface: &mut Surface,
    picture: &Image,
    image: &RgbaImage,
    card: Rect<ImageSpace>,
    radius: f64,
    padding: Thickness,
    layout: &BeautifyLayout,
) -> Result<(), RasterError> {
    let mut shape = Path::new();
    shape.add_round_rect(card, radius, radius);
    surface.save();
    // The whole card body is drawn inside one save/restore so the clips never leak
    let result = (|| {
        surface.clip_path(&shape, true)?;
        // Smart padding colour: the top-left pixel of the picture
        let d = image.data();
        surface.draw_rect(
            card,
            &Paint {
                anti_alias: true,
                ..fill(Rgba {
                    r: d[0],
                    g: d[1],
                    b: d[2],
                    a: d[3],
                })
            },
        )?;
        // The picture sits inside the frame padding; only the (smart-cropped) viewport is visible
        let (vx, vy, vw, vh) = layout.viewport;
        surface.clip_rect(
            Rect::new(
                card.x + padding.left,
                card.y + padding.top,
                f64::from(vw),
                f64::from(vh),
            ),
            false,
        )?;
        surface.draw_image(
            picture,
            card.x + padding.left - f64::from(vx),
            card.y + padding.top - f64::from(vy),
            None,
        )
    })();
    surface.restore();
    result
}

/// Renders the beautified image: a new picture the size of [`plan_beautify`]; the source is not modified.
///
/// # Errors
/// [`RasterError::TooLarge`] when the planned output cannot be allocated, or any error of the drawing engine.
pub fn beautify_image(
    image: &RgbaImage,
    options: &BeautifyOptions,
    sources: &BackgroundSources,
) -> Result<RgbaImage, RasterError> {
    let layout = plan_beautify(image, options);
    let mut surface = Surface::new(layout.width, layout.height)?;
    let picture = Image::from_rgba(image)?;
    // 1. Background over the whole output
    draw_background(&mut surface, options, sources)?;
    let card = card_rect(&layout);
    // Avalonia clamps the corner radius to half of the shorter side
    let radius = layout.corner_radius.min(card.width / 2.0).min(card.height / 2.0);
    // 2. Shadow behind the card only
    draw_card_shadow(&mut surface, card, radius, options, &layout)?;
    // 3. The card with the picture
    draw_card(
        &mut surface,
        &picture,
        image,
        card,
        radius,
        options.frame_padding(),
        &layout,
    )?;
    surface.read_rgba()
}
