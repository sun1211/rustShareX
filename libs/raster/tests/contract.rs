//! Port of `$TS packages/core/src/testing/contracts/raster.contract.ts` (card R3-01). Original: none (engine contract).
//!
//! Solid fills are exact; anti-aliased edges and filters use the tolerance named in each check (ADR 0006).

// The shared helpers below are not `#[test]` functions, so clippy's allow-expect-in-tests does not cover them
#![allow(clippy::expect_used)]

use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point, Rect};
use sx_raster::{
    BlendMode, ColorFilter, Font, Image, ImageFilter, Paint, PaintStyle, Path, PathOp, RasterError,
    RgbaImage, Sampling, Shader, Surface, TileMode, Typeface,
};

const RED: Rgba = Rgba {
    r: 255,
    g: 0,
    b: 0,
    a: 255,
};
const BLUE: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 255,
    a: 255,
};
const WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<ImageSpace> {
    Rect::new(x, y, w, h)
}

fn pt(x: f64, y: f64) -> Point<ImageSpace> {
    Point::new(x, y)
}

/// A paint that fills with `color` and no anti-aliasing.
fn solid(color: Rgba) -> Paint {
    Paint {
        color,
        anti_alias: false,
        ..Paint::default()
    }
}

/// Reads pixel (x, y) as `[r, g, b, a]` from a snapshot of the surface.
fn pixel_at(surface: &Surface, x: u32, y: u32) -> [u8; 4] {
    let rgba = surface.snapshot().to_rgba().expect("snapshot reads back");
    let i = ((y * rgba.width() + x) * 4) as usize;
    let d = rgba.data();
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

/// True when every channel is within `tolerance` of the expected value.
fn near(actual: &[u8], expected: &[u8], tolerance: i32) -> bool {
    expected
        .iter()
        .zip(actual)
        .all(|(e, a)| (i32::from(*e) - i32::from(*a)).abs() <= tolerance)
}

fn image_of(width: u32, height: u32, data: &[u8]) -> Image {
    Image::from_rgba(&RgbaImage::new(width, height, data.to_vec()).expect("valid buffer")).expect("image")
}

/// A font file the test machine has, or `None` (the text checks then do not run, like `fontBytes` in `$TS`).
fn font_bytes() -> Option<Vec<u8>> {
    [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
}

#[test]
fn from_rgba_and_to_rgba_round_trip_exactly() {
    // A 2x1 opaque image
    let source = [10, 20, 30, 255, 200, 100, 50, 255];
    let image = image_of(2, 1, &source);
    // Same size and same bytes back
    let back = image.to_rgba().expect("read back");
    assert_eq!((back.width(), back.height()), (2, 1));
    assert_eq!(back.data(), source);
}

#[test]
fn translucent_pixels_survive_the_round_trip_within_one_level() {
    // Premultiplication is lossy for low alpha; Skia's rounding keeps colour within 1 level at alpha 128
    let source = [200, 100, 50, 128];
    let back = image_of(1, 1, &source).to_rgba().expect("read back");
    assert_eq!(back.data()[3], 128);
    assert!(near(&back.data()[..3], &source[..3], 1), "{:?}", back.data());
}

#[test]
fn a_new_surface_is_transparent_and_a_solid_fill_is_exact() {
    let mut surface = Surface::new(4, 4).expect("surface");
    assert_eq!(pixel_at(&surface, 0, 0), [0, 0, 0, 0]);
    // Fill only the left 2x4 block: the right side stays transparent
    surface
        .draw_rect(rect(0.0, 0.0, 2.0, 4.0), &solid(RED))
        .expect("draw");
    assert_eq!(pixel_at(&surface, 1, 3), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 2, 0), [0, 0, 0, 0]);
}

#[test]
fn clear_replaces_everything_with_the_color() {
    let mut surface = Surface::new(3, 3).expect("surface");
    surface.clear(BLUE);
    assert_eq!(pixel_at(&surface, 2, 2), [0, 0, 255, 255]);
}

#[test]
fn transforms_apply_to_later_drawing_save_and_restore_undo_them() {
    let mut surface = Surface::new(8, 8).expect("surface");
    let paint = solid(RED);
    // Scale 2x then translate (1, 1): a 1x1 rect lands on the 2x2 block starting at (2, 2)
    surface.save();
    surface.scale(2.0, 2.0).expect("scale");
    surface.translate(1.0, 1.0).expect("translate");
    surface.draw_rect(rect(0.0, 0.0, 1.0, 1.0), &paint).expect("draw");
    surface.restore();
    assert_eq!(pixel_at(&surface, 3, 3), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 1, 1), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&surface, 4, 4), [0, 0, 0, 0]);
    // After restore the transform is the identity again
    surface.draw_rect(rect(6.0, 6.0, 1.0, 1.0), &paint).expect("draw");
    assert_eq!(pixel_at(&surface, 6, 6), [255, 0, 0, 255]);
}

