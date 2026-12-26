//! Annotations over the recording (plan v8 U-16).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr)]

use std::collections::HashMap;
use sx_annotations::TypefaceResolver;
use sx_beautify::BackgroundSources;
use sx_raster::{RgbaImage, Typeface};
use sx_studio_model::{
    Annotation, AnnotationKind, ArrowDirection, CaptionStyle, CaptionWord, Editor, Figure, FrameLook, Moment,
    Padding, Point, Size,
};
use sx_studio_scene::{AnnotationLayer, CaptionLayer, SceneRenderer, Shot};
use sx_test_support::images::{Rgba as GoldenRgba, Tolerance};

/// The installed font of the usual name.
struct Fonts;

impl TypefaceResolver for Fonts {
    fn resolve(&self, _family: &str, bold: bool, italic: bool) -> Option<Typeface> {
        Typeface::from_system("", bold, italic)
    }
}

/// An annotation from 1 to 2 s with its upper left corner at a place in percent.
fn item(kind: AnnotationKind, (x, y): (f64, f64), (width, height): (f64, f64)) -> Annotation {
    Annotation {
        id: "a".into(),
        start_ms: 1000,
        end_ms: 2000,
        kind,
        position: Point { x, y },
        size: Size { width, height },
        ..Annotation::default()
    }
}

/// Draws over a recording of 320 x 180 with a black and a white half and no space around it.
fn render(items: &[Annotation], ms: f64, padding: Padding) -> RgbaImage {
    let data = (0..180 * 320)
        .flat_map(|at| {
            // Stripes
            if at % 320 < 160 {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        })
        .collect();
    let recording = RgbaImage::new(320, 180, data).unwrap();
    // Red over green
    let picture = [[255, 0, 0, 255], [0, 128, 0, 255]].concat();
    let picture = RgbaImage::new(1, 2, picture).unwrap();
    let look = FrameLook {
        padding,
        shadow_intensity: 0.0,
        wallpaper: "#0000FF".into(),
        aspect_ratio: "16:9".into(),
        ..FrameLook::default()
    };
    let layer = AnnotationLayer::new(
        items,
        HashMap::from([("/p.png".into(), picture)]),
        Box::new(Fonts),
    );
    let at = Moment {
        timeline_ms: ms,
        ..Moment::default()
    };
    SceneRenderer::new(&look, &BackgroundSources::default(), (320, 180), (320, 180))
        .unwrap()
        .render(
            &recording,
            &Shot {
                at,
                ..Shot::default()
            },
            &[&layer],
        )
        .unwrap()
}

/// The box of all pixels that differ: left, top, right, bottom.
fn changed(one: &RgbaImage, other: &RgbaImage) -> Option<(usize, usize, usize, usize)> {
    let places = one
        .data()
        .chunks(4)
        .zip(other.data().chunks(4))
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(at, _)| (at % 320, at / 320));
    places.fold(None, |all, (x, y)| {
        let (left, top, right, bottom) = all.unwrap_or((x, y, x, y));
        Some((left.min(x), top.min(y), right.max(x), bottom.max(y)))
    })
}

/// U-U16-2 without the text. The pictures were looked at before they became goldens. Covers: [F-RL-TL-06]
#[test]
fn annotations_match_their_goldens() {
    let arrow = |arrow_direction| Annotation {
        figure_data: Some(Figure {
            arrow_direction,
            stroke_width: 24.0,
            ..Figure::default()
        }),
        ..item(AnnotationKind::Figure, (20.0, 20.0), (60.0, 60.0))
    };
    let image = Annotation {
        content: "/p.png".into(),
        ..item(AnnotationKind::Image, (30.0, 10.0), (40.0, 80.0))
    };
    let cases = [
        ("arrow_up_right", arrow(ArrowDirection::UpRight)),
        ("arrow_left", arrow(ArrowDirection::Left)),
        ("image", image),
        ("blur", item(AnnotationKind::Blur, (30.0, 25.0), (40.0, 50.0))),
    ];
    // One golden each
    for (name, item) in cases {
        let out = render(&[item], 1500.0, Padding::default());
        let actual = GoldenRgba::new(out.width(), out.height(), out.data().to_vec()).unwrap();
        let tolerance = Tolerance {
            max_channel_delta: 1,
            max_differing_ratio: 0.0,
        };
        sx_test_support::assert_golden!(&format!("studio_scene/annotation_{name}"), &actual, tolerance);
    }
}

/// U-U16-2, the text: its colour lies inside its box over the background; the letters depend on the fonts of the system.
/// Covers: [F-RL-TL-06]
#[test]
fn a_text_is_drawn_in_its_box() {
    // Nothing to draw with
    if Typeface::from_system("", true, false).is_none() {
        eprintln!("skipped: no font installed");
        return;
    }
    let mut text = Annotation {
        content: "Hello".into(),
        ..item(AnnotationKind::Text, (10.0, 10.0), (30.0, 30.0))
    };
    text.style.color = "#FF0000".into();
    text.style.font_size = 192.0;
    let plain = render(&[], 1500.0, Padding::default());
    let drawn = render(std::slice::from_ref(&text), 1500.0, Padding::default());
    let (left, top, right, bottom) = changed(&plain, &drawn).unwrap();
    // The box is 32..128 x 18..72, the text 32 px high
    assert!(left >= 31 && top >= 17 && right <= 128 && bottom <= 72);
    assert!((15..=40).contains(&(bottom - top)), "{} px high", bottom - top);
    let red = drawn.data().chunks(4).filter(|p| p[0] > 200 && p[1] < 60).count();
    assert!(red > 100, "{red} red pixels");
    // Its background fills the box
    text.style.background_color = "#00FF00".into();
    let filled = render(&[text], 1500.0, Padding::default());
    assert_eq!(changed(&plain, &filled), Some((32, 18, 127, 71)));
}

