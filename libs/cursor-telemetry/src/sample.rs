//! One telemetry sample and the rules every sample goes through.

use crate::MAX_POINTER_SAMPLES;

/// What the user did at a sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Interaction {
    /// The pointer is here.
    Move,
    /// Left button down.
    Click,
    /// Right button down.
    RightClick,
    /// Middle button down.
    MiddleClick,
    /// A button went up.
    MouseUp,
    /// The mark-zoom hotkey.
    ManualZoom,
}

impl Interaction {
    /// The text in the file.
    pub fn as_str(self) -> &'static str {
        // One name per interaction, as the spec lists them
        match self {
            Self::Move => "move",
            Self::Click => "click",
            Self::RightClick => "right-click",
            Self::MiddleClick => "middle-click",
            Self::MouseUp => "mouseup",
            Self::ManualZoom => "manual-zoom",
        }
    }

    /// Reads the text of a file; an unknown one is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        // A double click is read as a click: every consumer treats them alike (decision D15)
        match text {
            "move" => Some(Self::Move),
            "click" | "double-click" => Some(Self::Click),
            "right-click" => Some(Self::RightClick),
            "middle-click" => Some(Self::MiddleClick),
            "mouseup" => Some(Self::MouseUp),
            "manual-zoom" => Some(Self::ManualZoom),
            _ => None,
        }
    }

    /// True for a button press: the explicit clicks that zoom suggestions and click effects use.
    pub fn is_press(self) -> bool {
        matches!(self, Self::Click | Self::RightClick | Self::MiddleClick)
    }
}

/// The interaction of a button going down (1 left, 2 right, 3 middle); other buttons are not recorded.
pub fn map_button(button: u8) -> Option<Interaction> {
    // The numbers are those of the platform's mouse hook
    match button {
        1 => Some(Interaction::Click),
        2 => Some(Interaction::RightClick),
        3 => Some(Interaction::MiddleClick),
        _ => None,
    }
}

/// The shape of the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// The normal arrow.
    Arrow,
    /// The text beam.
    Text,
    /// The pointing hand over a link.
    Pointer,
    /// The cross.
    Crosshair,
    /// The open hand.
    OpenHand,
    /// The closed hand.
    ClosedHand,
    /// Resize left-right.
    ResizeEw,
    /// Resize up-down.
    ResizeNs,
    /// Not allowed.
    NotAllowed,
    /// Move in all directions.
    Move,
    /// Resize from top-left to bottom-right.
    ResizeNwse,
    /// Resize from top-right to bottom-left.
    ResizeNesw,
}

impl CursorShape {
    /// Every shape; the order is part of the format.
    pub const ALL: [Self; 12] = [
        Self::Arrow,
        Self::Text,
        Self::Pointer,
        Self::Crosshair,
        Self::OpenHand,
        Self::ClosedHand,
        Self::ResizeEw,
        Self::ResizeNs,
        Self::NotAllowed,
        Self::Move,
        Self::ResizeNwse,
        Self::ResizeNesw,
    ];

    /// The text in the file.
    pub fn as_str(self) -> &'static str {
        // One name per shape, as the spec lists them
        match self {
            Self::Arrow => "arrow",
            Self::Text => "text",
            Self::Pointer => "pointer",
            Self::Crosshair => "crosshair",
            Self::OpenHand => "open-hand",
            Self::ClosedHand => "closed-hand",
            Self::ResizeEw => "resize-ew",
            Self::ResizeNs => "resize-ns",
            Self::NotAllowed => "not-allowed",
            Self::Move => "move",
            Self::ResizeNwse => "resize-nwse",
            Self::ResizeNesw => "resize-nesw",
        }
    }

    /// Reads the text of a file; an unknown one is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|shape| shape.as_str() == text)
    }
}

/// One moment of the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Recording time in milliseconds, without pauses.
    pub time_ms: f64,
    /// Horizontal position, 0..1 inside the captured area.
    pub cx: f64,
    /// Vertical position, 0..1 inside the captured area.
    pub cy: f64,
    /// What happened; `None` for an interaction this version does not know.
    pub interaction: Option<Interaction>,
    /// The button of a press or a release (1 left, 2 right, 3 middle).
    pub mouse_button: Option<u8>,
    /// The cursor's shape, written when it changes.
    pub cursor_shape: Option<CursorShape>,
    /// The cursor was shown or hidden here; `None` keeps the last state.
    pub cursor_visible: Option<bool>,
}

impl Sample {
    /// A sample with a position and an interaction only.
    pub fn new(time_ms: f64, cx: f64, cy: f64, interaction: Interaction) -> Self {
        Self {
            time_ms,
            cx,
            cy,
            interaction: Some(interaction),
            mouse_button: None,
            cursor_shape: None,
            cursor_visible: None,
        }
    }

    /// True for a sample the limit never drops: a mark-zoom press or a change of visibility.
    pub fn is_always_kept(&self) -> bool {
        self.interaction == Some(Interaction::ManualZoom) || self.cursor_visible.is_some()
    }

    /// The sample with every number inside its range.
    fn clamped(mut self) -> Self {
        // A time that is not a number counts as the start
        self.time_ms = if self.time_ms.is_finite() {
            self.time_ms.max(0.0)
        } else {
            0.0
        };
        self.cx = clamp_position(self.cx);
        self.cy = clamp_position(self.cy);
        // Only the three known buttons are kept
        self.mouse_button = self.mouse_button.filter(|b| (1..=3).contains(b));
        self
    }
}

/// A position inside 0..1; one that is not a number is the middle.
fn clamp_position(value: f64) -> f64 {
    // NaN and infinities carry no position
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// Clamps every sample, applies the pointer limit in the given order and sorts by time.
pub fn normalize(samples: Vec<Sample>) -> Vec<Sample> {
    let mut log = SampleLog::default();
    // The log applies the limit; the order of the input decides which pointer samples are the first ones
    for sample in samples {
        log.push(sample);
    }
    let mut kept = log.into_samples();
    // A stable sort keeps a press before the release written at the same millisecond
    kept.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
    kept
}

/// Samples as they arrive, with the limit of [`MAX_POINTER_SAMPLES`] applied.
#[derive(Clone, Debug, Default)]
pub struct SampleLog {
    samples: Vec<Sample>,
    pointers: usize,
}

impl SampleLog {
    /// Adds a clamped sample. `false` when the limit dropped it.
    pub fn push(&mut self, sample: Sample) -> bool {
        // Only pointer samples count towards the limit
        if !sample.is_always_kept() {
            // The limit is reached: later pointer samples are dropped, the recording goes on
            if self.pointers >= MAX_POINTER_SAMPLES {
                return false;
            }
            self.pointers += 1;
        }
        self.samples.push(sample.clamped());
        true
    }

    /// The samples so far.
    pub fn samples(&self) -> &[Sample] {
        &self.samples
    }

    /// The samples, taken out.
    pub fn into_samples(self) -> Vec<Sample> {
        self.samples
    }
}