#[test]
fn rotate_and_concat_move_later_drawing() {
    let mut surface = Surface::new(10, 10).expect("surface");
    // Rotating 90 degrees about the origin maps the rect (2,0)-(4,2) to x in -2..0: nothing visible
    surface.save();
    surface.rotate(90.0).expect("rotate");
    surface
        .draw_rect(rect(2.0, 0.0, 2.0, 2.0), &solid(RED))
        .expect("draw");
    surface.restore();
    assert_eq!(pixel_at(&surface, 1, 2), [0, 0, 0, 0]);
    // An affine [sx, kx, tx, ky, sy, ty] translating by (5, 5) puts a 1x1 rect on pixel (5, 5)
    surface.concat([1.0, 0.0, 5.0, 0.0, 1.0, 5.0]).expect("concat");
    surface
        .draw_rect(rect(0.0, 0.0, 1.0, 1.0), &solid(RED))
        .expect("draw");
    assert_eq!(pixel_at(&surface, 5, 5), [255, 0, 0, 255]);
}

#[test]
fn clip_rect_limits_drawing_until_restore() {
    let mut surface = Surface::new(6, 6).expect("surface");
    // Clip to the left half, draw over the whole surface, then restore the clip
    surface.save();
    surface.clip_rect(rect(0.0, 0.0, 3.0, 6.0), false).expect("clip");
    surface
        .draw_rect(rect(0.0, 0.0, 6.0, 6.0), &solid(RED))
        .expect("draw");
    surface.restore();
    assert_eq!(pixel_at(&surface, 2, 2), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 4, 2), [0, 0, 0, 0]);
}

#[test]
fn clip_path_limits_drawing_to_the_path() {
    let mut surface = Surface::new(10, 10).expect("surface");
    // The clip is the left half of the surface
    let mut path = Path::new();
    path.add_rect(rect(0.0, 0.0, 5.0, 10.0));
    // Clip, fill everything, then undo the clip
    surface.save();
    surface.clip_path(&path, false).expect("clip");
    surface
        .draw_rect(rect(0.0, 0.0, 10.0, 10.0), &solid(RED))
        .expect("draw");
    surface.restore();
    // Inside the clip it is painted, outside it stays transparent
    assert_eq!(pixel_at(&surface, 4, 5), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 6, 5), [0, 0, 0, 0]);
}

#[test]
fn blend_modes_combine_source_and_destination_multiply() {
    let mut surface = Surface::new(2, 2).expect("surface");
    surface.clear(Rgba {
        r: 255,
        g: 128,
        b: 0,
        a: 255,
    });
    let paint = Paint {
        color: Rgba {
            r: 128,
            g: 128,
            b: 128,
            a: 255,
        },
        blend_mode: BlendMode::Multiply,
        anti_alias: false,
        ..Paint::default()
    };
    surface.draw_rect(rect(0.0, 0.0, 2.0, 2.0), &paint).expect("draw");
    // 255*128/255 = 128, 128*128/255 = 64, 0
    assert!(near(&pixel_at(&surface, 0, 0), &[128, 64, 0, 255], 2));
}

