//! The other blocks of the timeline: clips, speed, annotations, audio and the legacy trims (`Recordly-analysis.md` §5.3,
//! defaults cited from `$RL` `types.ts`).

use crate::read::{Span, items, round_ms, round_optional_ms};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The speeds a speed region can have.
pub const SPEEDS: [f64; 7] = [0.25, 0.5, 0.75, 1.25, 1.5, 1.75, 2.0];
/// Speed of a new speed region.
const DEFAULT_SPEED: f64 = 1.5;
/// Font of a new text.
const ANNOTATION_FONT: &str = "sans-serif";

/// Gives a region type its place on the timeline.
macro_rules! span {
    ($($name:ty),+) => {$(
        impl Span for $name {
            fn span_mut(&mut self) -> (&mut i64, &mut i64) {
                (&mut self.start_ms, &mut self.end_ms)
            }
        }
    )+};
}
span!(Clip, Trim, SpeedRegion, Annotation, AudioRegion);

/// A piece of the recording on the timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    /// Unique name.
    pub id: String,
    /// Start on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End on the timeline: the start plus the source length divided by the speed.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// Where it reads from in the recording; `None` is the same as `start_ms`.
    #[serde(deserialize_with = "round_optional_ms")]
    pub source_start_ms: Option<i64>,
    /// First moment of its own footage in a combined recording.
    #[serde(deserialize_with = "round_optional_ms")]
    pub source_min_ms: Option<i64>,
    /// Last moment of its own footage in a combined recording.
    #[serde(deserialize_with = "round_optional_ms")]
    pub source_max_ms: Option<i64>,
    /// Playback speed; zero and less count as 1.
    pub speed: f64,
    /// No sound from the recording.
    pub muted: bool,
    /// Show the sound of the recording as rows of its own.
    pub show_source_audio: bool,
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            id: String::new(),
            start_ms: 0,
            end_ms: 0,
            source_start_ms: None,
            source_min_ms: None,
            source_max_ms: None,
            speed: 1.0,
            muted: false,
            show_source_audio: false,
        }
    }
}

impl Clip {
    /// The speed to play at: a speed that is not positive counts as 1.
    pub fn safe_speed(&self) -> f64 {
        // Also refuses NaN and infinity
        if self.speed.is_finite() && self.speed > 0.0 {
            self.speed
        } else {
            1.0
        }
    }

    /// Where it starts in the recording.
    pub fn source_start(&self) -> i64 {
        self.source_start_ms.unwrap_or(self.start_ms)
    }

    /// Where it ends in the recording.
    pub fn source_end(&self) -> i64 {
        let shown = (self.end_ms - self.start_ms).max(0) as f64;
        (self.source_start() as f64 + shown * self.safe_speed()).round() as i64
    }

    /// Reads the clips from the editor object.
    pub(crate) fn read_all(editor: &Value) -> Vec<Self> {
        let mut clips: Vec<Self> = items(editor, "clipRegions");
        // Speed and source times have rules of their own
        for clip in &mut clips {
            clip.speed = clip.safe_speed();
            let not_negative = |ms: Option<i64>| ms.map(|ms| ms.max(0));
            clip.source_start_ms = not_negative(clip.source_start_ms);
            clip.source_min_ms = not_negative(clip.source_min_ms);
            clip.source_max_ms = not_negative(clip.source_max_ms);
            let earliest = clip.source_min_ms.unwrap_or(0).max(clip.source_start());
            // Bounds that end before the clip starts are damaged: no bounds is safer
            if clip.source_max_ms.is_some_and(|max| max < earliest) {
                clip.source_min_ms = None;
                clip.source_max_ms = None;
            }
        }
        clips
    }
}

/// A removed piece of the recording (old projects).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trim {
    /// Unique name.
    pub id: String,
    /// Start in the recording.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End in the recording.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
}

/// A stretch of the timeline that plays faster or slower.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedRegion {
    /// Unique name.
    pub id: String,
    /// Start on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// One of [`SPEEDS`].
    pub speed: f64,
}

impl Default for SpeedRegion {
    fn default() -> Self {
        Self {
            id: String::new(),
            start_ms: 0,
            end_ms: 0,
            speed: DEFAULT_SPEED,
        }
    }
}

impl SpeedRegion {
    /// Reads the speed regions from the editor object.
    pub(crate) fn read_all(editor: &Value) -> Vec<Self> {
        let mut regions: Vec<Self> = items(editor, "speedRegions");
        // Only the listed speeds exist
        for region in &mut regions {
            // Any other value becomes the default speed
            if !SPEEDS.contains(&region.speed) {
                region.speed = DEFAULT_SPEED;
            }
        }
        regions
    }
}

/// What an annotation shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationKind {
    /// A text.
    #[default]
    Text,
    /// A picture.
    Image,
    /// An arrow.
    Figure,
    /// A blurred area.
    Blur,
}

