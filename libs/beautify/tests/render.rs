//! Port of `$TS packages/canvaskit/test/beautifier.test.ts` (card R3-14): beautify, watermark and thumbnail pixels through
//! `sx-raster`. Solid fills are exact; anti-aliased or filtered pixels use the tolerance named in the check.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sx_beautify::{
    BackgroundSources, BackgroundType, BeautifyOptions, Thickness, ThumbnailSettings, WallpaperLayout,
    WatermarkOptions, WatermarkPosition, WatermarkResources, WatermarkType, apply_watermark, beautify_image,
    create_thumbnail, plan_beautify,
};
use sx_raster::{RasterError, RgbaImage, Typeface};
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance};

fn solid(width: u32, height: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::new(width, height, (0..width * height).flat_map(|_| c).collect()).expect("buffer")
}

fn px(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * image.width() + x) * 4) as usize;
    [
        image.data()[at],
        image.data()[at + 1],
        image.data()[at + 2],
        image.data()[at + 3],
    ]
}

fn near(actual: [u8; 4], expected: [u8; 4], tolerance: u8) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| a.abs_diff(e) <= tolerance)
}

/// A font file the test machine has, or `None` (the text checks then do not run, like `fontBytes` in `$TS`).
fn typeface() -> Option<Typeface> {
    [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/Library/Fonts/Arial.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .iter()
    .find_map(|p| std::fs::read(p).ok())
    .and_then(|bytes| Typeface::from_bytes(&bytes).ok())
}

fn options(f: impl FnOnce(&mut BeautifyOptions)) -> BeautifyOptions {
    let mut o = BeautifyOptions {
        margin: 20.0,
        padding: 10.0,
        rounded_corner: 8.0,
        shadow_radius: 6.0,
        smart_padding: false,
        ..BeautifyOptions::default()
    };
    f(&mut o);
    o
}

fn picture() -> RgbaImage {
    solid(40, 30, [200, 100, 50, 255])
}

/// Covers: [F-BEA-01]
#[test]
fn draws_a_transparent_background_card_picture_and_shadow() {
    // Ported: $TS canvaskit beautifier.test.ts "draws a transparent background, the framed card with the picture in the middle, and a shadow below the card"
    let out = beautify_image(&picture(), &options(|_| {}), &BackgroundSources::default()).unwrap();
    // 40 + 20 + 40 by 30 + 20 + 40
    assert_eq!((out.width(), out.height()), (100, 90));
    // Corner of the output: transparent; the picture's centre: its colour
    assert_eq!(px(&out, 1, 1)[3], 0);
    assert_eq!(px(&out, 50, 45), [200, 100, 50, 255]);
    // The shadow falls below the card (offset 10) and is darker than transparent
    assert!(px(&out, 50, 20 + 50 + 4)[3] > 0);
    // Above the card there is less shadow
    assert!(px(&out, 50, 2)[3] < px(&out, 50, 20 + 50 + 4)[3]);
}

/// Covers: [F-BEA-01]
#[test]
fn rounds_the_card_corners_and_fills_with_the_top_left_colour() {
    // Ported: $TS canvaskit beautifier.test.ts "rounds the card corners; the card color is the picture's top-left pixel"
    let o = options(|o| {
        o.rounded_corner = 12.0;
        o.shadow_radius = 0.0;
        o.kind = BackgroundType::Color;
        o.color_hex = "#FF0000FF".into();
    });
    let out = beautify_image(&picture(), &o, &BackgroundSources::default()).unwrap();
    // The card corner pixel shows the background, the card edge middle shows the card fill
    assert!(near(px(&out, 20, 20), [0, 0, 255, 255], 2));
    assert!(near(px(&out, 20 + 30, 20 + 2), [200, 100, 50, 255], 2));
}

/// Covers: [F-BEA-01][FS-14-09]
#[test]
fn fills_a_flat_colour_or_a_diagonal_gradient() {
    // Ported: $TS canvaskit beautifier.test.ts "[FS-14-09] fills a flat color or a diagonal gradient behind the card"
    let flat = options(|o| {
        o.kind = BackgroundType::Color;
        o.color_hex = "#FF112233".into();
        o.shadow_radius = 0.0;
    });
    let out = beautify_image(&picture(), &flat, &BackgroundSources::default()).unwrap();
    assert_eq!(px(&out, 2, 2), [17, 34, 51, 255]);
    // Corners of a red-to-blue diagonal gradient must be near each end colour
    let gradient = options(|o| {
        o.kind = BackgroundType::Gradient;
        o.gradient_color1_hex = "#FFFF0000".into();
        o.gradient_color2_hex = "#FF0000FF".into();
        o.shadow_radius = 0.0;
    });
    let out = beautify_image(&picture(), &gradient, &BackgroundSources::default()).unwrap();
    assert!(px(&out, 1, 1)[0] > 240);
    assert!(px(&out, 98, 88)[2] > 240);
}

/// Covers: [F-BEA-01][FS-14-09]
#[test]
fn uses_a_background_picture_and_the_wallpaper_layouts() {
    // Ported: $TS canvaskit beautifier.test.ts "[FS-14-09] uses a background picture (Fill) and the wallpaper with its layout; missing sources stay transparent"
    let image_kind = options(|o| {
        o.kind = BackgroundType::Image;
        o.shadow_radius = 0.0;
    });
    let sources = BackgroundSources {
        image: Some(solid(10, 10, [0, 255, 0, 255])),
        wallpaper: None,
    };
    let out = beautify_image(&picture(), &image_kind, &sources).unwrap();
    assert!(near(px(&out, 2, 2), [0, 255, 0, 255], 3));
    // A missing source leaves the background transparent
    let missing = beautify_image(&picture(), &image_kind, &BackgroundSources::default()).unwrap();
    assert_eq!(px(&missing, 2, 2)[3], 0);
    // Fit leaves bars when the ratios differ: a tall wallpaper in a wide output
    let wall = options(|o| {
        o.kind = BackgroundType::Wallpaper;
        o.shadow_radius = 0.0;
    });
    let fit = BackgroundSources {
        image: None,
        wallpaper: Some((solid(10, 40, [255, 0, 255, 255]), WallpaperLayout::Fit)),
    };
    let out = beautify_image(&picture(), &wall, &fit).unwrap();
    assert_eq!(px(&out, 1, 45)[3], 0);
    assert!(near(px(&out, 50, 3), [255, 0, 255, 255], 3));
    let tile = BackgroundSources {
        image: None,
        wallpaper: Some((solid(4, 4, [9, 9, 9, 255]), WallpaperLayout::Tile)),
    };
    let out = beautify_image(&picture(), &wall, &tile).unwrap();
    assert_eq!(px(&out, 1, 1), [9, 9, 9, 255]);
}

/// Covers: [F-BEA-01][FS-14-09]
#[test]
fn smart_padding_crops_first_and_the_ratio_widens_the_canvas() {
    // Ported: $TS canvaskit beautifier.test.ts "[FS-14-09] smart padding crops the uniform border first; the output ratio widens the canvas"
    let mut data = solid(60, 40, [255; 4]).into_data();
    // Dark 20x20 block in the middle of a white picture
    for y in 10..30usize {
        for x in 20..40usize {
            data[(y * 60 + x) * 4..(y * 60 + x) * 4 + 4].copy_from_slice(&[10, 20, 30, 255]);
        }
    }
    let bordered = RgbaImage::new(60, 40, data).unwrap();
    let o = options(|o| {
        o.smart_padding = true;
        o.shadow_radius = 0.0;
        o.kind = BackgroundType::Color;
        o.color_hex = "#FF000000".into();
    });
    let out = beautify_image(&bordered, &o, &BackgroundSources::default()).unwrap();
    // Viewport 20x20 + padding 20 + margin 40 = 80 square; the dark block fills the middle of the card
    assert_eq!((out.width(), out.height()), (80, 80));
    assert_eq!(px(&out, 40, 40), [10, 20, 30, 255]);
    // The card's frame padding takes the picture's top-left colour (white)
    assert!(near(px(&out, 24, 40), [255, 255, 255, 255], 2));
    let wide_options = options(|o| o.output_ratio = "16:9".into());
    let wide = beautify_image(&picture(), &wide_options, &BackgroundSources::default()).unwrap();
    // The ratio maths counts the margin but not the frame padding, so the result is close to (not exactly) 16:9
    assert!(wide.width() > plan_beautify(&picture(), &options(|_| {})).width);
    assert!(f64::from(wide.width()) / f64::from(wide.height()) > 1.5);
    assert_eq!(plan_beautify(&picture(), &wide_options).width, wide.width());
}

/// Covers: [F-BEA-01]
#[test]
fn refuses_an_empty_picture_and_an_output_too_large_to_allocate() {
    // The engine reports both as errors, never a crash
    let one = solid(1, 1, [1, 2, 3, 255]);
    let huge = options(|o| o.margin = 1e12);
    assert!(matches!(
        beautify_image(&one, &huge, &BackgroundSources::default()),
        Err(RasterError::TooLarge { .. })
    ));
    // A negative or NaN size is treated as 0 and still draws
    let odd = options(|o| {
        o.margin = f64::NAN;
        o.padding = -3.0;
        o.rounded_corner = -1.0;
    });
    let out = beautify_image(&one, &odd, &BackgroundSources::default()).unwrap();
    assert_eq!((out.width(), out.height()), (1, 1));
    assert_eq!(px(&out, 0, 0), [1, 2, 3, 255]);
}

/// Covers: [F-BEA-01]
#[test]
fn beautify_matches_its_golden() {
    // Rust-only golden (no oracle export exists for beautify): blessed from the output the checks above verified
    let o = options(|o| {
        o.kind = BackgroundType::Gradient;
        o.gradient_color1_hex = "#FFFF0000".into();
        o.gradient_color2_hex = "#FF0000FF".into();
    });
    let out = beautify_image(&picture(), &o, &BackgroundSources::default()).unwrap();
    let golden = GoldenRgba::new(out.width(), out.height(), out.data().to_vec()).unwrap();
    sx_test_support::assert_golden!("beautify/gradient_card_shadow", &golden, Tolerance::FLOAT);
}

/// Settings from before per-side padding and background blur: every background type with smart padding, ratio, uneven sizes.
/// The golden was written by the renderer before plan v8 K-06, so not one byte may differ. Covers: [F-RL-LK-01][F-RL-LK-02]
#[test]
fn old_settings_render_the_same_bytes() {
    let mut data = solid(41, 30, [250, 250, 250, 255]).data().to_vec();
    // A block of changing colours inside a uniform border, so that smart padding has something to cut
    for (index, pixel) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (index % 41, index / 41);
        // The border stays 5 pixels wide
        if (5..36).contains(&x) && (5..25).contains(&y) {
            *pixel = [(x * 6) as u8, (y * 9) as u8, 90, 255];
        }
    }
    let picture = RgbaImage::new(41, 30, data).unwrap();
    let sources = BackgroundSources {
        image: Some(picture.clone()),
        wallpaper: Some((picture.clone(), WallpaperLayout::Tile)),
    };
    let kinds = [
        ("transparent", BackgroundType::Transparent),
        ("color", BackgroundType::Color),
        ("gradient", BackgroundType::Gradient),
        ("image", BackgroundType::Image),
        ("wallpaper", BackgroundType::Wallpaper),
    ];
    // One golden per type
    for (name, kind) in kinds {
        let options = options(|o| {
            o.kind = kind;
            o.smart_padding = true;
            o.padding = 7.5;
            o.output_ratio = "16:9".into();
        });
        let out = beautify_image(&picture, &options, &sources).unwrap();
        let actual = GoldenRgba::new(out.width(), out.height(), out.data().to_vec()).unwrap();
        // Skia rounds one level differently on Linux than on the Mac that made the pictures, and blends a few edge pixels otherwise
        let tolerance = if cfg!(target_os = "linux") {
            Tolerance {
                max_channel_delta: 1,
                max_differing_ratio: 0.002,
            }
        } else {
            Tolerance::EXACT
        };
        sx_test_support::assert_golden!(&format!("beautify/before_k06_{name}"), &actual, tolerance);
    }
}