#[test]
fn a_stroked_line_covers_its_centre_pixels_and_leaves_the_far_pixels_alone() {
    let mut surface = Surface::new(12, 12).expect("surface");
    let paint = Paint {
        color: RED,
        style: PaintStyle::Stroke,
        stroke_width: 2.0,
        ..Paint::default()
    };
    surface
        .draw_line(pt(0.0, 6.0), pt(12.0, 6.0), &paint)
        .expect("draw");
    // The 2 px wide line centred on y=6 covers rows 5 and 6 fully
    assert!(near(&pixel_at(&surface, 6, 5), &[255, 0, 0, 255], 8));
    assert!(near(&pixel_at(&surface, 6, 6), &[255, 0, 0, 255], 8));
    assert_eq!(pixel_at(&surface, 6, 1), [0, 0, 0, 0]);
}

#[test]
fn paths_fill_their_interior_report_bounds_and_support_boolean_union() {
    let mut surface = Surface::new(10, 10).expect("surface");
    // A right triangle with the corner at (0, 0)
    let mut path = Path::new();
    path.move_to(0.0, 0.0)
        .line_to(10.0, 0.0)
        .line_to(0.0, 10.0)
        .close();
    surface.draw_path(&path, &solid(RED)).expect("draw");
    assert_eq!(pixel_at(&surface, 1, 1), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 9, 9), [0, 0, 0, 0]);
    assert_eq!(path.bounds(), Some(rect(0.0, 0.0, 10.0, 10.0)));
    // Union with a rectangle grows the bounds
    let mut square = Path::new();
    square.add_rect(rect(5.0, 5.0, 10.0, 10.0));
    let union = path.op(&square, PathOp::Union).expect("skia has path ops");
    assert_eq!(union.bounds(), Some(rect(0.0, 0.0, 15.0, 15.0)));
}

#[test]
fn curves_ovals_and_round_rects_build_paths_with_the_expected_bounds() {
    // Quad and cubic curves stay within their control hull
    let mut curves = Path::new();
    curves
        .move_to(0.0, 0.0)
        .quad_to(5.0, 10.0, 10.0, 0.0)
        .cubic_to(12.0, 4.0, 14.0, 4.0, 16.0, 0.0);
    let b = curves.bounds().expect("bounds");
    assert!(
        b.x >= 0.0 && b.x + b.width <= 16.0 + 1e-6 && b.height <= 10.0,
        "{b:?}"
    );
    // Oval and round rect cover their rectangle exactly
    let mut shapes = Path::new();
    shapes.add_oval(rect(1.0, 2.0, 6.0, 4.0));
    assert_eq!(shapes.bounds(), Some(rect(1.0, 2.0, 6.0, 4.0)));
    let mut rounded = Path::new();
    rounded.add_round_rect(rect(0.0, 0.0, 8.0, 8.0), 2.0, 2.0);
    assert_eq!(rounded.bounds(), Some(rect(0.0, 0.0, 8.0, 8.0)));
    // An arc starting a new contour reports finite bounds
    let mut arc = Path::new();
    arc.arc_to(rect(0.0, 0.0, 10.0, 10.0), 0.0, 90.0, true);
    assert!(arc.bounds().is_some());
    // An empty path has no bounds
    assert_eq!(Path::new().bounds(), None);
}

#[test]
fn a_linear_gradient_runs_from_the_first_to_the_last_color() {
    let mut surface = Surface::new(20, 2).expect("surface");
    let shader = Shader::linear_gradient(pt(0.0, 0.0), pt(20.0, 0.0), &[RED, BLUE]).expect("shader");
    let paint = Paint {
        shader: Some(shader),
        anti_alias: false,
        ..Paint::default()
    };
    surface
        .draw_rect(rect(0.0, 0.0, 20.0, 2.0), &paint)
        .expect("draw");
    let (left, middle, right) = (
        pixel_at(&surface, 0, 0),
        pixel_at(&surface, 10, 0),
        pixel_at(&surface, 19, 0),
    );
    // Red fades out and blue fades in; the middle is a mix of both
    assert!(left[0] > 230 && left[2] < 25, "{left:?}");
    assert!(right[2] > 230 && right[0] < 25, "{right:?}");
    assert!(middle[0] > 80 && middle[2] > 80, "{middle:?}");
}

