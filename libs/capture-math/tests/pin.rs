//! The pin-to-screen rules (options clamps, window sizes, input commands, placement), ported from
//! `$TS packages/core/test/pin/pin-state.test.ts`: every case keeps its values and its ids.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_capture_math::pin::{
    PinCommand, PinMods, PinPoint, PinRect, PinSettings, PinSize, PinState, Placement, Rgba,
    change_pin_opacity, change_pin_scale, initial_pin_state, is_pin_toolbar_visible, pin_color_hex,
    pin_initial_position, pin_keep_center_position, pin_key_command, pin_settings_to_options,
    pin_wheel_command, pin_window_opacity, pin_window_size, read_pin_color, read_pin_size, reset_pin,
    resolve_pin_settings, toggle_pin_minimized,
};
use sx_sharex_json::{Value, read_json};

/// Parses a settings fragment.
fn json(text: &str) -> Value {
    read_json(text).unwrap()
}

/// The settings of the `$TS` fixture: the defaults with a 2 px border and a shadow.
fn settings() -> PinSettings {
    resolve_pin_settings(Some(&json(r#"{"Border":true,"BorderSize":2,"Shadow":true}"#)))
}

const NONE: PinMods = PinMods {
    ctrl: false,
    shift: false,
    alt: false,
    meta: false,
};

const CTRL: PinMods = PinMods { ctrl: true, ..NONE };

const SHIFT: PinMods = PinMods { shift: true, ..NONE };

const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

fn size(width: i64, height: i64) -> PinSize {
    PinSize { width, height }
}

/// Covers: [F-PIN-03] clamps every value to the original's range and falls back for unreadable ones
#[test]
fn clamps_every_value_to_the_originals_range_and_falls_back_for_unreadable_ones() {
    // Wild stored values and a placement that does not exist
    let wild = resolve_pin_settings(Some(&json(
        r#"{"InitialScale":9000,"ScaleStep":0,"InitialOpacity":1,"OpacityStep":500,"PlacementOffset":-4,"BorderSize":99,"Placement":"Nowhere"}"#,
    )));
    assert_eq!(
        (
            wild.initial_scale,
            wild.scale_step,
            wild.initial_opacity,
            wild.opacity_step,
            wild.placement_offset,
            wild.border_size,
            wild.placement,
        ),
        (500, 1, 10, 90, 0, 30, Placement::BottomRight)
    );
    // Defaults: white background, cornflower blue border, 100 x 100 minimized preview
    let s = settings();
    assert_eq!(
        s.background_color,
        Rgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255
        }
    );
    assert_eq!(
        s.border_color,
        Rgba {
            r: 100,
            g: 149,
            b: 237,
            a: 255
        }
    );
    assert_eq!(s.minimize_size, size(100, 100));
    // No stored object at all is the defaults too
    assert_eq!(resolve_pin_settings(None).initial_scale, 100);
}

/// Covers: [F-PIN-03] reads colours and sizes in the forms the files can hold
#[test]
fn reads_colours_and_sizes_in_the_forms_the_files_can_hold() {
    // Hex with alpha, hex without, channel objects in both letter cases, a type that is neither
    assert_eq!(
        read_pin_color(Some(&json(r##""#80FF0000""##)), BLACK),
        Rgba {
            r: 255,
            g: 0,
            b: 0,
            a: 128
        }
    );
    assert_eq!(
        read_pin_color(Some(&json(r#""00FF00""#)), BLACK),
        Rgba {
            r: 0,
            g: 255,
            b: 0,
            a: 255
        }
    );
    assert_eq!(
        read_pin_color(Some(&json(r#"{"R":1,"G":2,"B":3,"A":4}"#)), BLACK),
        Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 4
        }
    );
    assert_eq!(
        read_pin_color(
            Some(&json(r#"{"r":1,"g":2}"#)),
            Rgba {
                r: 9,
                g: 9,
                b: 9,
                a: 9
            }
        ),
        Rgba {
            r: 1,
            g: 2,
            b: 9,
            a: 9
        }
    );
    let nine = Rgba {
        r: 9,
        g: 9,
        b: 9,
        a: 9,
    };
    assert_eq!(read_pin_color(Some(&json("42")), nine), nine);
    assert_eq!(read_pin_color(None, nine), nine);
    // .NET size text, the object form and junk
    assert_eq!(
        read_pin_size(Some(&json(r#"{"Width":40,"Height":30}"#))),
        size(40, 30)
    );
    assert_eq!(read_pin_size(Some(&json(r#""64, 48""#))), size(64, 48));
    assert_eq!(read_pin_size(Some(&json(r#""junk""#))), size(100, 100));
}

/// Covers: [F-PIN-03] round-trips through the stored object and keeps unknown keys
#[test]
fn round_trips_through_the_stored_object_and_keeps_unknown_keys() {
    // Change a few values, write back, resolve again
    let changed = PinSettings {
        initial_scale: 150,
        border: false,
        background_color: Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 255,
        },
        minimize_size: size(70, 60),
        ..settings()
    };
    let stored = pin_settings_to_options(&changed, &json(r#"{"Future":1}"#));
    assert_eq!(
        stored.as_object().unwrap().get("Future").unwrap().as_f64(),
        Some(1.0)
    );
    assert_eq!(resolve_pin_settings(Some(&stored)), changed);
    assert_eq!(
        pin_color_hex(Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 255
        }),
        "#FF010203"
    );
}

/// Covers: [F-PIN-03][F-PIN-04] sizes the window as the picture times the scale plus border and shadow, or the minimized preview
#[test]
fn sizes_the_window_as_the_picture_times_the_scale_plus_border_and_shadow() {
    let s = settings();
    // 200 x 100 picture at 50 % is 100 x 50 plus 2 x 2 border plus 2 x 10 shadow
    let state = PinState {
        scale: 50,
        ..initial_pin_state(&s)
    };
    assert_eq!(pin_window_size(&state, size(200, 100), &s), size(124, 74));
    // Minimized: the 100 x 100 preview plus the frame
    assert_eq!(
        pin_window_size(&toggle_pin_minimized(&state), size(200, 100), &s),
        size(124, 124)
    );
    // A tiny picture still shows at least 1 px
    let bare = PinSettings {
        border: false,
        shadow: false,
        ..s
    };
    let tiny = PinState { scale: 20, ..state };
    assert_eq!(pin_window_size(&tiny, size(1, 1), &bare), size(1, 1));
}

/// Covers: [F-PIN-03][F-PIN-04] changes scale and opacity within the limits; minimized windows ignore changes; reset goes to 100 %
#[test]
fn changes_scale_and_opacity_within_the_limits_and_resets_to_100() {
    let state = initial_pin_state(&settings());
    assert_eq!(
        (
            change_pin_scale(&state, 9999).scale,
            change_pin_scale(&state, -9999).scale,
            change_pin_opacity(&state, -999).opacity
        ),
        (500, 20, 10)
    );
    // A minimized window ignores both changes
    let minimized = toggle_pin_minimized(&state);
    assert_eq!(change_pin_scale(&minimized, 50), minimized);
    assert_eq!(change_pin_opacity(&minimized, -50), minimized);
    assert_eq!(
        reset_pin(&PinState {
            scale: 300,
            opacity: 30,
            minimized: false
        }),
        PinState {
            scale: 100,
            opacity: 100,
            minimized: false
        }
    );
    // Minimized windows are fully opaque
    assert!(
        (pin_window_opacity(&PinState {
            scale: 100,
            opacity: 40,
            minimized: false
        }) - 0.4)
            .abs()
            < 1e-9
    );
    assert!(
        (pin_window_opacity(&PinState {
            scale: 100,
            opacity: 40,
            minimized: true
        }) - 1.0)
            .abs()
            < 1e-9
    );
}

/// Covers: [F-PIN-03][F-PIN-04] wheel scales, Ctrl+wheel changes opacity, other modifiers and minimized windows do nothing
#[test]
fn wheel_scales_ctrl_wheel_changes_opacity_and_other_cases_do_nothing() {
    // One step each way with the default steps of 10
    let s = settings();
    let state = initial_pin_state(&s);
    assert_eq!(
        pin_wheel_command(-1.0, NONE, &state, &s),
        Some(PinCommand::State(PinState { scale: 90, ..state }))
    );
    let half = PinState { opacity: 50, ..state };
    assert_eq!(
        pin_wheel_command(1.0, CTRL, &half, &s),
        Some(PinCommand::State(PinState { opacity: 60, ..state }))
    );
    assert_eq!(pin_wheel_command(1.0, SHIFT, &state, &s), None);
    assert_eq!(pin_wheel_command(0.0, NONE, &state, &s), None);
    assert_eq!(
        pin_wheel_command(1.0, NONE, &toggle_pin_minimized(&state), &s),
        None
    );
}

/// Covers: [F-PIN-03][F-PIN-04] keys: arrows move 1 px or 10 with Shift, Ctrl+C copies, plus / minus zoom, Ctrl+plus changes opacity
#[test]
fn keys_move_copy_zoom_and_close() {
    let s = settings();
    let state = initial_pin_state(&s);
    assert_eq!(
        pin_key_command("ArrowLeft", NONE, &state, &s),
        Some(PinCommand::Move { dx: -1, dy: 0 })
    );
    assert_eq!(
        pin_key_command("ArrowDown", SHIFT, &state, &s),
        Some(PinCommand::Move { dx: 0, dy: 10 })
    );
    assert_eq!(pin_key_command("c", CTRL, &state, &s), Some(PinCommand::Copy));
    assert_eq!(
        pin_key_command("+", NONE, &state, &s),
        Some(PinCommand::State(PinState { scale: 110, ..state }))
    );
    assert_eq!(
        pin_key_command("-", CTRL, &state, &s),
        Some(PinCommand::State(PinState { opacity: 90, ..state }))
    );
    assert_eq!(
        pin_key_command("+", NONE, &toggle_pin_minimized(&state), &s),
        None
    );
    assert_eq!(pin_key_command("x", NONE, &state, &s), None);
    // Escape closes the pin
    assert_eq!(
        pin_key_command("Escape", NONE, &state, &s),
        Some(PinCommand::Close)
    );
}

/// Covers: [F-PIN-03][F-PIN-04] places the window at the requested location minus the frame, else the placement on the work area
#[test]
fn places_the_window_and_keeps_the_centre_when_resizing() {
    let s = settings();
    // Bottom-right with the 10 px offset on a 1000 x 800 work area that starts at (100, 50)
    let area = PinRect {
        x: 100,
        y: 50,
        width: 1000,
        height: 800,
    };
    assert_eq!(
        pin_initial_position(None, &s, area, size(200, 100)),
        PinPoint {
            x: 100 + 1000 - 200 - 10,
            y: 50 + 800 - 100 - 10
        }
    );
    // Requested (300, 400): the picture lands there, so the window starts border + shadow earlier (2 + 10)
    assert_eq!(
        pin_initial_position(Some(PinPoint { x: 300, y: 400 }), &s, area, size(200, 100)),
        PinPoint { x: 288, y: 388 }
    );
    assert_eq!(
        pin_keep_center_position(PinPoint { x: 100, y: 100 }, size(200, 100), size(300, 150)),
        PinPoint { x: 50, y: 75 }
    );
    // The toolbar needs the pointer inside a window of at least 155 x 55
    assert!(is_pin_toolbar_visible(true, size(155, 55)));
    assert!(!is_pin_toolbar_visible(true, size(154, 80)));
    assert!(!is_pin_toolbar_visible(false, size(400, 400)));
}

/// Covers: [F-PIN-04] a centred placement rounds the half pixel to even like the original
#[test]
fn a_centred_placement_rounds_half_to_even() {
    let s = PinSettings {
        placement: Placement::MiddleCenter,
        ..settings()
    };
    let area = PinRect {
        x: 0,
        y: 0,
        width: 101,
        height: 101,
    };
    // (101 - 100) / 2 = 0.5 rounds to 0, (101 - 99) / 2 = 1 stays
    assert_eq!(
        pin_initial_position(None, &s, area, size(100, 99)),
        PinPoint { x: 0, y: 1 }
    );
}
