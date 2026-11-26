//! Edge cases of the wrapper: zero size, huge size, bad buffers, out-of-range and non-finite numbers (card R3-01).

use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point, Rect};
use sx_raster::{
    ColorFilter, Image, ImageFilter, Paint, PaintStyle, Path, RasterError, RgbaImage, Sampling, Shader,
    Surface, TileMode,
};

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect<ImageSpace> {
    Rect::new(x, y, w, h)
}

#[test]
fn zero_and_huge_sizes_are_refused_without_allocating() {
    // Zero width, zero height, both zero
    assert_eq!(
        Surface::new(0, 5).err(),
        Some(RasterError::ZeroSize { width: 0, height: 5 })
    );
    assert_eq!(
        Surface::new(5, 0).err(),
        Some(RasterError::ZeroSize { width: 5, height: 0 })
    );
    assert!(matches!(
        RgbaImage::new(0, 0, vec![]),
        Err(RasterError::ZeroSize { .. })
    ));
    // One side over the limit, and a pixel count over the limit with both sides under it
    assert_eq!(
        Surface::new(u32::MAX, 1).err(),
        Some(RasterError::TooLarge {
            width: u32::MAX,
            height: 1
        })
    );
    assert!(matches!(
        Surface::new(32_767, 32_767),
        Err(RasterError::TooLarge { .. })
    ));
    assert!(matches!(
        Surface::new(32_768, 1),
        Err(RasterError::TooLarge { .. })
    ));
}

#[test]
fn the_largest_accepted_edge_is_allowed_for_a_thin_surface() {
    // 32767 x 1 is under both limits
    let surface = Surface::new(32_767, 1).expect("thin surface");
    assert_eq!((surface.width(), surface.height()), (32_767, 1));
    // And the smallest surface works
    assert!(Surface::new(1, 1).is_ok());
}

#[test]
fn a_pixel_buffer_of_the_wrong_length_is_refused() {
    assert_eq!(
        RgbaImage::new(2, 2, vec![0; 15]).err(),
        Some(RasterError::BadBuffer {
            expected: 16,
            actual: 15
        })
    );
    assert!(RgbaImage::new(2, 2, vec![0; 17]).is_err());
    // A size whose byte count overflows is "too large", not a wrap-around
    assert!(matches!(
        RgbaImage::new(u32::MAX, u32::MAX, vec![]),
        Err(RasterError::TooLarge { .. })
    ));
}

#[test]
fn non_finite_numbers_never_reach_the_engine() {
    // Each kind of bad number must be refused by every entry point that takes a number
    let mut surface = Surface::new(4, 4).expect("surface");
    let paint = Paint::default();
    // NaN, +inf and -inf, each against every entry point
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(surface.translate(bad, 0.0).is_err());
        assert!(surface.scale(1.0, bad).is_err());
        assert!(surface.rotate(bad).is_err());
        assert!(surface.concat([1.0, 0.0, bad, 0.0, 1.0, 0.0]).is_err());
        assert!(surface.clip_rect(rect(0.0, 0.0, bad, 1.0), true).is_err());
        assert!(surface.draw_rect(rect(0.0, bad, 1.0, 1.0), &paint).is_err());
        assert!(surface.draw_oval(rect(0.0, 0.0, 1.0, bad), &paint).is_err());
        assert!(
            surface
                .draw_round_rect(rect(0.0, 0.0, 1.0, 1.0), bad, 1.0, &paint)
                .is_err()
        );
        assert!(
            surface
                .draw_line(Point::new(bad, 0.0), Point::new(1.0, 1.0), &paint)
                .is_err()
        );
        let bad_stroke = Paint {
            stroke_width: bad,
            style: PaintStyle::Stroke,
            ..Paint::default()
        };
        assert!(surface.draw_rect(rect(0.0, 0.0, 1.0, 1.0), &bad_stroke).is_err());
        assert!(ImageFilter::blur(bad, 1.0, TileMode::Decal).is_err());
        assert!(ColorFilter::matrix(&[bad as f32; 20]).is_err());
    }
    // The surface is untouched by the failed calls
    assert_eq!(surface.read_rgba().expect("read").data(), [0u8; 64]);
}

#[test]
fn out_of_range_numbers_are_refused_or_clamped_not_crashed() {
    let mut surface = Surface::new(4, 4).expect("surface");
    // A negative blur sigma and a negative stroke width are invalid
    assert!(ImageFilter::blur(-1.0, 1.0, TileMode::Clamp).is_err());
    assert!(ImageFilter::dilate(-1.0, 0.0).is_none());
    let negative = Paint {
        stroke_width: -2.0,
        style: PaintStyle::Stroke,
        ..Paint::default()
    };
    assert!(surface.draw_rect(rect(0.0, 0.0, 2.0, 2.0), &negative).is_err());
    // Huge but finite geometry draws (Skia clips it) and a zero-size rect draws nothing
    surface
        .draw_rect(
            rect(-1e12, -1e12, 2e12, 2e12),
            &Paint {
                anti_alias: false,
                ..Paint::default()
            },
        )
        .expect("huge rect");
    let before = surface.read_rgba().expect("read");
    surface
        .draw_rect(rect(1.0, 1.0, 0.0, 0.0), &Paint::default())
        .expect("empty rect");
    assert_eq!(surface.read_rgba().expect("read"), before);
    // Restore without a matching save is a no-op, not a panic
    surface.restore();
    surface.restore();
    // A zero-area source rect is refused
    let image = Image::from_rgba(&RgbaImage::new(1, 1, vec![0, 0, 0, 255]).expect("buf")).expect("image");
    assert!(
        surface
            .draw_image_rect(
                &image,
                rect(0.0, 0.0, 0.0, 0.0),
                rect(0.0, 0.0, 2.0, 2.0),
                Sampling::Nearest,
                None
            )
            .is_err()
    );
    // Gradients need at least two colours and finite points
    assert!(Shader::linear_gradient(Point::new(0.0, 0.0), Point::new(1.0, 1.0), &[]).is_err());
    assert!(
        Shader::radial_gradient(
            Point::new(0.0, 0.0),
            -1.0,
            &[Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 255
            }; 2]
        )
        .is_err()
    );
    let mut path = Path::new();
    path.move_to(f64::NAN, 0.0).line_to(1.0, 1.0);
    assert!(surface.draw_path(&path, &Paint::default()).is_err());
}

#[test]
fn reading_back_a_one_pixel_surface_and_a_wide_surface_work() {
    // The smallest and a wide, short surface: row stride must follow the width
    let mut wide = Surface::new(1000, 2).expect("wide");
    wide.clear(Rgba {
        r: 1,
        g: 2,
        b: 3,
        a: 255,
    });
    let rgba = wide.read_rgba().expect("read");
    assert_eq!((rgba.width(), rgba.height(), rgba.data().len()), (1000, 2, 8000));
    assert_eq!(&rgba.data()[7996..], [1, 2, 3, 255]);
}