/// Where an arrow points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArrowDirection {
    /// Up.
    Up,
    /// Down.
    Down,
    /// Left.
    Left,
    /// Right.
    Right,
    /// Up and right.
    UpRight,
    /// Up and left.
    UpLeft,
    /// Down and right.
    DownRight,
    /// Down and left.
    DownLeft,
}

/// An arrow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Figure {
    /// Where it points.
    pub arrow_direction: ArrowDirection,
    /// `#RRGGBB`.
    pub color: String,
    /// Line width.
    pub stroke_width: f64,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            arrow_direction: ArrowDirection::Right,
            color: "#2563EB".into(),
            stroke_width: 4.0,
        }
    }
}

/// A place in percent of the canvas; it may lie outside.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Point {
    /// From the left.
    pub x: f64,
    /// From the top.
    pub y: f64,
}

impl Default for Point {
    fn default() -> Self {
        Self { x: 50.0, y: 50.0 }
    }
}

/// A size in percent of the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Size {
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
}

impl Default for Size {
    fn default() -> Self {
        Self {
            width: 30.0,
            height: 20.0,
        }
    }
}

/// Side a text keeps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    /// Left.
    Left,
    /// Middle.
    Center,
    /// Right.
    Right,
}

/// How a text looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextStyle {
    /// Text colour.
    pub color: String,
    /// Colour behind it or `transparent`.
    pub background_color: String,
    /// Size in pixels of a 1920-wide canvas.
    pub font_size: f64,
    /// Font name.
    pub font_family: String,
    /// `normal` or `bold`.
    pub font_weight: String,
    /// `normal` or `italic`.
    pub font_style: String,
    /// `none` or `underline`.
    pub text_decoration: String,
    /// Side it keeps to.
    pub text_align: TextAlign,
    /// Corner radius of the background.
    pub border_radius: f64,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            color: "#000000".into(),
            background_color: "transparent".into(),
            font_size: 32.0,
            font_family: ANNOTATION_FONT.into(),
            font_weight: "bold".into(),
            font_style: "normal".into(),
            text_decoration: "none".into(),
            text_align: TextAlign::Center,
            border_radius: 8.0,
        }
    }
}

/// A text, picture, arrow or blurred area over the recording.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    /// Unique name.
    pub id: String,
    /// Start on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// What it shows.
    #[serde(rename = "type")]
    pub kind: AnnotationKind,
    /// The text, or the path of the picture.
    pub content: String,
    /// Middle or corner of the block, in percent.
    pub position: Point,
    /// Size of the block, in percent.
    pub size: Size,
    /// Look of a text.
    pub style: TextStyle,
    /// Higher is in front.
    pub z_index: i32,
    /// Row on the timeline.
    pub track_index: u32,
    /// The arrow.
    pub figure_data: Option<Figure>,
    /// Strength of the blur, 1 to 100.
    pub blur_intensity: f64,
}

impl Default for Annotation {
    fn default() -> Self {
        Self {
            id: String::new(),
            start_ms: 0,
            end_ms: 0,
            kind: AnnotationKind::Text,
            content: String::new(),
            position: Point::default(),
            size: Size::default(),
            style: TextStyle::default(),
            z_index: 1,
            track_index: 0,
            figure_data: None,
            blur_intensity: 20.0,
        }
    }
}

impl Annotation {
    /// Reads the annotations from the editor object.
    pub(crate) fn read_all(editor: &Value) -> Vec<Self> {
        let mut regions: Vec<Self> = items(editor, "annotationRegions");
        // The position is not limited: a block may leave the picture
        for region in &mut regions {
            region.size.width = region.size.width.clamp(1.0, 10_000.0);
            region.size.height = region.size.height.clamp(1.0, 10_000.0);
            region.blur_intensity = region.blur_intensity.clamp(1.0, 100.0);
        }
        regions
    }
}

/// An imported sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioRegion {
    /// Unique name.
    pub id: String,
    /// Start on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub start_ms: i64,
    /// End on the timeline.
    #[serde(deserialize_with = "round_ms")]
    pub end_ms: i64,
    /// The file.
    pub audio_path: String,
    /// 0 to 1.
    pub volume: f64,
    /// Bring it to a common loudness.
    pub normalize: bool,
    /// Row on the timeline.
    pub track_index: u32,
}

impl Default for AudioRegion {
    fn default() -> Self {
        Self {
            id: String::new(),
            start_ms: 0,
            end_ms: 0,
            audio_path: String::new(),
            volume: 1.0,
            normalize: false,
            track_index: 0,
        }
    }
}

impl AudioRegion {
    /// Reads the sounds from the editor object.
    pub(crate) fn read_all(editor: &Value) -> Vec<Self> {
        let mut regions: Vec<Self> = items(editor, "audioRegions");
        // Louder than the file is not offered
        for region in &mut regions {
            region.volume = region.volume.clamp(0.0, 1.0);
        }
        regions
    }
}