#[test]
fn radial_and_sweep_gradients_paint_and_bad_stops_are_refused() {
    let mut surface = Surface::new(21, 21).expect("surface");
    let radial = Shader::radial_gradient(pt(10.0, 10.0), 10.0, &[WHITE, BLUE]).expect("radial");
    let paint = Paint {
        shader: Some(radial),
        anti_alias: false,
        ..Paint::default()
    };
    surface
        .draw_rect(rect(0.0, 0.0, 21.0, 21.0), &paint)
        .expect("draw");
    // White in the middle (pixel 10,10 is sampled at 10.5,10.5, so ~7% of the way to blue), blue at the rim
    assert!(near(&pixel_at(&surface, 10, 10), &[255, 255, 255, 255], 24));
    assert!(near(&pixel_at(&surface, 0, 10), &[0, 0, 255, 255], 40));
    let sweep = Shader::sweep_gradient(pt(10.0, 10.0), &[RED, BLUE]).expect("sweep");
    let mut other = Surface::new(21, 21).expect("surface");
    let sweep_paint = Paint {
        shader: Some(sweep),
        ..Paint::default()
    };
    other
        .draw_rect(rect(0.0, 0.0, 21.0, 21.0), &sweep_paint)
        .expect("draw");
    assert_eq!(pixel_at(&other, 10, 10)[3], 255);
    // One colour is not a gradient; a NaN centre is refused
    assert!(Shader::linear_gradient(pt(0.0, 0.0), pt(1.0, 0.0), &[RED]).is_err());
    assert_eq!(
        Shader::radial_gradient(pt(f64::NAN, 0.0), 1.0, &[RED, BLUE]).err(),
        Some(RasterError::NonFinite("centre.x"))
    );
}

#[test]
fn a_blur_filter_spreads_a_single_bright_pixel_into_its_neighbours() {
    let mut surface = Surface::new(15, 15).expect("surface");
    let filter = ImageFilter::blur(2.0, 2.0, TileMode::Decal).expect("filter");
    let paint = Paint {
        color: WHITE,
        image_filter: Some(filter),
        anti_alias: false,
        ..Paint::default()
    };
    surface.draw_rect(rect(7.0, 7.0, 1.0, 1.0), &paint).expect("draw");
    let (centre, neighbour) = (pixel_at(&surface, 7, 7), pixel_at(&surface, 8, 7));
    // The centre is dimmer than a solid pixel and the neighbour received some of it
    assert!(centre[3] < 255 && centre[3] > 0, "{centre:?}");
    assert!(neighbour[3] > 0, "{neighbour:?}");
}

#[test]
fn blurring_a_flat_picture_with_decal_edges_keeps_its_color_and_only_fades_the_alpha_at_the_border() {
    // Opaque gray picture drawn through a blur filter
    let data: Vec<u8> = (0..30 * 30 * 4)
        // Alpha byte (every fourth) is opaque, the colour channels are gray 90
        .map(|i| if i % 4 == 3 { 255 } else { 90 })
        .collect();
    let source = image_of(30, 30, &data);
    let mut surface = Surface::new(30, 30).expect("surface");
    let paint = Paint {
        image_filter: Some(ImageFilter::blur(3.0, 3.0, TileMode::Decal).expect("filter")),
        ..Paint::default()
    };
    surface.draw_image(&source, 0.0, 0.0, Some(&paint)).expect("draw");
    // Centre untouched; corner keeps the straight colour while alpha drops (premultiplied math)
    assert!(near(&pixel_at(&surface, 15, 15), &[90, 90, 90, 255], 2));
    let corner = pixel_at(&surface, 0, 0);
    assert!(near(&corner[..3], &[90, 90, 90], 4), "{corner:?}");
    assert!(corner[3] > 50 && corner[3] < 110, "{corner:?}");
}

