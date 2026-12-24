//! The numbers of the export dialog (plan v8 U-41, U-42).

use sx_studio_model::{EncodingMode, ExportPrefs, GifSize, Resolution, is_side, smaller_gif};

/// U-U41-2: a typed side is even and between 2 and 8192. Covers: [F-RL-EX-02]
#[test]
fn a_typed_side_is_even_and_in_range() {
    // Side, whether it can be used
    for (side, good) in [
        (0, false),
        (1, false),
        (2, true),
        (1919, false),
        (1920, true),
        (8192, true),
        (8194, false),
    ] {
        assert_eq!(is_side(side), good, "{side}");
    }
}

/// U-U41-3: size = (bits of the picture + bits of the sound) x seconds / 8. Balanced Full HD has 0.8 x 8 Mbit/s, the sound 192 kbit/s.
/// Covers: [F-RL-EX-04]
#[test]
fn the_estimate_is_rate_times_time() {
    let prefs = ExportPrefs::default();
    let size = (1920, 1080);
    assert_eq!(prefs.video_rate(size), 6_400_000.0);
    assert_eq!(prefs.estimate(size, 10_000, false), 8_000_000);
    assert_eq!(prefs.estimate(size, 10_000, true), 8_240_000);
    let with = |mode, resolution, fps| ExportPrefs {
        mode,
        resolution,
        fps,
        ..prefs
    };
    // Quality, size and pictures per second, and the rate
    for (prefs, size, rate) in [
        (with(EncodingMode::Fast, Resolution::Fhd, 30), size, 4e6),
        (with(EncodingMode::Fast, Resolution::Fhd, 30), (640, 360), 2.5e6),
        (
            with(EncodingMode::Balanced, Resolution::Uhd, 30),
            (3840, 2160),
            28e6,
        ),
        (
            with(EncodingMode::Balanced, Resolution::Original, 30),
            size,
            9.6e6,
        ),
        // 6.4 x sqrt(2)
        (
            with(EncodingMode::Balanced, Resolution::Fhd, 60),
            size,
            9_050_967.0,
        ),
        // 1920 x 1080 x 30 x 0.3
        (
            with(EncodingMode::Quality, Resolution::Fhd, 30),
            size,
            18_662_400.0,
        ),
    ] {
        assert_eq!(prefs.video_rate(size), rate, "{prefs:?}");
    }
}

/// The choices are kept; what is not offered gets its default. Covers: [F-RL-EX-02]
#[test]
fn stored_choices_are_read_again() {
    // Choices that differ from the defaults
    let prefs = ExportPrefs {
        fps: 60,
        gif_size: GifSize::Large,
        run_tasks: false,
        ..ExportPrefs::default()
    };
    assert_eq!(ExportPrefs::from_json(&prefs.to_json()), prefs);
    let odd = r#"{"fps": 31, "gifFps": 99, "custom": [1919, 1080], "mode": "slow", "captions": true}"#;
    assert_eq!(
        ExportPrefs::from_json(odd),
        ExportPrefs {
            captions: true,
            ..ExportPrefs::default()
        }
    );
    assert_eq!(ExportPrefs::from_json("no JSON"), ExportPrefs::default());
}

/// A GIF has at most 720 or 1080 lines and is never made larger. Covers: [F-RL-EX-03]
#[test]
fn a_gif_is_only_made_smaller() {
    // Name, size of the canvas, longer side
    for (size, canvas, longest) in [
        (GifSize::Medium, (1920, 1080), 1280),
        (GifSize::Large, (1920, 1080), 1920),
        (GifSize::Large, (3840, 2160), 1920),
        (GifSize::Medium, (640, 360), 640),
        // Upright: the height is the longer side
        (GifSize::Medium, (1080, 1920), 720),
        (GifSize::Original, (3840, 2160), 3840),
    ] {
        assert_eq!(size.longest(canvas), longest, "{size:?} {canvas:?}");
    }
}

/// The steps to a tenth of the bytes: by the root of what is missing, at most 0.85 at once and never below 320 pixels.
/// Covers: [F-RL-EX-03]
#[test]
fn a_gif_shrinks_in_measured_steps() {
    // 0.9 x sqrt(1/4) = 0.45
    assert_eq!(smaller_gif((1000, 500), 400, 100), Some((450, 225)));
    assert_eq!(smaller_gif((1000, 500), 101, 100), Some((850, 425)));
    assert_eq!(smaller_gif((400, 200), 10_000, 100), Some((320, 160)));
    // Small enough in bytes, or in pixels
    assert_eq!(smaller_gif((1000, 500), 100, 100), None);
    assert_eq!(smaller_gif((320, 160), 10_000, 100), None);
}

/// U-U41-2: the other side of a typed size follows the canvas and is even; the typed one stays, so that a wrong one can be told.
/// Covers: [F-RL-EX-02]
#[test]
fn the_other_side_follows_the_canvas() {
    assert_eq!(sx_studio_model::typed_size(0, 1000, (1280, 720)), (1000, 562));
    assert_eq!(sx_studio_model::typed_size(1, 1080, (1280, 720)), (1920, 1080));
    let mut prefs = ExportPrefs {
        resolution: Resolution::Custom,
        custom: sx_studio_model::typed_size(0, 1919, (1280, 720)),
        ..ExportPrefs::default()
    };
    assert_eq!(prefs.custom, (1919, 1080));
    assert!(!prefs.is_valid());
    // The typed size is not used by the other choices
    prefs.resolution = Resolution::Fhd;
    assert!(prefs.is_valid());
}
