//! The scene core: layout and pixels of one frame (plan v8 K-07).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]

use sx_beautify::BackgroundSources;
use sx_geometry::{Image as ImageSpace, Rect};
use sx_raster::{Paint, RasterError, RgbaImage, Surface};
use sx_studio_model::{Crop, FrameLook, Moment, Padding};
use sx_studio_scene::{Layer, SceneLayout, SceneRenderer, Shot, canvas_size};
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance};

/// A picture whose quarters are red, green, blue and white with a black frame, so any wrong crop or place shows.
fn source() -> RgbaImage {
    let (width, height) = (160_u32, 90_u32);
    let mut data = Vec::new();
    // Row by row
    for y in 0..height {
        for x in 0..width {
            let edge = x < 4 || y < 4 || x >= width - 4 || y >= height - 4;
            // The frame first, then the quarters
            data.extend(match (edge, x < width / 2, y < height / 2) {
                (true, ..) => [0, 0, 0, 255],
                (_, true, true) => [255, 0, 0, 255],
                (_, false, true) => [0, 255, 0, 255],
                (_, true, false) => [0, 0, 255, 255],
                (_, false, false) => [255, 255, 255, 255],
            });
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

fn look(aspect: &str, padding: Padding) -> FrameLook {
    FrameLook {
        aspect_ratio: aspect.into(),
        padding,
        ..FrameLook::default()
    }
}

fn render(look: &FrameLook, longest: u32) -> RgbaImage {
    let source = source();
    let size = canvas_size(look, (source.width(), source.height()), Some(longest));
    SceneRenderer::new(
        look,
        &BackgroundSources::default(),
        (source.width(), source.height()),
        size,
    )
    .unwrap()
    .render(&source, &Shot::default(), &[])
    .unwrap()
}

fn near(actual: Rect<ImageSpace>, expected: [f64; 4]) {
    let actual = [actual.x, actual.y, actual.width, actual.height];
    // One hundredth of a pixel
    assert!(
        actual.iter().zip(expected).all(|(a, e)| (a - e).abs() < 0.01),
        "{actual:?} is not {expected:?}"
    );
}

/// The numbers are worked out by hand from the rules: a padding of 100 takes 20 % of the canvas side.
/// Covers: [F-RL-LK-02]
#[test]
fn the_recording_sits_inside_the_padding() {
    let full = (1920, 1080);
    // 10 on each side: 2 % of 1920 and 1080
    let layout = SceneLayout::new(&look("16:9", Padding::all(10.0)), full, full);
    near(layout.content, [38.4, 21.6, 1843.2, 1036.8]);
    // 4 % of the shorter side
    assert!((layout.radius - 1036.8 * 0.04).abs() < 0.01);
    // Without padding the recording fills the canvas, and a filled canvas has no round corners
    let layout = SceneLayout::new(&look("16:9", Padding::default()), full, full);
    near(layout.content, [0.0, 0.0, 1920.0, 1080.0]);
    assert_eq!(layout.radius, 0.0);
    // On a tall canvas the width decides and the recording is centred
    let layout = SceneLayout::new(&look("9:16", Padding::default()), full, (1080, 1920));
    near(layout.content, [0.0, 656.25, 1080.0, 607.5]);
}

/// Free sides: left and right move the space, top and bottom move the recording inside the free height.
/// Covers: [F-RL-LK-02]
#[test]
fn sides_that_are_not_linked_move_the_recording() {
    let sides = Padding {
        top: 250.0,
        bottom: 0.0,
        left: 0.0,
        right: 50.0,
        linked: false,
    };
    // Top takes at most 20 % of 1080 and the right side 10 % of 1920: 1728 x 864 are free, the height decides
    let layout = SceneLayout::new(&look("16:9", sides), (1920, 1080), (1920, 1080));
    // Width 1536, in the middle of the free 1728; all the free height of 216 is above
    near(layout.content, [96.0, 216.0, 1536.0, 864.0]);
}

/// U-K07-2 and U-K07-3. Covers: [F-RL-LK-03][F-RL-LK-04]
#[test]
fn the_canvas_has_the_ratio_and_even_sides() {
    let size = |ratio: &str, longest| canvas_size(&look(ratio, Padding::default()), (1919, 1079), longest);
    assert_eq!(size("16:9", Some(1281)), (1280, 720));
    assert_eq!(size("9:16", Some(1920)), (1080, 1920));
    assert_eq!(size("4:5", Some(1001)), (800, 1000));
    // Without a length the longer side of the recording counts
    assert_eq!(size("native", None), (1918, 1078));
    // 1:30 is thinner than any video: the ratio of the recording is used
    assert_eq!(size("1:30", Some(1000)), size("native", Some(1000)));
    // The ratio of a cropped recording is the ratio of what is left
    let half = FrameLook {
        crop_region: Crop {
            width: 0.5,
            ..Crop::default()
        },
        ..FrameLook::default()
    };
    assert_eq!(canvas_size(&half, (1920, 1080), Some(1080)), (960, 1080));
}

/// U-K07-1. The pictures were looked at before they became goldens.
/// Covers: [F-RL-EX-01][F-RL-LK-01][F-RL-LK-02][F-RL-LK-03][F-RL-LK-04]
#[test]
fn frames_match_their_goldens() {
    let cropped = FrameLook {
        // The green quarter with a part of its frame
        crop_region: Crop {
            x: 0.5,
            y: 0.0,
            width: 0.5,
            height: 0.5,
        },
        ..look("native", Padding::all(50.0))
    };
    let blurred = FrameLook {
        background_blur: 8.0,
        wallpaper: "#FF8800".into(),
        ..look("4:5", Padding::all(30.0))
    };
    let cases = [
        ("native_full", look("native", Padding::default())),
        ("tall_with_padding", look("9:16", Padding::all(25.0))),
        ("crop_half", cropped),
        ("custom_ratio", blurred),
    ];
    // One golden each
    for (name, look) in cases {
        let out = render(&look, 320);
        let actual = GoldenRgba::new(out.width(), out.height(), out.data().to_vec()).unwrap();
        let tolerance = Tolerance {
            max_channel_delta: 1,
            max_differing_ratio: 0.0,
        };
        sx_test_support::assert_golden!(&format!("studio_scene/{name}"), &actual, tolerance);
    }
}

/// U-K07-4. Covers: [F-RL-EX-01]
#[test]
fn the_same_input_gives_the_same_bytes() {
    let look = look("9:16", Padding::all(25.0));
    assert_eq!(render(&look, 320), render(&look, 320));
}

/// A moment of a timeline without cuts.
fn at(ms: f64) -> Shot<'static> {
    let at = Moment {
        output_ms: ms,
        timeline_ms: ms,
        source_ms: ms,
    };
    Shot {
        at,
        ..Shot::default()
    }
}

/// A layer that covers the recording.
struct Cover;

impl Layer for Cover {
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, shot: &Shot<'_>) -> Result<(), RasterError> {
        // Only from the first second on
        if shot.at.timeline_ms < 1000.0 {
            return Ok(());
        }
        surface.draw_rect(layout.content, &Paint::default())
    }
}

/// Layers are drawn over the recording and know the time. Covers: [F-RL-EX-01]
#[test]
fn a_layer_draws_over_the_recording() {
    let look = look("native", Padding::all(50.0));
    let source = source();
    let renderer = SceneRenderer::new(&look, &BackgroundSources::default(), (160, 90), (320, 180)).unwrap();
    let plain = renderer.render(&source, &Shot::default(), &[]).unwrap();
    let layers: [&dyn Layer; 1] = [&Cover];
    assert_eq!(
        renderer.render(&source, &Shot::default(), &layers).unwrap(),
        plain
    );
    let covered = renderer.render(&source, &at(1000.0), &layers).unwrap();
    let pixel = |image: &RgbaImage, x: usize, y: usize| image.data()[(y * 320 + x) * 4..][..3].to_vec();
    assert_eq!(pixel(&covered, 100, 60), [0, 0, 0]);
    assert_eq!(pixel(&plain, 100, 60), [255, 0, 0]);
    // The background is not part of the recording
    assert_eq!(pixel(&covered, 2, 2), pixel(&plain, 2, 2));
}

/// Time of one preview frame; run by hand in a release build.
#[test]
#[ignore = "timing"]
fn timing_of_a_preview_frame() {
    let source = RgbaImage::new(1920, 1080, vec![128; 1920 * 1080 * 4]).unwrap();
    let small = RgbaImage::new(960, 540, vec![128; 960 * 540 * 4]).unwrap();
    let look = look("16:9", Padding::all(25.0));
    // The full picture, and the picture the decoder has already scaled
    for (name, frame) in [("1080p source", &source), ("960x540 source", &small)] {
        let size = (frame.width(), frame.height());
        let started = std::time::Instant::now();
        let renderer = SceneRenderer::new(&look, &BackgroundSources::default(), size, (960, 540)).unwrap();
        let prepared = started.elapsed();
        let started = std::time::Instant::now();
        // Enough frames for a stable mean
        for _ in 0..60 {
            renderer.render(frame, &Shot::default(), &[]).unwrap();
        }
        let mean = started.elapsed().as_secs_f64() * 1000.0 / 60.0;
        println!(
            "{name}: prepare {:.1} ms, {mean:.2} ms per frame",
            prepared.as_secs_f64() * 1000.0
        );
    }
}

/// The colour of one pixel.
fn pixel(picture: &RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let at = (y * picture.width() + x) as usize * 4;
    [picture.data()[at], picture.data()[at + 1], picture.data()[at + 2]]
}

/// 90 degrees go from left to right, and a third colour is in the middle. Covers: [F-RL-LK-01]
#[test]
fn a_gradient_has_its_angle_and_all_its_colors() {
    let wide = FrameLook {
        wallpaper: "linear-gradient(90deg, #000000, #FF0000, #FFFFFF)".into(),
        // The shadow of the recording reaches the lower edge and would darken the colours there
        shadow_intensity: 0.0,
        ..look("16:9", Padding::all(50.0))
    };
    let out = render(&wide, 320);
    let (right, middle, low) = (out.width() - 1, out.width() / 2, out.height() - 1);
    // Black, red and white, the same above and below
    for y in [0, low] {
        assert!(
            pixel(&out, 0, y).iter().all(|part| *part < 6),
            "{:?}",
            pixel(&out, 0, y)
        );
        assert!(pixel(&out, right, y).iter().all(|part| *part > 249));
        let [red, green, blue] = pixel(&out, middle, y);
        assert!(red > 249 && green < 6 && blue < 6, "{red} {green} {blue}");
    }
}

/// The picture of a video fills the canvas behind the recording in every frame. Covers: [F-RL-LK-01]
#[test]
fn a_video_moves_behind_the_recording() {
    let behind = FrameLook {
        wallpaper: "/sea.mp4".into(),
        ..look("16:9", Padding::all(50.0))
    };
    let source = source();
    let size = canvas_size(&behind, (160, 90), Some(320));
    let renderer = SceneRenderer::new(&behind, &BackgroundSources::default(), (160, 90), size).unwrap();
    let plain = |color: [u8; 4]| RgbaImage::new(16, 9, color.repeat(16 * 9)).unwrap();
    let corner = |backdrop: Option<&RgbaImage>| {
        let shot = Shot {
            backdrop,
            ..Shot::default()
        };
        pixel(&renderer.render(&source, &shot, &[]).unwrap(), 0, 0)
    };
    assert_eq!(corner(Some(&plain([200, 10, 10, 255]))), [200, 10, 10]);
    assert_eq!(corner(Some(&plain([10, 10, 200, 255]))), [10, 10, 200]);
    // A video that cannot be read
    assert_eq!(corner(None), [0, 0, 0]);
}
