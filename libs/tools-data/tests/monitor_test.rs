//! Ported from `$TS packages/core/test/features/tools/monitor-test-model.test.ts`.
use sx_tools_data::monitor_test::*;

fn st(patch: impl FnOnce(&mut MonitorTestState)) -> MonitorTestState {
    let mut s = MonitorTestState::new();
    patch(&mut s);
    s
}

fn rect(x: f64, y: f64, w: f64, h: f64, fill: &str) -> PaintCommand {
    PaintCommand::Rect {
        x,
        y,
        width: w,
        height: h,
        fill: fill.to_owned(),
    }
}

/// Covers: [F-T-29]
#[test]
fn starts_on_white_grayscale_and_arrows_wrap() {
    // Initial state, then wrap-around
    let s = MonitorTestState::new();
    assert_eq!(
        (s.mode, s.gray, s.controls_visible, s.pattern_size, s.motion_speed),
        (MonitorTestMode::Grayscale, 255, true, 5, 500.0)
    );
    assert_eq!(step_mode(&s, -1).mode, MonitorTestMode::Motion);
    assert_eq!(step_mode(&step_mode(&s, 1), 1).mode, MonitorTestMode::Gradient);
    assert_eq!(
        step_mode(&st(|s| s.mode = MonitorTestMode::Motion), 1).mode,
        MonitorTestMode::Grayscale
    );
}

/// Covers: [F-T-29]
#[test]
fn wheel_changes_speed_in_50s_only_in_motion_mode() {
    // Outside motion mode the wheel is ignored
    let m = st(|s| {
        s.mode = MonitorTestMode::Motion;
        s.motion_speed = 100.0;
    });
    assert_eq!(wheel_speed(&m, -1.0).motion_speed, 100.0);
    assert_eq!(wheel_speed(&m, 1.0).motion_speed, 150.0);
    let top = st(|s| {
        s.mode = MonitorTestMode::Motion;
        s.motion_speed = 2000.0;
    });
    assert_eq!(wheel_speed(&top, 1.0).motion_speed, 2000.0);
    assert_eq!(
        wheel_speed(&st(|s| s.mode = MonitorTestMode::Pattern), 1.0).motion_speed,
        500.0
    );
}

/// Covers: [F-T-29]
#[test]
fn bytes_hex_and_cell_sizes_are_clamped() {
    assert_eq!(
        [to_byte(-5.0), to_byte(300.0), to_byte(127.6), to_byte(f64::NAN)],
        [0, 255, 128, 0]
    );
    assert_eq!(
        hex_of(&Rgb {
            r: 255.0,
            g: 0.0,
            b: 171.0
        }),
        "#FF00AB"
    );
    assert_eq!(
        [
            clamp_pattern_size(0.0),
            clamp_pattern_size(150.0),
            clamp_pattern_size(4.6)
        ],
        [1, 100, 5]
    );
}

/// Covers: [F-T-29]
#[test]
fn grayscale_and_rgb_fill_with_one_colour() {
    // One fill rectangle each
    let gray = st(|s| s.gray = 128);
    assert_eq!(
        monitor_test_commands(&gray, 100.0, 50.0, 0.0),
        vec![rect(0.0, 0.0, 100.0, 50.0, "rgb(128, 128, 128)")]
    );
    let rgb = st(|s| {
        s.mode = MonitorTestMode::Rgb;
        s.rgb = Rgb {
            r: 1.0,
            g: 2.0,
            b: 3.0,
        };
    });
    assert_eq!(
        monitor_test_commands(&rgb, 10.0, 10.0, 0.0).first(),
        Some(&rect(0.0, 0.0, 10.0, 10.0, "rgb(1, 2, 3)"))
    );
}

