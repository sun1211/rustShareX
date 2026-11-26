//! The monitor test patterns: the modes and their settings, and the drawing of each mode as plain commands
//! (rectangles and a gradient) that a canvas, or a test, can run.
//!
//! Original: `MonitorTestViewModel` + `MonitorTestPatternControl`.
//! Ported from: `$TS packages/core/src/features/tools/monitor-test/model.ts`.

/// The test modes, in the order the arrows step through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorTestMode {
    /// One grey level.
    Grayscale,
    /// One colour.
    Rgb,
    /// A two-colour gradient.
    Gradient,
    /// Lines or a checkerboard.
    Pattern,
    /// Moving bars.
    Motion,
}

/// All modes in order.
pub const MONITOR_TEST_MODES: [MonitorTestMode; 5] = [
    MonitorTestMode::Grayscale,
    MonitorTestMode::Rgb,
    MonitorTestMode::Gradient,
    MonitorTestMode::Pattern,
    MonitorTestMode::Motion,
];

/// Where the gradient runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientDirection {
    /// Left to right.
    Horizontal,
    /// Top to bottom.
    Vertical,
    /// Top-left to bottom-right.
    ForwardDiagonal,
    /// Top-right to bottom-left.
    BackwardDiagonal,
}

/// The Pattern mode's patterns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorPattern {
    /// Horizontal stripes.
    HorizontalLines,
    /// Vertical stripes.
    VerticalLines,
    /// Black and white squares.
    Checkerboard,
}

/// The Motion mode's bar direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionDirection {
    /// Bars move sideways.
    VerticalBars,
    /// Bars move up and down.
    HorizontalBars,
}

/// A colour with channels as the settings hold them (clamped when drawn).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    /// Red.
    pub r: f64,
    /// Green.
    pub g: f64,
    /// Blue.
    pub b: f64,
}

/// The window's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorTestState {
    /// The active mode.
    pub mode: MonitorTestMode,
    /// Whether the controls are shown.
    pub controls_visible: bool,
    /// The grey level.
    pub gray: u8,
    /// The Rgb mode colour.
    pub rgb: Rgb,
    /// Gradient start colour.
    pub gradient_start: Rgb,
    /// Gradient end colour.
    pub gradient_end: Rgb,
    /// Gradient direction.
    pub gradient_direction: GradientDirection,
    /// The pattern.
    pub pattern: MonitorPattern,
    /// Cell size in pixels, 1..100.
    pub pattern_size: u32,
    /// Bar direction.
    pub motion_direction: MotionDirection,
    /// Pixels per second, 100..2000.
    pub motion_speed: f64,
}

impl MonitorTestState {
    /// The original's defaults: white Grayscale with the controls shown.
    pub fn new() -> Self {
        Self {
            mode: MonitorTestMode::Grayscale,
            controls_visible: true,
            gray: 255,
            rgb: Rgb {
                r: 255.0,
                g: 0.0,
                b: 0.0,
            },
            gradient_start: Rgb {
                r: 255.0,
                g: 255.0,
                b: 255.0,
            },
            gradient_end: Rgb {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            },
            gradient_direction: GradientDirection::Vertical,
            pattern: MonitorPattern::HorizontalLines,
            pattern_size: 5,
            motion_direction: MotionDirection::VerticalBars,
            motion_speed: 500.0,
        }
    }
}

impl Default for MonitorTestState {
    fn default() -> Self {
        Self::new()
    }
}

/// Clamps to `min..=max`; a NaN becomes `min`.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
    // A non-number is the lower bound
    let v = if value.is_finite() { value } else { min };
    v.clamp(min, max)
}

/// A channel as a byte: rounded, 0..255, NaN is 0.
pub fn to_byte(value: f64) -> u8 {
    clamp(value, 0.0, 255.0).round() as u8
}

/// Left / Right arrows step through the modes and wrap around (original: `SelectRelativeMode`).
pub fn step_mode(state: &MonitorTestState, offset: i32) -> MonitorTestState {
    let count = MONITOR_TEST_MODES.len() as i32;
    let index = MONITOR_TEST_MODES
        .iter()
        .position(|m| *m == state.mode)
        .unwrap_or(0) as i32;
    // Euclidean remainder wraps negative steps
    let next = (index + offset).rem_euclid(count) as usize;
    MonitorTestState {
        mode: MONITOR_TEST_MODES.get(next).copied().unwrap_or(state.mode),
        ..state.clone()
    }
}

/// The mouse wheel in Motion mode changes the speed by 50 per notch (original: `OnPointerWheelChanged`).
pub fn wheel_speed(state: &MonitorTestState, delta_y: f64) -> MonitorTestState {
    // Other modes ignore the wheel
    if state.mode != MonitorTestMode::Motion {
        return state.clone();
    }
    // Only the direction of the wheel counts, not its distance
    let notch = if delta_y > 0.0 {
        1.0
    } else if delta_y < 0.0 {
        -1.0
    } else {
        0.0
    };
    MonitorTestState {
        motion_speed: clamp(state.motion_speed + notch * 50.0, 100.0, 2000.0),
        ..state.clone()
    }
}

/// The cell size, rounded into 1..100.
pub fn clamp_pattern_size(value: f64) -> u32 {
    // A non-number is the smallest cell
    let v = if value.is_finite() { value.round() } else { 1.0 };
    v.clamp(1.0, 100.0) as u32
}