#[test]
fn a_color_matrix_filter_transforms_colors_invert() {
    let mut surface = Surface::new(2, 2).expect("surface");
    // Offsets are on the 0..255 scale: out = 255 - in
    #[rustfmt::skip]
    let invert = ColorFilter::matrix(&[
        -1.0, 0.0, 0.0, 0.0, 255.0,
        0.0, -1.0, 0.0, 0.0, 255.0,
        0.0, 0.0, -1.0, 0.0, 255.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ])
    .expect("filter");
    let paint = Paint {
        color_filter: Some(invert),
        anti_alias: false,
        ..Paint::default()
    };
    let source = image_of(1, 1, &[10, 100, 250, 255]);
    surface.draw_image(&source, 0.0, 0.0, Some(&paint)).expect("draw");
    assert!(near(&pixel_at(&surface, 0, 0), &[245, 155, 5, 255], 2));
}

#[test]
fn blend_color_filter_tints_and_image_filters_compose() {
    // src-in keeps the shape's alpha and replaces its colour
    let mut surface = Surface::new(2, 1).expect("surface");
    let tint = ColorFilter::blend(RED, BlendMode::SrcIn);
    let paint = Paint {
        color_filter: Some(tint),
        ..Paint::default()
    };
    surface
        .draw_image(&image_of(1, 1, &[0, 255, 0, 255]), 0.0, 0.0, Some(&paint))
        .expect("draw");
    assert_eq!(pixel_at(&surface, 0, 0), [255, 0, 0, 255]);
    // Colour matrix, dilate, erode and drop shadow filters all build
    let matrix = ColorFilter::matrix(&[0.0; 20]).expect("matrix");
    assert!(ImageFilter::color_filter(&matrix).is_some());
    assert!(ImageFilter::dilate(1.0, 1.0).is_some());
    assert!(ImageFilter::erode(1.0, 1.0).is_some());
    assert!(
        ImageFilter::drop_shadow(
            2.0,
            2.0,
            1.0,
            1.0,
            Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 128
            }
        )
        .is_some()
    );
}

#[test]
fn draw_image_rect_with_nearest_sampling_scales_without_blending() {
    let mut surface = Surface::new(4, 4).expect("surface");
    // A 2x1 source scaled to 4x4: each source pixel covers half the width
    let source = image_of(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]);
    surface
        .draw_image_rect(
            &source,
            rect(0.0, 0.0, 2.0, 1.0),
            rect(0.0, 0.0, 4.0, 4.0),
            Sampling::Nearest,
            None,
        )
        .expect("draw");
    assert_eq!(pixel_at(&surface, 1, 2), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 3, 2), [0, 0, 255, 255]);
}

#[test]
fn cubic_sampling_enlarges_a_ramp_smoothly_without_leaving_its_range() {
    let ramp = image_of(
        4,
        1,
        &[
            0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 255, 255, 255, 255, 255,
        ],
    );
    // Draw the 4x1 ramp into a 16x1 surface with Catmull-Rom and with Mitchell sampling
    for sampling in [Sampling::CatmullRom, Sampling::Mitchell] {
        let mut surface = Surface::new(16, 1).expect("surface");
        surface
            .draw_image_rect(
                &ramp,
                rect(0.0, 0.0, 4.0, 1.0),
                rect(0.0, 0.0, 16.0, 1.0),
                sampling,
                None,
            )
            .expect("draw");
        let (left, middle, right) = (
            pixel_at(&surface, 0, 0)[0],
            pixel_at(&surface, 8, 0)[0],
            pixel_at(&surface, 15, 0)[0],
        );
        // Brighter to the right, and the middle sits between the ends
        assert!(
            left < middle && middle < right && left <= 40 && right >= 215,
            "{left} {middle} {right}"
        );
    }
}