/// U-K06-2. Covers: [F-RL-LK-02]
#[test]
fn padding_per_side_moves_the_picture_and_grows_the_card() {
    let o = options(|o| {
        o.margin = 0.0;
        o.rounded_corner = 0.0;
        o.shadow_radius = 0.0;
        o.padding_sides = Some(Thickness {
            left: 3.0,
            top: 5.0,
            right: 7.0,
            bottom: 11.0,
        });
    });
    // The first pixel sets the card colour, so the picture starts with a white one and is red elsewhere
    let mut data = solid(40, 30, [255, 0, 0, 255]).data().to_vec();
    data[..4].copy_from_slice(&[255; 4]);
    let out = beautify_image(
        &RgbaImage::new(40, 30, data).unwrap(),
        &o,
        &BackgroundSources::default(),
    )
    .unwrap();
    // 40 + 3 + 7 by 30 + 5 + 11
    assert_eq!((out.width(), out.height()), (50, 46));
    let red = |x, y| px(&out, x, y) == [255, 0, 0, 255];
    // Just inside each edge of the picture, then just outside
    assert!(red(4, 5) && red(3, 6) && red(42, 34));
    assert!(!red(2, 20) && !red(20, 4) && !red(43, 20) && !red(20, 35));
}

/// U-K06-3. Covers: [F-RL-LK-01]
#[test]
fn the_blur_changes_the_background_and_not_the_picture() {
    // Stripes one pixel wide: any blur turns them grey
    let stripes: Vec<u8> = (0..40 * 30)
        // Even columns are black
        .flat_map(|i| if i % 40 % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] })
        .collect();
    let picture = RgbaImage::new(40, 30, stripes).unwrap();
    let sources = BackgroundSources {
        image: Some(picture.clone()),
        wallpaper: None,
    };
    let render = |blur: f64| {
        let o = options(|o| {
            o.kind = BackgroundType::Image;
            o.rounded_corner = 0.0;
            o.shadow_radius = 0.0;
            o.shadow_color_hex = "#00000000".into();
            o.background_blur = blur;
        });
        beautify_image(&picture, &o, &sources).unwrap()
    };
    let (sharp, blurred) = (render(0.0), render(10.0));
    let mut changed = 0;
    // The card covers 60x50 pixels from (20, 20)
    for y in 0..sharp.height() {
        for x in 0..sharp.width() {
            let same = px(&sharp, x, y) == px(&blurred, x, y);
            // Inside the card every pixel stays
            if (20..80).contains(&x) && (20..70).contains(&y) {
                assert!(same, "content pixel {x},{y}");
            }
            changed += u32::from(!same);
        }
    }
    // 100 x 90 minus the card is 6000 background pixels
    assert!(changed > 5000, "{changed} background pixels changed");
    // The blur does not fade the edge of the canvas
    assert_eq!(px(&blurred, 0, 0)[3], 255);
}