/// Covers: [F-T-29]
#[test]
fn gradient_runs_between_edges_or_corners() {
    // Straight and diagonal gradients
    assert_eq!(gradient_line(GradientDirection::Horizontal), [0.0, 0.5, 1.0, 0.5]);
    assert_eq!(gradient_line(GradientDirection::Vertical), [0.5, 0.0, 0.5, 1.0]);
    assert_eq!(
        gradient_line(GradientDirection::ForwardDiagonal),
        [0.0, 0.0, 1.0, 1.0]
    );
    assert_eq!(
        gradient_line(GradientDirection::BackwardDiagonal),
        [1.0, 0.0, 0.0, 1.0]
    );
    let g = st(|s| {
        s.mode = MonitorTestMode::Gradient;
        s.gradient_direction = GradientDirection::Horizontal;
    });
    assert_eq!(
        monitor_test_commands(&g, 200.0, 100.0, 0.0),
        vec![PaintCommand::Gradient {
            x0: 0.0,
            y0: 50.0,
            x1: 200.0,
            y1: 50.0,
            from: "rgb(255, 255, 255)".into(),
            to: "rgb(0, 0, 0)".into(),
            width: 200.0,
            height: 100.0
        }]
    );
}

fn blacks(pattern: MonitorPattern) -> Vec<PaintCommand> {
    // A 5 px pattern on a small surface, keeping only the black cells
    let s = st(|s| {
        s.mode = MonitorTestMode::Pattern;
        s.pattern_size = 5;
        s.pattern = pattern;
    });
    monitor_test_commands(&s, 20.0, 20.0, 0.0)
        .into_iter()
        .filter(|c| matches!(c, PaintCommand::Rect { fill, .. } if fill == "rgb(0, 0, 0)"))
        .collect()
}

/// Covers: [F-T-29]
#[test]
fn patterns_tile_black_cells_with_period_twice_the_cell() {
    // Cell size 20 gives period 40
    assert_eq!(blacks(MonitorPattern::HorizontalLines).len(), 4);
    assert_eq!(
        blacks(MonitorPattern::HorizontalLines).first(),
        Some(&rect(0.0, 0.0, 10.0, 5.0, "rgb(0, 0, 0)"))
    );
    assert_eq!(
        blacks(MonitorPattern::VerticalLines).first(),
        Some(&rect(0.0, 0.0, 5.0, 10.0, "rgb(0, 0, 0)"))
    );
    assert_eq!(blacks(MonitorPattern::Checkerboard).len(), 8);
    let white = monitor_test_commands(&st(|s| s.mode = MonitorTestMode::Pattern), 20.0, 20.0, 0.0);
    assert_eq!(
        white.first(),
        Some(&rect(0.0, 0.0, 20.0, 20.0, "rgb(255, 255, 255)"))
    );
}

/// Covers: [F-T-29]
#[test]
fn motion_bars_are_50_every_100_shifted_by_the_offset() {
    // Bar x positions for a given offset
    let xs = |offset: f64, dir: MotionDirection| -> Vec<(f64, f64)> {
        let s = st(|s| {
            s.mode = MonitorTestMode::Motion;
            s.motion_direction = dir;
        });
        monitor_test_commands(&s, 300.0, 200.0, offset)
            .into_iter()
            .skip(1)
            // Keep the x of a rectangle, anything else fails the equality below
            .map(|c| match c {
                PaintCommand::Rect { y, height, .. } if dir == MotionDirection::HorizontalBars => (y, height),
                PaintCommand::Rect { x, .. } => (x, 0.0),
                PaintCommand::Gradient { .. } => (-1.0, 0.0),
            })
            .collect()
    };
    let v0: Vec<f64> = xs(0.0, MotionDirection::VerticalBars)
        .iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(v0, [-50.0, 50.0, 150.0, 250.0]);
    let v30: Vec<f64> = xs(30.0, MotionDirection::VerticalBars)
        .iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(v30, [-20.0, 80.0, 180.0, 280.0]);
    assert_eq!(
        xs(0.0, MotionDirection::HorizontalBars)[..2],
        [(-50.0, 50.0), (50.0, 50.0)]
    );
}
