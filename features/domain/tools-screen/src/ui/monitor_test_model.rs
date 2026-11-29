//! What the monitor test window (S-TOOL-27) holds and does: the test state (mode and its settings), the distance a
//! Motion pattern has travelled and the idle timer of the control panel. Pure state; the maths is `sx_tools_data`.
//!
//! Original: `MonitorTestViewModel`. Ported from `$TS monitor-test-window.tsx` (`MonitorTestWindow`).

use std::time::{Duration, Instant};
use sx_tools_data::monitor_test::{
    GradientDirection, MonitorPattern, MonitorTestMode, MonitorTestState, MotionDirection, Rgb,
    clamp_motion_speed, clamp_pattern_size, step_mode, to_byte, wheel_speed,
};

/// How long the panel stays after the last mouse movement.
pub const IDLE: Duration = Duration::from_millis(3000);

/// The gradient directions with their labels.
pub const GRADIENTS: [(GradientDirection, &str); 4] = [
    (GradientDirection::Horizontal, "Horizontal"),
    (GradientDirection::Vertical, "Vertical"),
    (GradientDirection::ForwardDiagonal, "ForwardDiagonal"),
    (GradientDirection::BackwardDiagonal, "BackwardDiagonal"),
];

/// The patterns with their labels.
pub const PATTERNS: [(MonitorPattern, &str); 3] = [
    (MonitorPattern::HorizontalLines, "HorizontalLines"),
    (MonitorPattern::VerticalLines, "VerticalLines"),
    (MonitorPattern::Checkerboard, "Checkerboard"),
];

/// The motion directions with their labels.
pub const MOTIONS: [(MotionDirection, &str); 2] = [
    (MotionDirection::VerticalBars, "VerticalBars"),
    (MotionDirection::HorizontalBars, "HorizontalBars"),
];

/// What the user did in the window.
#[derive(Debug, Clone, PartialEq)]
pub enum MonitorTestAction {
    /// A mode button.
    Mode(MonitorTestMode),
    /// The brightness.
    Gray(f64),
    /// The whole RGB colour from the colour box.
    Color([u8; 3]),
    /// The red channel.
    Red(f64),
    /// The green channel.
    Green(f64),
    /// The blue channel.
    Blue(f64),
    /// A gradient direction, by index.
    Direction(usize),
    /// The gradient's start colour.
    Start([u8; 3]),
    /// The gradient's end colour.
    End([u8; 3]),
    /// A pattern, by index.
    Pattern(usize),
    /// The cell size.
    Cell(f64),
    /// A motion direction, by index.
    Motion(usize),
    /// The motion speed.
    Speed(f64),
    /// The arrows step the mode.
    Step(i32),
    /// The mouse wheel, by its vertical delta.
    Wheel(f64),
    /// Space hides or shows the panel.
    TogglePanel,
    /// Esc or the close button.
    Close,
}

/// The keys and the wheel one frame brought.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Keys {
    /// Esc went down.
    pub escape: bool,
    /// Space went down.
    pub space: bool,
    /// Left arrow went down.
    pub left: bool,
    /// Right arrow went down.
    pub right: bool,
    /// The vertical wheel delta.
    pub wheel: f64,
}

/// The actions a frame's keys stand for, in the order Esc, Space, Left, Right, wheel.
pub fn key_actions(keys: Keys) -> Vec<MonitorTestAction> {
    let mut out = Vec::new();
    // Each key maps to one action
    if keys.escape {
        out.push(MonitorTestAction::Close);
    }
    // Space shows or hides the control panel
    if keys.space {
        out.push(MonitorTestAction::TogglePanel);
    }
    // Left steps the current setting back by one
    if keys.left {
        out.push(MonitorTestAction::Step(-1));
    }
    // Right steps the current setting forward by one
    if keys.right {
        out.push(MonitorTestAction::Step(1));
    }
    // The wheel only counts when it moved
    if keys.wheel != 0.0 {
        out.push(MonitorTestAction::Wheel(keys.wheel));
    }
    out
}