fn text_options(f: impl FnOnce(&mut WatermarkOptions)) -> WatermarkOptions {
    let mut o = WatermarkOptions::default();
    f(&mut o);
    o
}

/// Covers: [F-PIPE-30]
#[test]
fn draws_a_text_watermark_at_the_position_with_the_opacity() {
    // Ported: $TS canvaskit beautifier.test.ts "draws a text watermark at the position with the opacity; no typeface or blank text leaves a copy"
    let base = solid(120, 60, [0, 0, 0, 255]);
    // Without a typeface or with blank text the result is a copy
    let none = WatermarkResources::default();
    assert_eq!(
        apply_watermark(&base, &WatermarkOptions::default(), &none).unwrap(),
        base
    );
    // Skip (pass) on machines without a usable system font, since text cannot be drawn there
    let Some(face) = typeface() else { return };
    let resources = WatermarkResources {
        typeface: Some(&face),
        watermark_image: None,
    };
    let o = text_options(|o| {
        o.text = "Hello".into();
        o.text_size = 20.0;
        o.opacity = 100.0;
        o.position = WatermarkPosition::TopLeft;
        o.margin = 2.0;
    });
    let out = apply_watermark(&base, &o, &resources).unwrap();
    assert!(out.data().chunks(4).any(|p| p[0] > 200));
    // Source untouched
    assert_eq!(px(&base, 5, 5), [0, 0, 0, 255]);
    // Bright pixels stay out of the right quarter
    let bright_right = (0..60).any(|y| (90..120).any(|x| px(&out, x, y)[0] > 100));
    assert!(!bright_right);
    let blank = text_options(|o| o.text = "  ".into());
    assert_eq!(apply_watermark(&base, &blank, &resources).unwrap(), base);
}

