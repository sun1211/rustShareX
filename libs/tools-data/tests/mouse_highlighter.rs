//! Ported from `$TS packages/core/test/services/mouse-highlighter.test.ts` (the pure option and drawing cases).
use sx_color::Rgba;
use sx_tools_data::mouse_highlighter::*;

fn c(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

fn held(button: HighlightButton, x: f64, y: f64) -> MouseHighlight {
    MouseHighlight {
        button,
        x,
        y,
        started: 0.0,
        released: None,
        crosshairs: false,
    }
}

/// Covers: [F-T-27][FS-15-13][S-TOOL-25]
#[test]
fn stored_colours_parse_in_every_shape() {
    let fb = c(1, 2, 3, 4);
    assert_eq!(
        parse_stored_color(&StoredColor::Text("#A636A9E1".into()), fb),
        c(54, 169, 225, 166)
    );
    assert_eq!(
        parse_stored_color(&StoredColor::Text("#36A9E1".into()), fb),
        c(54, 169, 225, 255)
    );
    assert_eq!(
        parse_stored_color(&StoredColor::Text("Transparent".into()), fb).a,
        0
    );
    assert_eq!(
        parse_stored_color(
            &StoredColor::Channels {
                a: Some(10.0),
                r: Some(20.0),
                g: Some(30.0),
                b: Some(40.0)
            },
            fb
        ),
        c(20, 30, 40, 10)
    );
    assert_eq!(parse_stored_color(&StoredColor::Missing, fb), fb);
    assert_eq!(parse_stored_color(&StoredColor::Text("nonsense".into()), fb), fb);
    assert_eq!(
        parse_stored_color(
            &StoredColor::Channels {
                a: Some(1.0),
                r: None,
                g: None,
                b: None
            },
            fb
        ),
        fb
    );
    // Channels are rounded and clamped
    assert_eq!(
        parse_stored_color(
            &StoredColor::Channels {
                a: Some(300.0),
                r: Some(-4.0),
                g: Some(1.6),
                b: Some(0.0)
            },
            fb
        ),
        c(0, 2, 0, 255)
    );
}

/// Covers: [F-T-27][FS-15-13][S-TOOL-25]
#[test]
fn loaded_values_are_clamped_and_defaults_resolve() {
    // Out-of-range values clamp, missing ones default
    let o = HighlighterOptions {
        radius: 5000.0,
        fade_delay: -4.0,
        fade_duration: 99999.0,
        ripple_size: 1.0,
        ripple_intensity: f64::NAN,
        ripple_duration: 1.0,
        mode: "Weird".into(),
        ..HighlighterOptions::default()
    };
    let r = resolve_highlighter_options(&o);
    assert_eq!(
        (
            r.radius,
            r.fade_delay,
            r.fade_duration,
            r.ripple_size,
            r.ripple_intensity,
            r.ripple_duration
        ),
        (500.0, 0.0, 10000.0, 10.0, 0.7, 60.0)
    );
    assert_eq!(r.mode, HighlightMode::Ripple);
    assert_eq!(
        resolve_highlighter_options(&HighlighterOptions::default())
            .colors
            .primary,
        c(54, 169, 225, 166)
    );
    let off = HighlighterOptions {
        highlight_primary_clicks: false,
        show_primary_release_crosshairs: true,
        ..HighlighterOptions::default()
    };
    assert!(!resolve_highlighter_options(&off).crosshairs.primary);
}

/// Covers: [F-T-27][FS-15-13][S-TOOL-25]
#[test]
fn a_released_highlight_waits_then_fades() {
    // Before, during and after the fade
    let o = resolve_highlighter_options(&HighlighterOptions::default());
    let h = held(HighlightButton::Primary, 0.0, 0.0);
    let released = MouseHighlight {
        released: Some(1000.0),
        ..h.clone()
    };
    assert_eq!(fade_opacity(&h, &o, 5000.0), 1.0);
    let v: Vec<f64> = [1200.0, 1500.0, 1625.0, 1750.0, 2000.0]
        .iter()
        .map(|t| fade_opacity(&released, &o, *t))
        .collect();
    assert_eq!(v, [1.0, 1.0, 0.5, 0.0, 0.0]);
    let instant = resolve_highlighter_options(&HighlighterOptions {
        fade_duration: 0.0,
        ..HighlighterOptions::default()
    });
    assert_eq!(fade_opacity(&released, &instant, 1600.0), 0.0);
}

/// Covers: [F-T-27][FS-15-13][S-TOOL-25]
#[test]
fn circle_mode_draws_the_always_circle_and_one_circle_per_highlight() {
    let o = resolve_highlighter_options(&HighlighterOptions {
        mode: "Circle".into(),
        always_color: StoredColor::Text("#80FFFF00".into()),
        secondary_color: StoredColor::Text("Transparent".into()),
        ..HighlighterOptions::default()
    });
    let cmds = highlight_commands(
        &o,
        (5.0, 6.0),
        &[
            held(HighlightButton::Primary, 10.0, 20.0),
            held(HighlightButton::Secondary, 10.0, 20.0),
        ],
        100.0,
    );
    assert_eq!(
        cmds,
        vec![
            DrawCommand::Circle {
                x: 5.0,
                y: 6.0,
                radius: 20.0,
                fill: "rgba(255, 255, 0, 0.5019607843137255)".into()
            },
            DrawCommand::Circle {
                x: 10.0,
                y: 20.0,
                radius: 20.0,
                fill: "rgba(54, 169, 225, 0.6509803921568628)".into()
            },
        ]
    );
}

/// Covers: [F-T-27][FS-15-13][S-TOOL-25]
#[test]
fn ripple_mode_grows_a_ring_with_a_glow_and_crosshairs_draw_four_lines() {
    let o = resolve_highlighter_options(&HighlighterOptions::default());
    let ring = held(HighlightButton::Primary, 100.0, 100.0);
    let cmds = highlight_commands(&o, (0.0, 0.0), std::slice::from_ref(&ring), 250.0);
    assert!(matches!(&cmds[0], DrawCommand::Glow { radius, blur, .. } if *radius == 20.25 && *blur == 3.0));
    // The second command is the ring
    assert!(
        matches!(&cmds[1], DrawCommand::Ring { radius, width, .. } if *radius == 20.25 && (width - 2.1).abs() < 1e-9)
    );
    let cross = MouseHighlight {
        released: Some(0.0),
        crosshairs: true,
        ..ring
    };
    let lines = highlight_commands(&o, (0.0, 0.0), &[cross], 0.0);
    assert_eq!(lines.len(), 4);
    assert!(
        matches!(&lines[0], DrawCommand::Line { x1, x2, .. } if *x1 == 100.0 - 10.5 && (*x2 - (100.0 - 4.2)).abs() < 1e-9)
    );
}