/// The state of the window.
pub struct MonitorTestModel {
    state: MonitorTestState,
    offset: f64,
    last_move: Instant,
    closing: bool,
}

/// A colour of three bytes as the settings hold it.
fn rgb_of(bytes: [u8; 3]) -> Rgb {
    Rgb {
        r: f64::from(bytes[0]),
        g: f64::from(bytes[1]),
        b: f64::from(bytes[2]),
    }
}

/// The entry of `list` at `index`; `None` out of range.
fn pick<T: Copy>(list: &[(T, &str)], index: usize) -> Option<T> {
    list.get(index).map(|e| e.0)
}

impl MonitorTestModel {
    /// A fresh test with the original's defaults.
    pub fn new(now: Instant) -> Self {
        Self {
            state: MonitorTestState::new(),
            offset: 0.0,
            last_move: now,
            closing: false,
        }
    }

    /// The test state.
    pub fn state(&self) -> &MonitorTestState {
        &self.state
    }

    /// The distance a Motion pattern has travelled in pixels.
    pub fn offset(&self) -> f64 {
        self.offset
    }

    /// Takes the close request (set by Esc or the close button) once.
    pub fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.closing)
    }

    /// Starts over: defaults, nothing travelled, the panel shown.
    pub fn reset(&mut self, now: Instant) {
        *self = Self::new(now);
    }

    /// Moves time on: Motion travels at its speed, the panel returns on movement and hides when idle.
    pub fn tick(&mut self, now: Instant, moved: bool, seconds: f64) {
        // Motion advances by the time since the last frame at the chosen speed
        if self.state.mode == MonitorTestMode::Motion {
            self.offset += seconds * clamp_motion_speed(self.state.motion_speed);
        }
        // Any movement shows the panel and restarts the idle timer
        if moved {
            self.state.controls_visible = true;
            self.last_move = now;
            // A moving pointer is never idle, so the hide check below is skipped
            return;
        }
        // The panel hides after the idle time
        if now.duration_since(self.last_move) >= IDLE {
            self.state.controls_visible = false;
        }
    }

    /// Applies what the user did.
    pub fn apply(&mut self, action: MonitorTestAction) {
        // Each action changes the part of the state it names
        match action {
            MonitorTestAction::Mode(mode) => {
                self.state.mode = mode;
                self.offset = 0.0;
            }
            MonitorTestAction::Gray(v) => self.state.gray = to_byte(v),
            MonitorTestAction::Color(c) => self.state.rgb = rgb_of(c),
            MonitorTestAction::Red(v) => self.state.rgb.r = f64::from(to_byte(v)),
            MonitorTestAction::Green(v) => self.state.rgb.g = f64::from(to_byte(v)),
            MonitorTestAction::Blue(v) => self.state.rgb.b = f64::from(to_byte(v)),
            MonitorTestAction::Direction(i) => {
                self.state.gradient_direction = pick(&GRADIENTS, i).unwrap_or(self.state.gradient_direction)
            }
            MonitorTestAction::Start(c) => self.state.gradient_start = rgb_of(c),
            MonitorTestAction::End(c) => self.state.gradient_end = rgb_of(c),
            MonitorTestAction::Pattern(i) => {
                self.state.pattern = pick(&PATTERNS, i).unwrap_or(self.state.pattern)
            }
            MonitorTestAction::Cell(v) => self.state.pattern_size = clamp_pattern_size(v),
            MonitorTestAction::Motion(i) => {
                self.state.motion_direction = pick(&MOTIONS, i).unwrap_or(self.state.motion_direction)
            }
            MonitorTestAction::Speed(v) => self.state.motion_speed = clamp_motion_speed(v),
            MonitorTestAction::Step(by) => self.state = step_mode(&self.state, by),
            MonitorTestAction::Wheel(dy) => self.state = wheel_speed(&self.state, dy),
            MonitorTestAction::TogglePanel => self.state.controls_visible = !self.state.controls_visible,
            MonitorTestAction::Close => self.closing = true,
        }
    }
}