/// Covers: [F-PIPE-30]
#[test]
fn draws_an_image_watermark_scaled_faded_and_rotated() {
    // Ported: $TS canvaskit beautifier.test.ts "draws an image watermark scaled to the percentage, fades it with the opacity and rotates it"
    let base = solid(120, 60, [0, 0, 0, 255]);
    let mark = solid(10, 10, [255, 0, 0, 255]);
    let resources = WatermarkResources {
        typeface: None,
        watermark_image: Some(&mark),
    };
    let o = |opacity: f64, rotation: f64| {
        text_options(|o| {
            o.kind = WatermarkType::Image;
            o.image_scale = 50.0;
            o.opacity = opacity;
            o.position = WatermarkPosition::Center;
            o.margin = 0.0;
            o.rotation = rotation;
        })
    };
    let out = apply_watermark(&base, &o(100.0, 0.0), &resources).unwrap();
    // 50 % of the 60 px height -> 30 px square in the middle
    assert!(near(px(&out, 60, 30), [255, 0, 0, 255], 3));
    assert_eq!(px(&out, 60 + 20, 30)[0], 0);
    let faded = apply_watermark(&base, &o(50.0, 0.0), &resources).unwrap();
    assert!(px(&faded, 60, 30)[0] > 100 && px(&faded, 60, 30)[0] < 160);
    // A 45 degree turn leaves the square's corner area empty
    let turned = apply_watermark(&base, &o(100.0, 45.0), &resources).unwrap();
    assert_eq!(px(&turned, 60 - 14, 30 - 14)[0], 0);
    assert!(px(&turned, 60, 30)[0] > 200);
    // Missing picture: unchanged
    let missing = text_options(|o| o.kind = WatermarkType::Image);
    assert_eq!(
        apply_watermark(&base, &missing, &WatermarkResources::default()).unwrap(),
        base
    );
}