/// The motion speed, clamped into 100..2000.
pub fn clamp_motion_speed(value: f64) -> f64 {
    clamp(value, 100.0, 2000.0)
}

/// `#RRGGBB` upper-case.
pub fn hex_of(c: &Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", to_byte(c.r), to_byte(c.g), to_byte(c.b))
}

/// `rgb(r, g, b)` for the canvas.
fn css(c: &Rgb) -> String {
    format!("rgb({}, {}, {})", to_byte(c.r), to_byte(c.g), to_byte(c.b))
}

/// One drawing step.
#[derive(Clone, Debug, PartialEq)]
pub enum PaintCommand {
    /// A filled rectangle.
    Rect {
        /// Left.
        x: f64,
        /// Top.
        y: f64,
        /// Width.
        width: f64,
        /// Height.
        height: f64,
        /// CSS colour.
        fill: String,
    },
    /// A linear gradient over a surface.
    Gradient {
        /// Start x.
        x0: f64,
        /// Start y.
        y0: f64,
        /// End x.
        x1: f64,
        /// End y.
        y1: f64,
        /// CSS colour at the start.
        from: String,
        /// CSS colour at the end.
        to: String,
        /// Surface width.
        width: f64,
        /// Surface height.
        height: f64,
    },
}

/// The width of a motion bar.
const BAR: f64 = 50.0;

/// The start and end of the gradient line as fractions of the surface: `[x0, y0, x1, y1]`.
pub fn gradient_line(direction: GradientDirection) -> [f64; 4] {
    // Each direction runs between two edges or corners
    match direction {
        GradientDirection::Horizontal => [0.0, 0.5, 1.0, 0.5],
        GradientDirection::ForwardDiagonal => [0.0, 0.0, 1.0, 1.0],
        GradientDirection::BackwardDiagonal => [1.0, 0.0, 0.0, 1.0],
        GradientDirection::Vertical => [0.5, 0.0, 0.5, 1.0],
    }
}

/// A rectangle command.
fn rect(x: f64, y: f64, width: f64, height: f64, fill: &str) -> PaintCommand {
    PaintCommand::Rect {
        x,
        y,
        width,
        height,
        fill: fill.to_owned(),
    }
}

/// What to paint for a surface of `width` × `height` (`offset` is the Motion mode's travelled distance in pixels).
pub fn monitor_test_commands(
    s: &MonitorTestState,
    width: f64,
    height: f64,
    offset: f64,
) -> Vec<PaintCommand> {
    // One drawing per mode
    match s.mode {
        MonitorTestMode::Grayscale => {
            let g = f64::from(s.gray);
            vec![rect(0.0, 0.0, width, height, &css(&Rgb { r: g, g, b: g }))]
        }
        MonitorTestMode::Rgb => vec![rect(0.0, 0.0, width, height, &css(&s.rgb))],
        MonitorTestMode::Gradient => {
            let [x0, y0, x1, y1] = gradient_line(s.gradient_direction);
            vec![PaintCommand::Gradient {
                x0: x0 * width,
                y0: y0 * height,
                x1: x1 * width,
                y1: y1 * height,
                from: css(&s.gradient_start),
                to: css(&s.gradient_end),
                width,
                height,
            }]
        }
        MonitorTestMode::Pattern => pattern_commands(s, width, height),
        MonitorTestMode::Motion => motion_commands(s, width, height, offset),
    }
}

/// White with black cells: horizontal lines, vertical lines or a checkerboard, in tiles of twice the cell size.
fn pattern_commands(s: &MonitorTestState, width: f64, height: f64) -> Vec<PaintCommand> {
    let size = f64::from(clamp_pattern_size(f64::from(s.pattern_size)));
    let period = size * 2.0;
    let black = "rgb(0, 0, 0)";
    let mut commands = vec![rect(0.0, 0.0, width, height, "rgb(255, 255, 255)")];
    let mut ty = 0.0;
    // Every tile of the period grid gets its black cells
    while ty < height {
        let mut tx = 0.0;
        // Walk across the row of tiles
        while tx < width {
            // Lines fill half of each tile; the checkerboard fills two diagonal cells
            match s.pattern {
                MonitorPattern::HorizontalLines => commands.push(rect(tx, ty, period, size, black)),
                MonitorPattern::VerticalLines => commands.push(rect(tx, ty, size, period, black)),
                MonitorPattern::Checkerboard => {
                    commands.push(rect(tx, ty, size, size, black));
                    commands.push(rect(tx + size, ty + size, size, size, black));
                }
            }
            tx += period;
        }
        ty += period;
    }
    commands
}

/// Moving black bars on white: 50 px bars every 100 px, shifted by the offset.
fn motion_commands(s: &MonitorTestState, width: f64, height: f64, offset: f64) -> Vec<PaintCommand> {
    // Bars repeat every two bar widths and start one bar left of the surface
    let period = BAR * 2.0;
    let start = (offset % period) - BAR;
    let vertical = s.motion_direction == MotionDirection::VerticalBars;
    // The bars run along x or y
    let end = if vertical { width } else { height };
    let mut commands = vec![rect(0.0, 0.0, width, height, "rgb(255, 255, 255)")];
    let mut at = start;
    // Bars run across the surface in the chosen direction
    while at < end {
        // A vertical bar spans the height, a horizontal bar the width
        commands.push(if vertical {
            rect(at, 0.0, BAR, height, "rgb(0, 0, 0)")
        } else {
            rect(0.0, at, width, BAR, "rgb(0, 0, 0)")
        });
        at += period;
    }
    commands
}