/// U-U16-3. Covers: [F-RL-TL-06]
#[test]
fn an_annotation_shows_from_its_start_until_before_its_end() {
    let items = [item(AnnotationKind::Figure, (20.0, 20.0), (60.0, 60.0))];
    let plain = render(&[], 0.0, Padding::default());
    // The end belongs to what follows
    for (ms, shown) in [(999.0, false), (1000.0, true), (1999.9, true), (2000.0, false)] {
        let out = render(&items, ms, Padding::default());
        assert_eq!(out != plain, shown, "{ms}");
    }
}

/// U-U16-4: an annotation may lie outside the recording, over the space around it; the one in front covers the other.
/// Covers: [F-RL-TL-06]
#[test]
fn an_annotation_can_reach_out_of_the_recording() {
    let mut front = Annotation {
        content: "/p.png".into(),
        z_index: 2,
        ..item(AnnotationKind::Image, (98.0, 40.0), (20.0, 40.0))
    };
    let padding = Padding::all(100.0);
    let plain = render(&[], 1500.0, padding);
    let out = render(std::slice::from_ref(&front), 1500.0, padding);
    // The recording is 192 x 108 at 64/36: percent 98 begins at 252.2, and the 20 % of 38.4 px hold a picture half as wide as its
    // 43.2 px of height
    let (left, top, right, bottom) = changed(&plain, &out).unwrap();
    assert!(
        (259..=262).contains(&left) && (280..=283).contains(&right),
        "{left}..{right}"
    );
    assert!(
        (78..=80).contains(&top) && (121..=123).contains(&bottom),
        "{top}..{bottom}"
    );
    let behind = Annotation {
        z_index: 1,
        ..item(AnnotationKind::Figure, (98.0, 40.0), (20.0, 40.0))
    };
    let pixel = |out: &RgbaImage| out.data()[(85 * 320 + 271) * 4..][..3].to_vec();
    assert_eq!(
        pixel(&render(&[front.clone(), behind.clone()], 1500.0, padding)),
        [255, 0, 0]
    );
    // Far outside it is not moved back in
    front.position.x = 300.0;
    assert_eq!(render(&[front], 1500.0, padding), plain);
}

/// The font of the repository, so that the letters are the same on every machine.
struct OwnFont;

impl TypefaceResolver for OwnFont {
    fn resolve(&self, _family: &str, _bold: bool, _italic: bool) -> Option<Typeface> {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../crates/ui-kit/assets/fonts/NotoSans.ttf"
        );
        Typeface::from_bytes(&std::fs::read(path).unwrap()).ok()
    }
}

/// U-U38-3: a caption of three words while the second one is spoken, in three styles. The pictures were looked at before they
/// became goldens. Covers: [F-RL-LK-13]
#[test]
fn captions_match_their_goldens() {
    // One golden each
    for (name, style) in [
        ("classic", CaptionStyle::Classic),
        ("reveal", CaptionStyle::Reveal),
        ("karaoke", CaptionStyle::Karaoke),
    ] {
        // The settings a style begins with, as the inspector stores them
        let mut stored = serde_json::to_value(Editor::default()).unwrap();
        let settings = stored["autoCaptionSettings"].as_object_mut().unwrap();
        settings.extend(style.settings());
        settings.insert("enabled".into(), true.into());
        settings.insert("fontSize".into(), 72.into());
        settings.insert("maxWidth".into(), 95.into());
        let mut editor = Editor::from_value(&stored);
        editor.add_caption(0, 3000, "one two three");
        // Heard words; without times of their own no word is marked
        let word = |text: &str, start_ms| CaptionWord {
            text: text.into(),
            start_ms,
            end_ms: start_ms + 1000,
            leading_space: true,
        };
        editor.captions[0].words = vec![word("one", 0), word("two", 1000), word("three", 2000)];
        let layer = CaptionLayer::new(
            &editor.shown_captions(),
            &editor.caption_settings,
            (640, 360),
            &OwnFont,
        );
        let grey = RgbaImage::new(640, 360, [90, 120, 150, 255].repeat(640 * 360)).unwrap();
        let look = FrameLook {
            padding: Padding::all(0.0),
            ..FrameLook::default()
        };
        let shot = Shot {
            at: Moment {
                timeline_ms: 1500.0,
                source_ms: 1500.0,
                output_ms: 1500.0,
            },
            ..Shot::default()
        };
        let out = SceneRenderer::new(&look, &BackgroundSources::default(), (640, 360), (640, 360))
            .unwrap()
            .render(&grey, &shot, &[&layer])
            .unwrap();
        let actual = GoldenRgba::new(out.width(), out.height(), out.data().to_vec()).unwrap();
        // The edges of the letters differ a little between systems
        let tolerance = Tolerance {
            max_channel_delta: 24,
            // The pictures are from a Mac; the font engine of Linux sets the letters up to a pixel apart
            max_differing_ratio: if cfg!(target_os = "linux") { 0.007 } else { 0.002 },
        };
        sx_test_support::assert_golden!(&format!("studio_scene/caption_{name}"), &actual, tolerance);
    }
}