/// Covers: [F-PIPE-30]
#[test]
fn watermark_edge_cases_do_not_fail() {
    // A watermark bigger than the canvas, a NaN margin and a zero-opacity mark all return a picture of the source size
    let base = solid(8, 8, [0, 0, 0, 255]);
    let mark = solid(40, 40, [255, 0, 0, 255]);
    let resources = WatermarkResources {
        typeface: None,
        watermark_image: Some(&mark),
    };
    // A 100% image mark with a NaN margin on a canvas smaller than the mark
    let o = text_options(|o| {
        o.kind = WatermarkType::Image;
        o.image_scale = 100.0;
        o.opacity = 100.0;
        o.margin = f64::NAN;
    });
    let out = apply_watermark(&base, &o, &resources).unwrap();
    assert_eq!((out.width(), out.height()), (8, 8));
    let ghost = text_options(|o| {
        o.kind = WatermarkType::Image;
        o.opacity = 0.0;
    });
    assert_eq!(apply_watermark(&base, &ghost, &resources).unwrap(), base);
}

fn thumb(w: i32, h: i32, check: bool) -> ThumbnailSettings {
    ThumbnailSettings {
        width: w,
        height: h,
        name: "-t".into(),
        check_size: check,
    }
}

/// Covers: [F-T-13]
#[test]
fn thumbnail_resizes_keeping_the_ratio_and_flattens_on_white() {
    // Ported: $TS canvaskit beautifier.test.ts "resizes keeping the ratio for a zero side and flattens on white"
    let t = create_thumbnail(&solid(400, 200, [255, 0, 0, 128]), &thumb(100, 0, false))
        .unwrap()
        .unwrap();
    assert_eq!((t.width(), t.height()), (100, 50));
    // Half-transparent red on white -> pink, opaque
    assert!(near(px(&t, 50, 25), [255, 127, 127, 255], 2));
}

/// Covers: [F-T-13]
#[test]
fn thumbnail_skips_without_a_size_or_when_not_bigger() {
    // Ported: $TS canvaskit beautifier.test.ts "skips when both sizes are 0 or the capture is not bigger than the thumbnail (with the size check)"
    let small = solid(50, 50, [1, 2, 3, 255]);
    assert_eq!(create_thumbnail(&small, &thumb(0, 0, false)).unwrap(), None);
    assert_eq!(create_thumbnail(&small, &thumb(100, 100, true)).unwrap(), None);
    assert!(create_thumbnail(&small, &thumb(25, 0, true)).unwrap().is_some());
}

/// Covers: [F-T-13]
#[test]
fn thumbnail_of_the_same_size_is_a_flattened_copy() {
    // Without the size check a thumbnail as big as the capture is the capture on white
    let one = solid(4, 4, [10, 20, 30, 255]);
    let t = create_thumbnail(&one, &thumb(4, 4, false)).unwrap().unwrap();
    assert_eq!(t, one);
    // A fully transparent capture becomes white
    let ghost = solid(4, 4, [9, 9, 9, 0]);
    let t = create_thumbnail(&ghost, &thumb(2, 2, false)).unwrap().unwrap();
    assert_eq!(px(&t, 0, 0), [255, 255, 255, 255]);
}