#[test]
fn shapes_oval_round_rect_and_mask_blur_draw() {
    let mut surface = Surface::new(20, 20).expect("surface");
    surface
        .draw_oval(rect(0.0, 0.0, 20.0, 20.0), &solid(RED))
        .expect("oval");
    // Inside the oval vs the square's corner
    assert_eq!(pixel_at(&surface, 10, 10), [255, 0, 0, 255]);
    assert_eq!(pixel_at(&surface, 0, 0), [0, 0, 0, 0]);
    let mut second = Surface::new(20, 20).expect("surface");
    second
        .draw_round_rect(rect(0.0, 0.0, 20.0, 20.0), 10.0, 10.0, &solid(RED))
        .expect("round rect");
    assert_eq!(pixel_at(&second, 0, 0), [0, 0, 0, 0]);
    assert_eq!(pixel_at(&second, 10, 10), [255, 0, 0, 255]);
    // A mask blur softens the edge: the pixel just outside a solid square gets some coverage
    let mut third = Surface::new(20, 20).expect("surface");
    let soft = Paint {
        color: RED,
        mask_blur_sigma: Some(2.0),
        ..Paint::default()
    };
    third
        .draw_rect(rect(5.0, 5.0, 10.0, 10.0), &soft)
        .expect("blurred rect");
    assert!(pixel_at(&third, 4, 10)[3] > 0);
}

#[test]
fn dispose_is_idempotent_and_dropping_after_a_failed_draw_is_safe() {
    // Rust frees on drop; a failed draw must leave the surface usable
    let mut surface = Surface::new(2, 2).expect("surface");
    assert!(
        surface
            .draw_rect(rect(f64::NAN, 0.0, 1.0, 1.0), &solid(RED))
            .is_err()
    );
    surface
        .draw_rect(rect(0.0, 0.0, 1.0, 1.0), &solid(RED))
        .expect("still usable");
    assert_eq!(pixel_at(&surface, 0, 0), [255, 0, 0, 255]);
    // Clones of an image outlive the original
    let image = image_of(1, 1, &[1, 2, 3, 255]);
    let copy = image.clone();
    drop(image);
    assert_eq!(copy.to_rgba().expect("read").data(), [1, 2, 3, 255]);
}

#[test]
fn measures_and_draws_text_when_a_font_is_supplied() {
    // Without a font on this machine the check has nothing to run on
    let Some(bytes) = font_bytes() else { return };
    let typeface = Typeface::from_bytes(&bytes).expect("typeface");
    let font = Font::new(&typeface, 20.0).expect("font");
    // A longer string is wider, and a font has a positive height
    let (short, long) = (font.measure("i"), font.measure("iiiiiiii"));
    assert!(long.width > short.width && short.width > 0.0);
    assert!(long.ascent > 0.0 && long.descent >= 0.0);
    // Line metrics and ink bounds: blank text has no ink, a letter has some inside its advance
    let line = font.metrics();
    assert!(line.ascent > 0.0 && line.descent > 0.0 && line.leading >= 0.0);
    assert_eq!(font.ink_bounds("   ").width, 0.0);
    let ink = font.ink_bounds("H");
    assert!(
        ink.width > 0.0 && ink.height > 0.0 && ink.y < 0.0 && ink.x >= 0.0,
        "{ink:?}"
    );
    let mut surface = Surface::new(80, 40).expect("surface");
    surface
        .draw_text(
            "HI",
            4.0,
            30.0,
            &font,
            &Paint {
                color: WHITE,
                ..Paint::default()
            },
        )
        .expect("draw text");
    // Some pixels were painted
    let painted = surface
        .read_rgba()
        .expect("read")
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[3] > 0);
    assert!(painted);
}

#[test]
fn garbage_font_bytes_and_bad_font_sizes_are_refused() {
    // Garbage bytes are not a font
    assert!(Typeface::from_bytes(&[1, 2, 3, 4]).is_err());
    // The size checks need a real font; without a system font there is nothing more to test
    let Some(bytes) = font_bytes() else { return };
    let typeface = Typeface::from_bytes(&bytes).expect("typeface");
    // Zero, NaN and negative sizes are all refused
    assert!(Font::new(&typeface, 0.0).is_err());
    assert!(Font::new(&typeface, f64::NAN).is_err());
    assert!(Font::new(&typeface, -3.0).is_err());
}
